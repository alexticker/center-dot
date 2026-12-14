//! Integer editing without a drawing context or access to the system clipboard.
use super::{Composition, TextEdit};
use std::ops::Range;

/// A draft for one integer field. Click or Tab starts with the value selected.
/// The host retains the committed value while this draft is active.
#[derive(Debug)]
pub struct NumberEdit {
    pub(crate) edit: TextEdit,
}

impl NumberEdit {
    pub fn editor(&self) -> &TextEdit {
        &self.edit
    }
    pub fn new(value: i32) -> Self {
        let mut edit = TextEdit::new(&value.to_string());
        edit.select_all();
        Self { edit }
    }
    pub fn text(&self) -> &str {
        self.edit.text()
    }
    pub fn caret(&self) -> usize {
        self.edit.caret()
    }
    pub fn selected(&self) -> bool {
        self.edit.selected()
    }
    pub fn selection(&self) -> Range<usize> {
        self.edit.selection()
    }
    pub fn set_caret(&mut self, byte: usize, extend: bool) {
        self.edit.set_caret(byte, extend);
    }
    pub fn place_caret(&mut self, x: f32, extend: bool) -> bool {
        self.edit.place_caret(x, extend)
    }
    pub fn composing(&self) -> bool {
        self.edit.composing()
    }
    pub fn value(&self) -> Option<i32> {
        self.text().parse().ok()
    }

    /// Consume the draft on blur, Enter, Escape or Tab. Incomplete entries
    /// (including a lone sign) and cancellation keep the committed value.
    pub fn finish(self, current: i32, (lo, hi): (i32, i32), apply: bool) -> i32 {
        if apply && let Some(value) = self.value() {
            value.clamp(lo, hi)
        } else {
            current
        }
    }

    /// Supply paste text only for Ctrl+V. The platform adapter handles native reads.
    pub fn key_with_paste(
        &mut self,
        key: u32,
        ctrl: bool,
        current: i32,
        bounds: (i32, i32),
        paste: Option<&str>,
    ) -> EditResult {
        self.key_input((key, ctrl, false), current, bounds, paste, |_| false)
    }
    pub(crate) fn key_input(
        &mut self,
        (key, ctrl, shift): (u32, bool, bool),
        current: i32,
        (lo, hi): (i32, i32),
        paste: Option<&str>,
        copy: impl FnOnce(&str) -> bool,
    ) -> EditResult {
        if self.composing() {
            self.edit.input(key, ctrl, shift, None, copy);
            return EditResult::Editing;
        }
        match key {
            9 => return EditResult::Next,
            13 => return EditResult::Commit,
            27 => return EditResult::Cancel,
            38 | 40 => {
                let value = self
                    .value()
                    .unwrap_or(current)
                    .saturating_add(if key == 38 { 1 } else { -1 })
                    .clamp(lo, hi);
                self.edit.replace_all_selected(&value.to_string());
            }
            86 if ctrl => {
                if let Some(text) = paste {
                    self.number(text.trim(), (lo, hi));
                }
            }
            _ => {
                self.edit.input(key, ctrl, shift, None, copy);
            }
        }
        EditResult::Editing
    }

