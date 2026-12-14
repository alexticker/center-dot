//! Per-window IMM32 adapter for an inline, single-line text editor.
//! The application owns the preedit text. The IME owns its candidate UI.

use crate::primitives::text::{Composition, utf8_offset};
use windows::Win32::{
    Foundation::{HWND, LPARAM, POINT, RECT, WPARAM},
    UI::{
        Input::Ime::{
            CANDIDATEFORM, CFS_EXCLUDE, CFS_POINT, COMPOSITIONFORM, CPS_CANCEL, CS_INSERTCHAR,
            CS_NOMOVECARET, GCS_COMPSTR, GCS_CURSORPOS, GCS_RESULTSTR, HIMC,
            IME_COMPOSITION_STRING, ISC_SHOWUICOMPOSITIONWINDOW, ImmGetCompositionStringW,
            ImmGetContext, ImmNotifyIME, ImmReleaseContext, ImmSetCandidateWindow,
            ImmSetCompositionWindow, NI_COMPOSITIONSTR,
        },
        WindowsAndMessaging::{WM_IME_COMPOSITION, WM_IME_ENDCOMPOSITION, WM_IME_STARTCOMPOSITION},
    },
};

/// Pass this lParam to DefWindowProcW for WM_IME_SETCONTEXT. Suppress only
/// the duplicate system composition window, leaving candidate lists intact.
pub fn set_context_lparam(l: LPARAM) -> LPARAM {
    LPARAM(l.0 & !(ISC_SHOWUICOMPOSITIONWINDOW as isize))
}

// The input context is borrowed from the HWND, never owned or destroyed.
struct Context(HWND, HIMC);
impl Context {
    fn get(h: HWND) -> Option<Self> {
        let context = unsafe { ImmGetContext(h) };
        if context.is_invalid() {
            None
        } else {
            Some(Self(h, context))
        }
    }

    fn query(&self, field: IME_COMPOSITION_STRING) -> i32 {
        unsafe { ImmGetCompositionStringW(self.1, field, None, 0) }
    }

    fn text(&self, field: IME_COMPOSITION_STRING) -> Option<String> {
        // IMM returns bytes for Unicode strings, excluding the terminator.
        let bytes = u32::try_from(self.query(field)).ok()?;
        if bytes == 0 {
            return Some(String::new());
        }
        if !bytes.is_multiple_of(2) {
            return None;
        }
        let mut buffer = vec![0u16; bytes as usize / 2];
        let read = unsafe {
            ImmGetCompositionStringW(self.1, field, Some(buffer.as_mut_ptr().cast()), bytes)
        };
        decode_text(&buffer, read)
    }

    fn position(&self, caret: RECT) {
        let (composition, candidate) = forms(caret);
        unsafe {
            let _ = ImmSetCompositionWindow(self.1, &composition);
            let _ = ImmSetCandidateWindow(self.1, &candidate);
        }
    }
}
impl Drop for Context {
    fn drop(&mut self) {
        unsafe {
            let _ = ImmReleaseContext(self.0, self.1);
        }
    }
}

fn forms(caret: RECT) -> (COMPOSITIONFORM, CANDIDATEFORM) {
    let composition = COMPOSITIONFORM {
        dwStyle: CFS_POINT,
        ptCurrentPos: POINT {
            x: caret.left,
            y: caret.top,
        },
        rcArea: caret,
    };
    let candidate = CANDIDATEFORM {
        dwIndex: 0,
        dwStyle: CFS_EXCLUDE,
        ptCurrentPos: POINT {
            x: caret.left,
            y: caret.bottom,
        },
        rcArea: caret,
    };
    (composition, candidate)
}

fn decode_text(buffer: &[u16], bytes: i32) -> Option<String> {
    let bytes = usize::try_from(bytes).ok()?;
    if !bytes.is_multiple_of(2) {
        return None;
    }
    Some(String::from_utf16_lossy(buffer.get(..bytes / 2)?))
}

/// Store one adapter per HWND. Set a caret for the active editor and cancel
/// any ongoing composition before moving focus to a different field.
#[derive(Default)]
pub struct Ime {
    caret: Option<RECT>,
    // Some IMEs send cursor-only changes between preedit string updates.
    preedit: Option<String>,
}

impl Ime {
    pub fn composing(&self) -> bool {
        self.preedit.is_some()
    }

    /// Caret bounds in physical client pixels, after scrolling and DPI scaling.
    pub fn set_caret(&mut self, h: HWND, caret: Option<RECT>) {
        if self.caret == caret {
            return;
        }
        self.caret = caret;
        if self.composing()
            && let Some(rect) = caret
            && let Some(context) = Context::get(h)
        {
            context.position(rect);
        }
    }

