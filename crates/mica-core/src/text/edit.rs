//! UTF-8 text editing. The host supplies clipboard and IME events.
use std::{
    borrow::Cow,
    cell::{Cell, RefCell},
    collections::VecDeque,
    fmt,
    ops::Range,
};

use unicode_segmentation::{GraphemeCursor, UnicodeSegmentation};

const HISTORY: usize = 64;
pub(crate) const LIMIT: usize = 4096;

/// IME offsets are UTF-8 bytes. Preedit does not modify the committed value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Composition {
    Update { text: String, caret: usize },
    Commit(String),
    Cancel,
}

#[derive(Default, Debug, Clone)]
struct State {
    text: String,
    anchor: usize,
    caret: usize,
}

/// Presentation for a custom skin. All offsets refer to this display string.
pub struct Display<'a> {
    pub text: Cow<'a, str>,
    pub caret: usize,
    pub selection: Range<usize>,
    pub composition: Option<Range<usize>>,
}

/// Contract shared by custom editors, text controls and input services.
/// Byte offsets refer to committed text. Geometry uses window DIPs.
pub trait TextInputClient {
    fn text(&self) -> &str;
    fn selection(&self) -> Range<usize>;
    fn set_selection(&mut self, range: Range<usize>);
    fn replace_range(&mut self, range: Range<usize>, replacement: &str) -> bool;
    fn composition(&mut self, event: &Composition) -> bool;
    fn display(&self) -> Display<'_>;
    fn point_to_index(&self, x: f32, y: f32) -> Option<usize>;
    fn bounds_for_range(&self, range: Range<usize>) -> Vec<crate::element::Rect>;
    fn is_read_only(&self) -> bool;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Policy {
    pub limit: usize,
    pub multiline: bool,
    pub read_only: bool,
}

impl Policy {
    pub fn accepts(self, s: &str) -> bool {
        if self.read_only {
            return false;
        }
        let mut remaining = self.limit;
        let mut cr = false;
        for c in s.chars() {
            let follows_cr = std::mem::replace(&mut cr, c == '\r');
            if self.multiline && follows_cr && c == '\n' {
                continue;
            }
            let newline = self.multiline && matches!(c, '\r' | '\n' | '\u{2028}' | '\u{2029}');
            if remaining == 0 || (!newline && !valid_character(c)) {
                return false;
            }
            remaining -= 1;
        }
        true
    }
}

pub trait HitTest {
    fn at(&self, text: &str, x: f32, y: f32) -> usize;
    fn bounds(&self, text: &str, range: Range<usize>) -> Vec<crate::element::Rect>;
    /// The wrapped line containing the caret, excluding the hard line break.
    fn visual_line(&self, _text: &str, _at: usize) -> Option<Range<usize>> {
        None
    }
    fn viewport_height(&self) -> Option<f32> {
        None
    }
}

#[derive(Clone, Copy)]
enum Column {
    Dip(f32),
    Graphemes(usize),
}

/// A bounded text buffer, selection and undo history. Positions are byte
/// offsets. Movement and deletion operate on extended grapheme clusters.
pub struct TextEdit {
    state: State,
    pub(crate) policy: Policy,
    undo: VecDeque<State>,
    redo: Vec<State>,
    preedit: Option<(String, usize)>,
    // The skin owns text shaping. This map is replaced after each paint and
    // discarded on edits so stale glyph offsets never address new content.
    hit: RefCell<Option<Box<dyn HitTest>>>,
    pub(crate) scroll: Option<crate::input::ScrollOffset>,
    reveal: Cell<bool>,
    max_scroll: Cell<f32>,
    column: Option<Column>,
}
impl fmt::Debug for TextEdit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TextEdit")
            .field("state", &self.state)
            .field("policy", &self.policy)
            .field("composing", &self.composing())
            .finish_non_exhaustive()
    }
}
impl Default for TextEdit {
    fn default() -> Self {
        Self::with_limit(LIMIT)
    }
}

fn valid_character(c: char) -> bool {
    !c.is_control() && !matches!(c, '\u{2028}' | '\u{2029}')
}

