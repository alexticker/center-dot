//! Single-line, UTF-8 text editing. The host supplies clipboard and IME events.
use std::{borrow::Cow, cell::RefCell, collections::VecDeque, fmt, ops::Range};

use unicode_segmentation::{GraphemeCursor, UnicodeSegmentation};

const HISTORY: usize = 64;
const LIMIT: usize = 4096;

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

type HitTest = Box<dyn Fn(&str, f32) -> usize>;

/// A bounded text buffer, selection and undo history. Positions are byte
/// offsets. Movement and deletion operate on extended grapheme clusters.
pub struct TextEdit {
    state: State,
    limit: usize,
    undo: VecDeque<State>,
    redo: Vec<State>,
    preedit: Option<(String, usize)>,
    // The skin owns text shaping. This map is replaced after each paint and
    // discarded on edits so stale glyph offsets never address new content.
    hit: RefCell<Option<HitTest>>,
}
impl fmt::Debug for TextEdit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TextEdit")
            .field("state", &self.state)
            .field("limit", &self.limit)
            .field("composing", &self.composing())
            .finish_non_exhaustive()
    }
}
impl Default for TextEdit {
    fn default() -> Self {
        Self::with_limit(LIMIT)
    }
}

fn single_line(text: &str, limit: usize) -> String {
    // One scalar of lookahead detects a cluster straddling the input limit.
    let mut line: String = text
        .chars()
        .filter(|c| !c.is_control() && !matches!(*c, '\u{2028}' | '\u{2029}'))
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
pub(crate) fn utf8_offset(text: &str, mut units: usize) -> usize {
    for (i, ch) in text.char_indices() {
        if units < ch.len_utf16() {
            return i;
        }
        units -= ch.len_utf16();
    }
    text.len()
}

impl TextEdit {
    pub fn new(text: &str) -> Self {
        let mut edit = Self::default();
        edit.set_text(text);
        edit
    }
    /// The limit counts Unicode scalar values. Set and paste stop before the
    /// first grapheme that would exceed that limit.
    pub fn with_limit(limit: usize) -> Self {
        Self {
            state: State::default(),
            limit,
            undo: VecDeque::new(),
            redo: Vec::new(),
            preedit: None,
            hit: RefCell::default(),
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
        let text = single_line(text, self.limit);
        self.state = State {
            caret: text.len(),
            anchor: text.len(),
            text,
        };
        self.preedit = None;
        self.hit.get_mut().take();
        self.undo.clear();
        self.redo.clear();
    }
    pub fn set_caret(&mut self, byte: usize, extend: bool) {
        self.preedit = None;
        self.state.caret = grapheme_boundary(self.text(), byte, false);
        if !extend {
            self.state.anchor = self.caret();
        }
    }
    pub fn select_all(&mut self) {
        self.set_caret(self.text().len(), false);
        self.state.anchor = 0;
    }
    pub(crate) fn cache_hit(&self, hit: impl Fn(&str, f32) -> usize + 'static) {
        self.hit.replace(Some(Box::new(hit)));
    }
    /// Place the caret using the last painted layout, in window DIPs.
    pub fn place_caret(&mut self, x: f32, extend: bool) -> bool {
        let Some(hit) = self.hit.get_mut() else {
            return false;
        };
        let byte = hit(&self.state.text, x);
        self.set_caret(byte, extend);
        true
    }

    fn replace(&mut self, range: Range<usize>, text: &str, select: bool) -> bool {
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
        let text = single_line(text, self.limit.saturating_sub(kept));
        !text.is_empty() && self.replace(self.selection(), &text, false)
    }
    pub fn undo(&mut self) -> bool {
        self.preedit = None;
        let Some(prior) = self.undo.pop_back() else {
            return false;
        };
        self.hit.get_mut().take();
        self.redo.push(std::mem::replace(&mut self.state, prior));
        true
    }
    pub fn redo(&mut self) -> bool {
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
        // Cancellation restores the same committed glyphs. Keep their hit
        // map so the click cancelling composition can also set the caret.
        self.preedit = match event {
            Composition::Update { text, caret } => {
                let at = text.floor_char_boundary((*caret).min(text.len()));
                let prefix = single_line(&text[..at], LIMIT);
                let line = single_line(text, LIMIT);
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

#[cfg(test)]
mod tests {
    use super::*;

    fn key(e: &mut TextEdit, code: u32, ctrl: bool, shift: bool) {
        assert!(e.input(code, ctrl, shift, None, |_| panic!("unexpected copy")));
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
        e.cache_hit(|_, x| x as usize);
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