    /// Stop the native composition. Send Composition::Cancel to the editor
    /// only when this returns true. Clear local state before notifying IMM,
    /// which may synchronously send WM_IME_ENDCOMPOSITION.
    pub fn cancel(&mut self, h: HWND) -> bool {
        if self.preedit.take().is_none() {
            return false;
        }
        if let Some(context) = Context::get(h) {
            unsafe {
                let _ = ImmNotifyIME(context.1, NI_COMPOSITIONSTR, CPS_CANCEL, 0);
            }
        }
        true
    }

    /// Route messages here while an editor is active, including the interval
    /// before it paints its first caret. None delegates to DefWindowProcW. A consumed result must not also
    /// produce a WM_IME_CHAR through the default procedure.
    pub fn message(&mut self, h: HWND, msg: u32, w: WPARAM, l: LPARAM) -> Option<Vec<Composition>> {
        match msg {
            WM_IME_STARTCOMPOSITION => {
                let context = Context::get(h)?;
                if let Some(caret) = self.caret {
                    context.position(caret);
                }
                Some(self.start())
            }
            WM_IME_ENDCOMPOSITION => Some(self.end()),
            WM_IME_COMPOSITION => {
                let flags = IME_COMPOSITION_STRING(l.0 as u32);
                if flags.0 & !(CS_INSERTCHAR | CS_NOMOVECARET) == 0 {
                    if flags.0 & CS_INSERTCHAR != 0
                        && let Some(ch) = char::from_u32(w.0 as u32)
                    {
                        let at = if flags.0 & CS_NOMOVECARET != 0 {
                            0
                        } else {
                            ch.len_utf16()
                        };
                        return Some(self.apply(None, Some(ch.to_string()), Some(at)));
                    }
                    return Some(self.end());
                }
                let context = Context::get(h)?;
                if !self.composing()
                    && let Some(caret) = self.caret
                {
                    context.position(caret);
                }
                let result = if flags.contains(GCS_RESULTSTR) {
                    Some(context.text(GCS_RESULTSTR)?)
                } else {
                    None
                };
                let preedit = if flags.contains(GCS_COMPSTR) {
                    context.text(GCS_COMPSTR)
                } else {
                    None
                };
                let cursor = if preedit.is_some() || flags.contains(GCS_CURSORPOS) {
                    usize::try_from(context.query(GCS_CURSORPOS)).ok()
                } else {
                    None
                };
                Some(self.apply(result, preedit, cursor))
            }
            _ => None,
        }
    }

    fn start(&mut self) -> Vec<Composition> {
        self.preedit = Some(String::new());
        vec![Composition::Update {
            text: String::new(),
            caret: 0,
        }]
    }

    fn end(&mut self) -> Vec<Composition> {
        self.preedit
            .take()
            .map_or_else(Vec::new, |_| vec![Composition::Cancel])
    }