fn normalized(text: &str, limit: usize, multiline: bool) -> String {
    let mut cr = false;
    // One scalar of lookahead detects a cluster straddling the input limit.
    let mut line: String = text
        .chars()
        .filter_map(|c| {
            let follows_cr = std::mem::replace(&mut cr, c == '\r');
            if multiline && matches!(c, '\r' | '\n' | '\u{2028}' | '\u{2029}') {
                return (!(follows_cr && c == '\n')).then_some('\n');
            }
            valid_character(c).then_some(c)
        })
        .take(limit.saturating_add(1))
        .collect();
    if let Some((at, _)) = line.char_indices().nth(limit) {
        line.truncate(grapheme_boundary(&line, at, false));
    }
    line
}

/// Preserve valid offsets and snap interior scalar offsets to the chosen
/// edge. Supply the entire line for context-sensitive breaks such as flags.
pub(crate) fn grapheme_boundary(text: &str, index: usize, trailing: bool) -> usize {
    let at = text.floor_char_boundary(index.min(text.len()));
    let mut cursor = GraphemeCursor::new(at, text.len(), true);
    if cursor.is_boundary(text, 0).expect("complete line") {
        at
    } else if trailing {
        cursor
            .next_boundary(text, 0)
            .expect("complete line")
            .unwrap_or(text.len())
    } else {
        cursor
            .prev_boundary(text, 0)
            .expect("complete line")
            .unwrap_or(0)
    }
}

// DirectWrite and IMM32 count UTF-16 units. Round a partial surrogate
// pair down to its scalar boundary in the shared UTF-8 editor.
pub fn utf8_offset(text: &str, mut units: usize) -> usize {
    for (i, ch) in text.char_indices() {
        if units < ch.len_utf16() {
            return i;
        }
        units -= ch.len_utf16();
    }
    text.len()
}