    fn insert(&mut self, text: &str, (lo, hi): (i32, i32)) -> bool {
        let width = lo.unsigned_abs().max(hi.unsigned_abs()).max(100).ilog10() as usize + 1;
        // An invalid paste or IME commit must not replace the current selection.
        text.len() <= width + 1
            && self.edit.insert_checked(text, |value| {
                let digits = if lo < 0 {
                    value.strip_prefix(['-', '+']).unwrap_or(value)
                } else {
                    value
                };
                digits.len() <= width && digits.bytes().all(|b| b.is_ascii_digit())
            })
    }
    pub fn number(&mut self, text: &str, bounds: (i32, i32)) {
        self.insert(text, bounds);
    }
    pub fn character(&mut self, ch: char, bounds: (i32, i32)) {
        self.number(ch.encode_utf8(&mut [0; 4]), bounds);
    }
    pub fn composition(&mut self, event: &Composition, bounds: (i32, i32)) -> bool {
        if let Composition::Commit(text) = event {
            self.edit.composition(&Composition::Cancel);
            self.insert(text, bounds)
        } else {
            self.edit.composition(event)
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum EditResult {
    Editing,
    Commit,
    Next,
    Cancel,
}

impl EditResult {
    /// End the draft when needed, passing whether to apply it. Keep keyboard
    /// focus on the field. Only Tab (including Shift+Tab) goes on to the host.
    pub fn dispatch(self, finish: impl FnOnce(bool)) -> bool {
        if self != Self::Editing {
            finish(self != Self::Cancel);
        }
        self != Self::Next
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn composition_is_validated_before_it_replaces_any_digits() {
        let mut e = NumberEdit::new(-325);
        let bounds = (-9999, 9999);
        e.set_caret(2, false);
        e.set_caret(4, true);
        e.composition(
            &Composition::Update {
                text: "二".into(),
                caret: 3,
            },
            bounds,
        );
        assert_eq!(e.value(), Some(-325));
        assert!(!e.composition(&Composition::Commit("二".into()), bounds));
        assert!(!e.composing());
        assert_eq!(e.selection(), 2..4);
        assert!(e.composition(&Composition::Commit("44".into()), bounds));
        assert_eq!(e.value(), Some(-344));
        e.key_with_paste(38, false, -325, bounds, None);
        assert_eq!(e.value(), Some(-343));
        e.key_with_paste(90, true, -325, bounds, None);
        assert_eq!(e.value(), Some(-344));
        e.key_with_paste(90, true, -325, bounds, None);
        assert_eq!(e.value(), Some(-325));
        assert_eq!(e.selection(), 2..4);
    }
    #[test]
    fn commit_cancel_and_tab_share_one_draft_policy() {
        for (key, draft, expected, handled) in [
            (13, "999", 100, true),
            (13, "0", 10, true),
            (27, "75", 40, true),
            (9, "75", 75, false),
            (9, "", 40, false),
        ] {
            let mut edit = NumberEdit::new(40);
            let bounds = (10, 100);
            edit.handle_key(8, false, 40, bounds);
            for ch in draft.chars() {
                edit.character(ch, bounds);
            }
            let result = edit.handle_key(key, false, 40, bounds);
            let mut value = None;
            assert_eq!(
                result.dispatch(|apply| {
                    value = Some(edit.finish(40, bounds, apply));
                }),
                handled
            );
            assert_eq!(value, Some(expected));
        }
    }

    #[test]
    fn incomplete_draft_preserves_the_committed_offset() {
        let bounds = (-9999, 9999);
        let mut edit = NumberEdit::new(750);
        edit.character('-', bounds);
        assert!(
            edit.handle_key(37, false, 750, bounds)
                .dispatch(|_| panic!("cursor movement ended the draft"))
        );
        assert_eq!(edit.finish(750, bounds, true), 750);
    }

    #[test]
    fn pasted_numbers_follow_typing_rules_without_a_clipboard() {
        let mut edit = NumberEdit::new(35);
        edit.key_with_paste(86, true, 35, (-256, 256), Some(" -42 "));
        assert_eq!(edit.value(), Some(-42));
        edit.key_with_paste(86, true, 35, (-256, 256), Some("px"));
        assert_eq!(edit.text(), "-42");
    }
    #[test]
    fn unsigned_fields_reject_signs_and_units() {
        let mut e = NumberEdit::new(4);
        for s in ["-1", "+1", "2.5", "100%", "12 px"] {
            e.number(s, (0, 100));
            assert_eq!(e.text(), "4");
            assert!(e.selected());
        }
        e.number("100", (0, 100));
        assert_eq!(e.text(), "100");
        e.edit.select_all();
        e.number("0", (0, 100));
        assert_eq!(e.text(), "0");
    }

    #[test]
    fn edit_signed_pixels() {
        let mut e = NumberEdit::new(50);
        e.number("-", (-9999, 9999));
        e.number("1", (-9999, 9999));
        e.number("-3", (-9999, 9999));
        e.number("a", (-9999, 9999));
        assert_eq!(e.text(), "-1");
        e.key_with_paste(37, false, 50, (-9999, 9999), None);
        e.number("2", (-9999, 9999));
        assert_eq!(e.text(), "-21");
        e.key_with_paste(8, false, 50, (-9999, 9999), None);
        e.key_with_paste(46, false, 50, (-9999, 9999), None);
        assert_eq!(e.text(), "-");
        e.edit.select_all();
        e.number("+9999", (-9999, 9999));
        e.number("0", (-9999, 9999));
        assert_eq!(e.text(), "+9999");
    }
}