    // A partial conversion can commit the leading text and begin a second
    // composition in a single WM_IME_COMPOSITION. Preserve this order.
    fn apply(
        &mut self,
        result: Option<String>,
        preedit: Option<String>,
        cursor: Option<usize>,
    ) -> Vec<Composition> {
        let mut events = Vec::new();
        if let Some(result) = result {
            if result.is_empty() {
                events = self.end();
            } else {
                self.preedit = None;
                events.push(Composition::Commit(result));
            }
        }
        if let Some(text) = preedit {
            // A zero-length replacement clears the remaining composition.
            // A later END message must not send a second cancellation.
            if text.is_empty() {
                events.extend(self.end());
                return events;
            }
            self.preedit = Some(text);
        } else if cursor.is_none() {
            return events;
        }
        if let Some(text) = &self.preedit {
            // GCS_CURSORPOS uses UTF-16 units, just like DirectWrite.
            let caret = cursor.map_or(text.len(), |at| utf8_offset(text, at));
            events.push(Composition::Update {
                text: text.clone(),
                caret,
            });
        }
        events
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::primitives::text::Composition::*;

    #[test]
    fn inline_insert_messages_respect_no_move_and_cancel_only_once() {
        let mut ime = Ime::default();
        // These inline payloads never query the native input context.
        for (flags, caret) in [(CS_INSERTCHAR | CS_NOMOVECARET, 0), (CS_INSERTCHAR, 3)] {
            let update = ime.message(
                HWND::default(),
                WM_IME_COMPOSITION,
                WPARAM('拼' as usize),
                LPARAM(flags as isize),
            );
            assert_eq!(
                update,
                Some(vec![Update {
                    text: "拼".into(),
                    caret
                }])
            );
            assert!(ime.composing());
        }
        assert_eq!(
            ime.message(HWND::default(), WM_IME_COMPOSITION, WPARAM(0), LPARAM(0)),
            Some(vec![Cancel])
        );
        assert_eq!(
            ime.message(HWND::default(), WM_IME_ENDCOMPOSITION, WPARAM(0), LPARAM(0)),
            Some(vec![])
        );
        assert!(!ime.composing());
    }

    #[test]
    fn imm_payload_lengths_are_bytes_and_cursor_offsets_are_utf16() {
        let wide: Vec<_> = "中😀a".encode_utf16().collect();
        let text = decode_text(&wide, 8).unwrap();
        assert_eq!(text, "中😀a");
        assert_eq!(decode_text(&wide, 6).as_deref(), Some("中😀"));
        assert_eq!(decode_text(&[0xd800], 2).as_deref(), Some("�"));
        for invalid in [-2, -1, 1, 7, 10] {
            assert_eq!(decode_text(&wide, invalid), None);
        }
        assert_eq!(
            [0, 1, 2, 3, 4, usize::MAX].map(|n| utf8_offset(&text, n)),
            [0, 3, 3, 7, 8, 8]
        );
    }

    #[test]
    fn partial_commit_precedes_new_preedit_and_cursor_only_changes() {
        let mut ime = Ime::default();
        assert_eq!(
            ime.apply(None, Some("ni".into()), None),
            [Update {
                text: "ni".into(),
                caret: 2
            }]
        );
        assert!(ime.composing());
        assert_eq!(
            ime.apply(Some("你".into()), Some("😀好".into()), Some(2)),
            [
                Commit("你".into()),
                Update {
                    text: "😀好".into(),
                    caret: 4
                }
            ]
        );
        assert_eq!(
            ime.apply(None, None, Some(3)),
            [Update {
                text: "😀好".into(),
                caret: 7
            }]
        );
        assert_eq!(
            ime.apply(Some("好".into()), Some(String::new()), Some(0)),
            [Commit("好".into())]
        );
        assert!(!ime.composing());
        assert!(ime.end().is_empty());
    }

    #[test]
    fn partial_commit_and_cancel_only_replace_the_initial_selection_once() {
        use crate::primitives::TextEdit;
        let mut field = TextEdit::new("A旧B");
        field.set_caret(1, false);
        field.set_caret(4, true);
        let mut ime = Ime::default();
        for event in ime.start() {
            field.composition(&event);
        }
        assert!(field.composing() && ime.composing());
        for event in ime.apply(None, Some("nihao".into()), Some(2)) {
            field.composition(&event);
        }
        assert_eq!(field.display().text, "AnihaoB");
        for event in ime.apply(Some("你".into()), Some("hao".into()), Some(3)) {
            field.composition(&event);
        }
        assert_eq!(field.text(), "A你B");
        assert_eq!(field.display().text, "A你haoB");
        for event in ime.end() {
            field.composition(&event);
        }
        assert!(!field.composing() && !ime.composing());
        assert_eq!(field.text(), "A你B");
        assert!(field.undo());
        assert_eq!(field.selected_text(), "旧");
        assert!(!field.undo());
    }

    #[test]
    fn clearing_the_preedit_ends_key_capture_even_without_an_end_message() {
        let mut ime = Ime::default();
        ime.apply(None, Some("zhong".into()), Some(4));
        assert_eq!(ime.apply(None, Some(String::new()), Some(0)), [Cancel]);
        assert!(!ime.composing());
        assert!(ime.apply(None, None, Some(0)).is_empty());
        assert!(ime.end().is_empty());
    }

    #[test]
    fn cancellation_is_reported_once_and_never_commits_an_empty_string() {
        let mut ime = Ime::default();
        ime.apply(None, Some("拼".into()), None);
        assert_eq!(ime.end(), [Cancel]);
        assert!(ime.end().is_empty());
        ime.apply(None, Some("pin".into()), None);
        assert_eq!(ime.apply(Some(String::new()), None, None), [Cancel]);
        assert!(
            ime.apply(Some(String::new()), Some(String::new()), Some(0))
                .is_empty()
        );
        assert!(!ime.composing());
    }

    #[test]
    fn candidate_excludes_the_physical_caret_and_keeps_its_visibility_flag() {
        let caret = RECT {
            left: 45,
            top: 80,
            right: 47,
            bottom: 110,
        };
        let (composition, candidate) = forms(caret);
        assert_eq!(composition.ptCurrentPos, POINT { x: 45, y: 80 });
        assert_eq!(candidate.ptCurrentPos, POINT { x: 45, y: 110 });
        assert_eq!(candidate.rcArea, caret);
        assert_eq!(candidate.dwStyle, CFS_EXCLUDE);
        let flags = ISC_SHOWUICOMPOSITIONWINDOW | 0xf;
        assert_eq!(set_context_lparam(LPARAM(flags as isize)).0, 0xf);
    }
}