impl TextEdit {
    pub fn policy(&self) -> Policy {
        self.policy
    }
    pub fn scroll(&self) -> Option<&crate::input::ScrollOffset> {
        self.scroll.as_ref()
    }
    pub fn new(text: &str) -> Self {
        let mut edit = Self::default();
        edit.set_text(text);
        edit
    }
    /// A plain-text editor with soft wrapping and LF-normalized hard breaks.
    pub fn multiline(text: &str) -> Self {
        let mut edit = Self::default();
        edit.policy.multiline = true;
        edit.scroll = Some(crate::input::ScrollOffset::default());
        edit.set_text(text);
        edit
    }
    pub fn is_multiline(&self) -> bool {
        self.policy.multiline
    }
    pub fn is_read_only(&self) -> bool {
        self.policy.read_only
    }
    /// Read-only editors still support navigation, selection and copy.
    pub fn set_read_only(&mut self, value: bool) {
        self.policy.read_only = value;
        if value {
            self.preedit = None;
        }
    }
    /// The limit counts Unicode scalar values. Set and paste stop before the
    /// first grapheme that would exceed that limit.
    pub fn with_limit(limit: usize) -> Self {
        Self {
            state: State::default(),
            policy: Policy {
                limit,
                multiline: false,
                read_only: false,
            },
            undo: VecDeque::new(),
            redo: Vec::new(),
            preedit: None,
            hit: RefCell::default(),
            scroll: None,
            reveal: Cell::new(true),
            max_scroll: Cell::default(),
            column: None,
        }
    }
    pub fn text(&self) -> &str {
        &self.state.text
    }
    pub fn caret(&self) -> usize {
        self.state.caret
    }
    pub fn selection(&self) -> Range<usize> {
        let (a, b) = (self.state.anchor, self.state.caret);
        a.min(b)..a.max(b)
    }
    pub fn selected(&self) -> bool {
        self.state.anchor != self.state.caret
    }
    pub fn selected_text(&self) -> &str {
        &self.text()[self.selection()]
    }
    pub fn composing(&self) -> bool {
        self.preedit.is_some()
    }
    pub fn display(&self) -> Display<'_> {
        let range = self.selection();
        if let Some((preedit, at)) = &self.preedit {
            let start = range.start;
            let mut text = self.text().to_owned();
            text.replace_range(range, preedit);
            let caret = grapheme_boundary(&text, start + at, *at > 0);
            Display {
                text: Cow::Owned(text),
                caret,
                selection: caret..caret,
                composition: Some(start..start + preedit.len()),
            }
        } else {
            Display {
                text: Cow::Borrowed(self.text()),
                caret: self.caret(),
                selection: range,
                composition: None,
            }
        }
    }
    /// Start a new editing session, forgetting any previous undo history.
    pub fn set_text(&mut self, text: &str) {
        let text = normalized(text, self.policy.limit, self.is_multiline());
        self.state = State {
            caret: text.len(),
            anchor: text.len(),
            text,
        };
        self.preedit = None;
        self.hit.get_mut().take();
        self.undo.clear();
        self.redo.clear();
        if let Some(scroll) = &self.scroll {
            scroll.set(0.);
        }
        self.reveal.set(true);
        self.column = None;
    }
    pub fn set_caret(&mut self, byte: usize, extend: bool) {
        self.reveal.set(true);
        self.column = None;
        self.preedit = None;
        self.state.caret = grapheme_boundary(self.text(), byte, false);
        if !extend {
            self.state.anchor = self.caret();
        }
    }
    pub fn set_selection(&mut self, range: Range<usize>) {
        self.set_caret(range.start, false);
        self.set_caret(range.end, true);
    }
    pub fn select_all(&mut self) {
        self.set_caret(self.text().len(), false);
        self.state.anchor = 0;
    }
    pub fn cache_hit(&self, hit: impl HitTest + 'static) {
        self.hit.replace(Some(Box::new(hit)));
    }
    /// Place the caret using the last painted layout, in window DIPs.
    pub fn place_caret(&mut self, x: f32, extend: bool) -> bool {
        self.place_caret_at(x, 0., extend)
    }
    pub fn place_caret_at(&mut self, x: f32, y: f32, extend: bool) -> bool {
        let Some(byte) = self.point_to_index(x, y) else {
            return false;
        };
        self.set_caret(byte, extend);
        true
    }

    /// Select the word, symbol or whitespace segment at a pointer position.
    /// Like caret placement, use window DIPs and the committed glyph map.
    pub fn select_word_at(&mut self, x: f32, y: f32) -> bool {
        let Some(byte) = self.point_to_index(x, y) else {
            return false;
        };
        let text = self.text();
        let at = byte.min(text.len().saturating_sub(1));
        let Some((i, word)) = text
            .split_word_bound_indices()
            .find(|(i, w)| *i + w.len() > at)
        else {
            return false;
        };
        self.set_selection(
            grapheme_boundary(text, i, false)..grapheme_boundary(text, i + word.len(), true),
        );
        true
    }
    /// Scroll inside a multi-line field without changing selection.
    pub fn scroll_by(&self, delta: f32) -> bool {
        let Some(scroll) = &self.scroll else {
            return false;
        };
        let before = scroll.get();
        let next = (before + f64::from(delta)).clamp(0., self.max_scroll.get().into());
        scroll.set(next);
        next != before
    }
    pub fn scroll_offset(&self, height: f32, total: f32, caret: Range<f32>, focused: bool) -> f32 {
        let limit = (total - height).max(0.);
        self.max_scroll.set(limit);
        let Some(scroll) = &self.scroll else {
            return 0.;
        };
        let mut offset = scroll.get() as f32;
        if focused && self.reveal.replace(false) {
            offset = offset.max(caret.end - height).min(caret.start);
        }
        let offset = offset.clamp(0., limit);
        scroll.set(offset.into());
        offset
    }

    fn replace(&mut self, range: Range<usize>, text: &str, select: bool) -> bool {
        if self.is_read_only() {
            return false;
        }
        self.reveal.set(true);
        self.column = None;
        self.preedit = None;
        let caret = range.start + text.len();
        let changed = &self.text()[range.clone()] != text;
        if changed {
            if self.undo.len() == HISTORY {
                self.undo.pop_front();
            }
            self.undo.push_back(self.state.clone());
            self.redo.clear();
            self.hit.get_mut().take();
            self.state.text.replace_range(range.clone(), text);
        }
        // Joining previously separated scalars can erase the old boundary.
        let caret = grapheme_boundary(self.text(), caret, true);
        self.state.caret = caret;
        self.state.anchor = if select { range.start } else { caret };
        changed
    }
    pub(super) fn replace_all_selected(&mut self, text: &str) {
        self.replace(0..self.text().len(), text, true);
    }
    pub(super) fn insert_checked(&mut self, text: &str, valid: impl FnOnce(&str) -> bool) -> bool {
        if self.composing() || text.is_empty() {
            return false;
        }
        let mut candidate = self.state.text.clone();
        candidate.replace_range(self.selection(), text);
        valid(&candidate) && self.replace(self.selection(), text, false)
    }
    pub fn insert(&mut self, text: &str) -> bool {
        if self.composing() {
            return false;
        }
        let kept = self.text().chars().count() - self.selected_text().chars().count();
        let text = normalized(
            text,
            self.policy.limit.saturating_sub(kept),
            self.is_multiline(),
        );
        !text.is_empty() && self.replace(self.selection(), &text, false)
    }
    pub fn undo(&mut self) -> bool {
        if self.is_read_only() {
            return false;
        }
        self.reveal.set(true);
        self.column = None;
        self.preedit = None;
        let Some(prior) = self.undo.pop_back() else {
            return false;
        };
        self.hit.get_mut().take();
        self.redo.push(std::mem::replace(&mut self.state, prior));
        true
    }
    pub fn redo(&mut self) -> bool {
        if self.is_read_only() {
            return false;
        }
        self.reveal.set(true);
        self.column = None;
        self.preedit = None;
        let Some(next) = self.redo.pop() else {
            return false;
        };
        self.hit.get_mut().take();
        self.undo
            .push_back(std::mem::replace(&mut self.state, next));
        true
    }
    /// Returns true only when the committed string changed. Repaint on every
    /// event so an interim candidate or cancellation is also visible.
    pub fn composition(&mut self, event: &Composition) -> bool {
        if self.is_read_only() {
            return false;
        }
        self.reveal.set(true);
        // Cancellation restores the same committed glyphs. Keep their hit
        // map so the click cancelling composition can also set the caret.
        self.preedit = match event {
            Composition::Update { text, caret } => {
                let at = text.floor_char_boundary((*caret).min(text.len()));
                let prefix = normalized(&text[..at], self.policy.limit, self.is_multiline());
                let line = normalized(text, self.policy.limit, self.is_multiline());
                let caret = grapheme_boundary(&line, prefix.len(), false);
                Some((line, caret))
            }
            Composition::Commit(text) => {
                self.preedit = None;
                return self.insert(text);
            }
            Composition::Cancel => None,
        };
        false
    }

    fn line(&self) -> Range<usize> {
        let (text, at) = (self.text(), self.caret());
        if let Some(line) = self
            .hit
            .borrow()
            .as_ref()
            .and_then(|g| g.visual_line(text, at))
        {
            return line;
        }
        text[..at].rfind('\n').map_or(0, |i| i + 1)
            ..text[at..].find('\n').map_or(text.len(), |i| at + i)
    }

    fn paragraph(&mut self, down: bool, extend: bool) {
        let (text, at) = (self.text(), self.caret());
        let target = if down {
            text[at..].find('\n').map_or(text.len(), |i| at + i + 1)
        } else {
            text[..at]
                .strip_suffix('\n')
                .unwrap_or(&text[..at])
                .rfind('\n')
                .map_or(0, |i| i + 1)
        };
        self.set_caret(target, extend);
    }

    fn vertical(&mut self, down: bool, extend: bool, page: bool) {
        let at = self.caret();
        if let Some(r) = self.bounds_for_range(at..at).first() {
            let x = match self.column {
                Some(Column::Dip(x)) => x,
                _ => r.left,
            };
            let h = r.bottom - r.top;
            let distance = if page {
                let viewport = self
                    .hit
                    .borrow()
                    .as_ref()
                    .and_then(|g| g.viewport_height())
                    .unwrap_or(h);
                (viewport - h).max(h)
            } else {
                h
            };
            let y = r.top + h * 0.5 + if down { distance } else { -distance };
            if let Some(next) = self.point_to_index(x, y) {
                self.set_caret(next, extend);
                self.column = Some(Column::Dip(x));
                return;
            }
        }
        if page {
            self.set_caret(if down { self.text().len() } else { 0 }, extend);
            return;
        }
        // Keyboard input can precede the next layout, e.g. immediately after a paste.
        let s = self.text();
        let left = s[..at].rfind('\n').map_or(0, |i| i + 1);
        let column = match self.column {
            Some(Column::Graphemes(column)) => column,
            _ => s[left..at].graphemes(true).count(),
        };
        let target = if down {
            s[at..].find('\n').map(|i| at + i + 1)
        } else {
            left.checked_sub(1)
                .map(|end| s[..end].rfind('\n').map_or(0, |i| i + 1))
        };
        if let Some(start) = target {
            let width = s[start..]
                .split('\n')
                .next()
                .unwrap_or_default()
                .graphemes(true)
                .take(column)
                .map(str::len)
                .sum::<usize>();
            self.set_caret(start + width, extend);
            self.column = Some(Column::Graphemes(column));
        }
    }

    fn step(&self, right: bool, ctrl: bool) -> usize {
        let at = self.caret();
        let text = self.text();
        if ctrl {
            let mut stops = text
                .split_word_bound_indices()
                .filter(|(_, part)| !part.trim().is_empty())
                .map(|(i, _)| i);
            let target = if right {
                stops.find(|&i| i > at).unwrap_or(text.len())
            } else {
                stops.rfind(|&i| i < at).unwrap_or(0)
            };
            grapheme_boundary(text, target, right)
        } else if right {
            at + text[at..].graphemes(true).next().map_or(0, str::len)
        } else {
            text[..at]
                .grapheme_indices(true)
                .next_back()
                .map_or(0, |(i, _)| i)
        }
    }
    /// Handle a virtual key without accessing a native clipboard. A failed
    /// write leaves the selection intact, including on Cut.
    pub fn input(
        &mut self,
        key: u32,
        ctrl: bool,
        shift: bool,
        paste: Option<&str>,
        copy: impl FnOnce(&str) -> bool,
    ) -> bool {
        if self.composing() {
            if key == 27 {
                self.composition(&Composition::Cancel);
            }
            return true;
        }
        let selection = self.selection();
        match key {
            13 if self.is_multiline() => {
                self.insert("\n");
            }
            38 | 40 if self.is_multiline() && ctrl => self.paragraph(key == 40, shift),
            33 | 34 | 38 | 40 if self.is_multiline() => {
                self.vertical(matches!(key, 34 | 40), shift, key <= 34)
            }
            65 if ctrl => self.select_all(),
            67 | 88 if ctrl => {
                if self.selected() && copy(self.selected_text()) && key == 88 {
                    self.replace(selection, "", false);
                }
            }
            86 if ctrl => {
                if let Some(text) = paste {
                    self.insert(text);
                }
            }
            90 if ctrl && !shift => {
                self.undo();
            }
            89 | 90 if ctrl => {
                self.redo();
            }
            8 | 46 => {
                let range = if self.selected() {
                    selection
                } else if key == 8 {
                    self.step(false, ctrl)..self.caret()
                } else {
                    self.caret()..self.step(true, ctrl)
                };
                self.replace(range, "", false);
            }
            35..=37 | 39 => {
                let at = match key {
                    35 if self.is_multiline() && !ctrl => self.line().end,
                    36 if self.is_multiline() && !ctrl => self.line().start,
                    35 => self.text().len(),
                    36 => 0,
                    37 if self.selected() && !shift => selection.start,
                    39 if self.selected() && !shift => selection.end,
                    _ => self.step(key == 39, ctrl),
                };
                self.set_caret(at, shift);
            }
            _ => return false,
        }
        true
    }
}

