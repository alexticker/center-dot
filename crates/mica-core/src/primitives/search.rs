//! Single-line Unicode query editing, independent of the search field visuals.
use super::{Composition, TextEdit};
use std::ops::Range;
pub(crate) const LIMIT: usize = 128;

#[derive(Debug)]
pub struct SearchBox {
    pub(crate) edit: TextEdit,
}

impl Default for SearchBox {
    fn default() -> Self {
        Self {
            edit: TextEdit::with_limit(LIMIT),
        }
    }
}

impl SearchBox {
    pub fn editor(&self) -> &TextEdit {
        &self.edit
    }
    /// Byte index at a UTF-8 character boundary.
    pub fn caret(&self) -> usize {
        self.edit.caret()
    }
    pub fn selected(&self) -> bool {
        self.edit.selected()
    }
    pub fn selection(&self) -> Range<usize> {
        self.edit.selection()
    }
    pub fn text(&self) -> &str {
        self.edit.text()
    }
    pub fn set_text(&mut self, text: &str) {
        self.edit.set_text(text);
    }
    pub fn select_all(&mut self) {
        self.edit.select_all();
    }
    pub fn set_selection(&mut self, range: Range<usize>) {
        self.edit.set_selection(range);
    }
    pub fn set_caret(&mut self, byte: usize, extend: bool) {
        self.edit.set_caret(byte, extend);
    }
    pub fn place_caret(&mut self, x: f32, extend: bool) -> bool {
        self.edit.place_caret(x, extend)
    }
    pub fn insert(&mut self, ch: char) {
        self.edit.insert(ch.encode_utf8(&mut [0; 4]));
    }
    pub fn composition(&mut self, event: &Composition) -> bool {
        self.edit.composition(event)
    }
    pub fn composing(&self) -> bool {
        self.edit.composing()
    }
    /// Returns true for keys consumed by the editor, including caret movement.
    pub fn key_with_paste(&mut self, key: u32, ctrl: bool, paste: Option<&str>) -> bool {
        self.edit.input(key, ctrl, false, paste, |_| false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pasting_filters_controls_and_respects_the_character_limit() {
        let mut state = SearchBox::default();
        state.set_text("replace me");
        state.select_all();
        state.key_with_paste(86, true, Some(&"中\n😀".repeat(LIMIT)));
        assert_eq!(state.text(), "中😀".repeat(LIMIT / 2));
        assert_eq!(state.caret(), state.text().len());
    }
    #[test]
    fn query_edits_use_unicode_boundaries() {
        let mut s = SearchBox::default();
        s.set_text("滑块😀");
        s.key(37, false);
        s.key(8, false);
        s.insert('条');
        assert_eq!(s.text(), "滑条😀");
        s.key(46, false);
        assert_eq!(s.text(), "滑条");
        s.key(65, true);
        s.insert('a');
        assert_eq!(s.text(), "a");
        s.set_text(&"中".repeat(180));
        assert_eq!(s.text().chars().count(), LIMIT);
    }
}