impl TextInputClient for TextEdit {
    fn text(&self) -> &str {
        self.text()
    }
    fn selection(&self) -> Range<usize> {
        self.selection()
    }
    fn set_selection(&mut self, range: Range<usize>) {
        self.set_selection(range)
    }
    fn display(&self) -> Display<'_> {
        self.display()
    }
    fn is_read_only(&self) -> bool {
        self.is_read_only()
    }
    fn composition(&mut self, event: &Composition) -> bool {
        self.composition(event)
    }
    fn replace_range(&mut self, range: Range<usize>, replacement: &str) -> bool {
        if self.is_read_only() || range.end < range.start || range.end > self.text().len() {
            return false;
        }
        let start = grapheme_boundary(self.text(), range.start, false);
        let end = grapheme_boundary(self.text(), range.end, false);
        let kept = self.text().chars().count() - self.text()[start..end].chars().count();
        let filtered = normalized(
            replacement,
            self.policy.limit.saturating_sub(kept),
            self.is_multiline(),
        );
        if !replacement.is_empty() && filtered.is_empty() {
            return false;
        }
        self.replace(start..end, &filtered, false)
    }
    fn point_to_index(&self, x: f32, y: f32) -> Option<usize> {
        self.hit
            .borrow()
            .as_ref()
            .map(|hit| hit.at(self.text(), x, y))
    }
    fn bounds_for_range(&self, range: Range<usize>) -> Vec<crate::element::Rect> {
        if self.text().get(range.clone()).is_none() {
            return vec![];
        }
        self.hit
            .borrow()
            .as_ref()
            .map_or_else(Vec::new, |hit| hit.bounds(self.text(), range))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(e: &mut TextEdit, code: u32, ctrl: bool, shift: bool) {
        assert!(e.input(code, ctrl, shift, None, |_| panic!("unexpected copy")));
    }

    #[test]
    fn vertical_navigation_restores_a_unicode_column_after_a_short_line() {
        let mut edit = TextEdit::multiline("1234\n😀\n🇨🇳🧑🏾‍🔧abc");
        edit.set_caret(3, false);
        key(&mut edit, 40, false, false);
        assert_eq!(edit.caret(), "1234\n😀".len());
        key(&mut edit, 40, false, false);
        assert_eq!(edit.caret(), "1234\n😀\n🇨🇳🧑🏾‍🔧a".len());
        key(&mut edit, 38, true, true);
        assert_eq!(edit.selected_text(), "🇨🇳🧑🏾‍🔧a");
        key(&mut edit, 38, true, false);
        assert_eq!(edit.caret(), "1234\n".len());
        key(&mut edit, 40, true, true);
        assert_eq!(edit.selected_text(), "😀\n");
    }

    #[test]
    fn multiline_keeps_graphemes_while_normalizing_lines_and_undoing_paste() {
        let mut e = TextEdit::multiline("ab\r\n中😀\rc\u{2028}de");
        assert_eq!(e.text(), "ab\n中😀\nc\nde");
        e.set_caret(1, false);
        key(&mut e, 40, false, true);
        assert_eq!(e.selected_text(), "b\n中");
        key(&mut e, 35, false, true);
        assert_eq!(e.selected_text(), "b\n中😀");
        assert!(e.input(86, true, false, Some("a\r\nb"), |_| false));
        assert_eq!(e.text(), "aa\nb\nc\nde");
        assert!(e.undo());
        assert_eq!(e.selected_text(), "b\n中😀");
        key(&mut e, 13, false, false);
        assert_eq!(e.text(), "a\n\nc\nde");
        key(&mut e, 36, true, false);
        assert_eq!(e.caret(), 0);
    }

    #[test]
    fn client_replacement_and_read_only_rules_preserve_committed_data() {
        let mut e = TextEdit::new("A😀B");
        assert!(e.replace_range(1..5, "👩🏽‍🔧"));
        assert_eq!(e.text(), "A👩🏽‍🔧B");
        assert!(!e.replace_range(4..400, "x"));
        e.set_read_only(true);
        e.select_all();
        let mut copied = String::new();
        assert!(e.input(88, true, false, None, |s| {
            copied.push_str(s);
            true
        }));
        assert_eq!(copied, e.text());
        assert!(!e.replace_range(e.selection(), ""));
        assert!(!e.insert("x"));
        assert!(!e.undo());
        assert!(!e.composition(&Composition::Update {
            text: "字".into(),
            caret: 3
        }));
        assert!(!e.composing());
        e.set_read_only(false);
        assert!(e.undo());
        assert_eq!(e.text(), "A😀B");
    }

    #[test]
    fn undo_history_evicts_only_the_oldest_edits_and_forking_discards_redo() {
        let mut edit = TextEdit::new("");
        for _ in 0..HISTORY + 1 {
            assert!(edit.insert("字"));
        }
        for _ in 0..HISTORY {
            assert!(edit.undo());
        }
        assert!(!edit.undo());
        assert_eq!(edit.text(), "字");
        assert!(edit.redo());
        assert!(edit.insert("a"));
        assert!(!edit.redo());
        assert_eq!(edit.text(), "字字a");
    }

    #[test]
    fn movement_selection_and_deletion_treat_a_grapheme_as_one_character() {
        for cluster in ["a\u{301}", "🇨🇳", "👩🏽‍🔧", "👨‍👩‍👧‍👦", "1️⃣", "क्ष", "한"]
        {
            let original = format!("A{cluster}B");
            let mut e = TextEdit::new(&original);
            e.set_caret(1, false);
            key(&mut e, 39, false, true);
            assert_eq!(e.selected_text(), cluster);
            key(&mut e, 8, false, false);
            assert_eq!(e.text(), "AB");
            assert!(e.undo());
            key(&mut e, 37, false, false);
            assert_eq!(e.caret(), 1);
            key(&mut e, 46, false, false);
            assert_eq!(e.text(), "AB");
            assert!(e.undo());
            e.set_caret(original.len() - 1, false);
            key(&mut e, 37, false, true);
            assert_eq!(e.selected_text(), cluster);
            key(&mut e, 39, false, false);
            key(&mut e, 8, false, false);
            assert_eq!(e.text(), "AB");
            for byte in 1..1 + cluster.len() {
                e.set_text(&original);
                e.set_caret(byte, false);
                assert_eq!(e.caret(), 1);
            }
        }
    }

    #[test]
    fn directwrite_hits_snap_to_either_edge_in_full_line_context() {
        let line = "🇵🇹🇨🇳🇺🇸a\u{301}👩🏽‍🔧👨‍👩‍👧‍👦क्ष한";
        for (start, cluster) in line.grapheme_indices(true) {
            for (offset, _) in cluster.char_indices().skip(1) {
                assert_eq!(grapheme_boundary(line, start + offset, false), start);
                assert_eq!(
                    grapheme_boundary(line, start + offset, true),
                    start + cluster.len()
                );
            }
        }
    }

    #[test]
    fn splicing_can_merge_clusters_on_both_sides_of_the_edit() {
        let mut e = TextEdit::new("🇨-🇳");
        e.set_caret("🇨".len(), false);
        key(&mut e, 46, false, false);
        assert_eq!(e.text(), "🇨🇳");
        assert_eq!(e.caret(), e.text().len());
        key(&mut e, 8, false, false);
        assert!(e.text().is_empty());
        e.set_text("👩🔧");
        e.set_caret("👩".len(), false);
        assert!(e.insert("\u{200d}"));
        assert_eq!(e.caret(), e.text().len());
        key(&mut e, 37, false, false);
        assert_eq!(e.caret(), 0);
    }

    #[test]
    fn paste_and_replacement_limits_never_split_a_grapheme() {
        let mut e = TextEdit::with_limit(4);
        e.set_text("abc👩🏽‍🔧");
        assert_eq!(e.text(), "abc");
        assert!(!e.insert("a\u{301}"));
        e.select_all();
        assert!(e.insert("👩🏽‍🔧x"));
        assert_eq!(e.text(), "👩🏽‍🔧");
        assert!(e.undo());
        assert_eq!(e.selected_text(), "abc");
    }

    #[test]
    fn control_arrows_and_delete_follow_word_and_symbol_boundaries() {
        let mut e = TextEdit::new("can't, 👨‍👩‍👧‍👦 test");
        e.set_caret(0, false);
        key(&mut e, 39, true, true);
        assert_eq!(e.selected_text(), "can't");
        key(&mut e, 39, false, false);
        key(&mut e, 46, true, false);
        assert_eq!(e.text(), "can't👨‍👩‍👧‍👦 test");
        key(&mut e, 35, false, false);
        key(&mut e, 37, true, false);
        key(&mut e, 8, true, false);
        assert_eq!(e.text(), "can'ttest");
    }

    #[test]
    fn the_ime_owns_the_draft_until_commit_or_cancel() {
        let mut e = TextEdit::new("A旧B");
        e.set_caret(1, false);
        e.set_caret(4, true);
        e.composition(&Composition::Update {
            text: "e\u{301}".into(),
            caret: 1,
        });
        assert_eq!(e.display().caret, 1);
        assert!(!e.insert("e"));
        assert!(e.composing());
        assert_eq!(e.text(), "A旧B");
        assert!(e.composition(&Composition::Commit("é".into())));
        assert_eq!(e.text(), "AéB");
        assert!(e.undo());
        assert_eq!(e.selected_text(), "旧");
    }

    #[test]
    fn extend_reverse_and_delete_unicode_selections() {
        let mut e = TextEdit::new("a中😃z");
        e.set_caret(6, false);
        assert_eq!(e.caret(), 4);
        key(&mut e, 39, false, true);
        assert_eq!(e.selected_text(), "😃");
        key(&mut e, 36, false, true);
        assert_eq!(e.selected_text(), "a中");
        key(&mut e, 35, false, true);
        assert_eq!(e.selected_text(), "😃z");
        key(&mut e, 37, false, true);
        key(&mut e, 8, false, false);
        assert_eq!(e.text(), "a中z");
        assert_eq!(e.caret(), 4);
        key(&mut e, 90, true, false);
        assert_eq!(e.selected_text(), "😃");
        key(&mut e, 90, true, true);
        assert_eq!(e.text(), "a中z");
    }

    #[test]
    fn simulated_cut_is_atomic_and_paste_is_one_undo_step() {
        let mut e = TextEdit::with_limit(5);
        e.set_text("搜😀索");
        e.set_caret(3, false);
        e.set_caret(7, true);
        let mut buffer = String::new();
        assert!(e.input(67, true, false, None, |text| {
            buffer.push_str(text);
            true
        }));
        assert_eq!(buffer, "😀");
        assert_eq!(e.text(), "搜😀索");
        assert!(e.input(88, true, false, None, |_| false));
        assert_eq!(e.selected_text(), "😀");
        assert!(e.input(88, true, false, None, |s| s == buffer));
        assert_eq!(e.text(), "搜索");
        assert!(e.input(86, true, false, Some("A\nB\u{2028}😀C"), |_| false));
        assert_eq!(e.text(), "搜AB😀索");
        assert!(e.undo());
        assert_eq!(e.text(), "搜索");
        key(&mut e, 89, true, false);
        assert_eq!(e.text(), "搜AB😀索");
        assert!(e.undo());
        assert!(e.insert("x"));
        assert!(!e.redo());
    }

    #[test]
    fn preedit_is_transient_and_cancel_preserves_the_original_selection() {
        let mut e = TextEdit::new("A旧B");
        e.set_caret(4, false);
        e.set_caret(1, true);
        let interim = Composition::Update {
            text: "😀好".into(),
            caret: 3,
        };
        assert!(!e.composition(&interim));
        assert_eq!(e.text(), "A旧B");
        let display = e.display();
        assert_eq!(display.text, "A😀好B");
        assert_eq!(display.caret, 1);
        assert_eq!(display.composition, Some(1..8));
        assert!(!e.composition(&Composition::Cancel));
        assert_eq!(e.selected_text(), "旧");
        assert!(!e.undo());
        e.composition(&interim);
        assert!(e.composition(&Composition::Commit("你好".into())));
        assert_eq!(e.text(), "A你好B");
        assert_eq!(e.caret(), 7);
        assert!(e.undo());
        assert_eq!(e.selected_text(), "旧");
        assert_eq!(e.caret(), 1);
    }

    #[test]
    fn hit_map_expires_when_committed_text_changes() {
        let mut e = TextEdit::new("中ABC");
        assert!(!e.place_caret(0., false));
        struct Map;
        impl HitTest for Map {
            fn at(&self, _: &str, x: f32, _: f32) -> usize {
                x as usize
            }
            fn bounds(&self, _: &str, _: Range<usize>) -> Vec<crate::element::Rect> {
                vec![]
            }
        }
        e.cache_hit(Map);
        e.composition(&Composition::Update {
            text: "zhong".into(),
            caret: 5,
        });
        e.composition(&Composition::Cancel);
        assert!(e.place_caret(2., false));
        assert!(e.place_caret(4., true));
        assert_eq!(e.selected_text(), "中A");
        assert!(e.insert("x"));
        assert!(!e.place_caret(2., false));
    }
}
