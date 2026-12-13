//! A single DirectWrite layout provides glyph positions for painting, hit
//! testing, IME placement and both directions of a selection.
//!
//! ```
//! use fluent_ui::text::{Composition, TextEdit};
//! let mut name = TextEdit::new("A");
//! name.composition(&Composition::Update { text: "zhong".into(), caret: 5 });
//! assert_eq!(name.text(), "A");
//! assert_eq!(name.display().text, "Azhong");
//! name.composition(&Composition::Commit("中".into()));
//! assert_eq!(name.text(), "A中");
//! assert!(name.undo());
//! assert_eq!(name.text(), "A");
//! ```
pub use crate::primitives::{Composition, TextEdit};
use crate::{
    Ui,
    draw::*,
    primitives::text::{grapheme_boundary, utf8_offset},
    tokens::{BODY, CONTROL_RADIUS},
    uia::Kind,
};
use std::ops::Range;
use windows::Win32::Graphics::{
    Direct2D::{Common::D2D_RECT_F as Rect, D2D1_DRAW_TEXT_OPTIONS_NONE},
    DirectWrite::{DWRITE_HIT_TEST_METRICS, DWRITE_TEXT_METRICS, IDWriteTextLayout},
};
use windows_core::BOOL;
use windows_numerics::Vector2;

fn hit(layout: &IDWriteTextLayout, text: &str, x: f32, y: f32) -> usize {
    let (mut trailing, mut inside, mut m) = (
        BOOL::default(),
        BOOL::default(),
        DWRITE_HIT_TEST_METRICS::default(),
    );
    if unsafe { layout.HitTestPoint(x, y, &mut trailing, &mut inside, &mut m) }.is_err() {
        return 0;
    }
    let position = m.textPosition + if trailing.as_bool() { m.length } else { 0 };
    grapheme_boundary(
        text,
        utf8_offset(text, position as usize),
        trailing.as_bool(),
    )
}

fn caret_x(layout: &IDWriteTextLayout, text: &str, byte: usize) -> f32 {
    let trailing = byte == text.len() && byte > 0;
    let at = if trailing {
        text.char_indices().next_back().map_or(0, |(i, _)| i)
    } else {
        byte
    };
    let units = text[..at].encode_utf16().count() as u32;
    let (mut x, mut y, mut m) = (0., 0., DWRITE_HIT_TEST_METRICS::default());
    unsafe {
        let _ = layout.HitTestTextPosition(units, trailing, &mut x, &mut y, &mut m);
    }
    x
}

fn runs(
    layout: &IDWriteTextLayout,
    text: &str,
    range: Range<usize>,
    origin: Vector2,
) -> Vec<DWRITE_HIT_TEST_METRICS> {
    let at = text[..range.start].encode_utf16().count() as u32;
    let len = text[range].encode_utf16().count() as u32;
    // Mixed left-to-right and right-to-left text can have disjoint runs.
    let mut count = 0;
    let mut metrics = vec![DWRITE_HIT_TEST_METRICS::default(); 1];
    let read = |buffer: &mut [DWRITE_HIT_TEST_METRICS], count: &mut u32| unsafe {
        layout.HitTestTextRange(at, len, origin.x, origin.y, Some(buffer), count)
    };
    if read(&mut metrics, &mut count).is_err() {
        if count <= 1 {
            return Vec::new();
        }
        metrics.resize(count as usize, DWRITE_HIT_TEST_METRICS::default());
        if read(&mut metrics, &mut count).is_err() {
            return Vec::new();
        }
    }
    metrics.truncate(count as usize);
    metrics
}

fn origin_x(width: f32, available: f32, cursor: f32, right: bool) -> f32 {
    let end = available - width;
    if right {
        end.max(-cursor)
    } else {
        (available - cursor).min(0.)
    }
}

impl<A: Copy + PartialEq, P: Copy + PartialEq> Ui<'_, A, P> {
    /// Single-line plain text with ValuePattern support. Keep the editor in
    /// application state and route focused input to its key and IME methods.
    pub fn text_box(&mut self, area: Rect, id: A, placeholder: &str, state: &TextEdit) {
        self.text_field(area, id, placeholder, state, false);
    }

    pub(super) fn text_field(
        &mut self,
        area: Rect,
        id: A,
        placeholder: &str,
        state: &TextEdit,
        search: bool,
    ) {
        let p = self.pal;
        let mut field = area;
        if search && !state.text().is_empty() {
            field.right -= 32.;
        }
        let (hover, _) = self.input.register(field, id, || {
            (
                placeholder.to_owned(),
                Kind::Search(state.text().to_owned()),
            )
        });
        self.input.set_paint_bounds(area);
        let focused = self.input.custom_focus(id);
        let fill = if focused {
            if p.high_contrast {
                p.window_bg
            } else if p.is_dark {
                crate::rgb(0x202020)
            } else {
                crate::rgb(0xffffff)
            }
        } else {
            lerp_color(p.control_fill, p.control_hover, hover)
        };
        fill_rounded_rect(self.rt, area, CONTROL_RADIUS, fill);
        stroke_rounded_rect(self.rt, area, CONTROL_RADIUS, 1., p.control_border);
        let w = area.right - area.left;
        let stroke = if focused { 2. } else { 1. };
        fill_rounded_rect(
            self.rt,
            rect_f(
                area.left + 2.,
                area.bottom - stroke,
                (w - 4.).max(0.),
                stroke,
            ),
            stroke / 2.,
            if focused {
                p.accent
            } else {
                p.control_strong_border
            },
        );
        let available = (w - if search { 50. } else { 22. }).max(0.);
        let inner = rect_f(area.left + 11., area.top, available, area.bottom - area.top);
        if state.text().is_empty() && (!focused || !state.composing()) {
            self.label(placeholder, inner, BODY, p.text_secondary);
        }
        self.edit_line(inner, area.left, state, focused, false);
    }

    /// The field's just-registered hit rectangle is already in client DIPs.
    /// Use that translation for clicks, not the canvas' dirty-tile transform.
    pub(super) fn edit_line(
        &mut self,
        area: Rect,
        field_left: f32,
        edit: &TextEdit,
        focused: bool,
        right: bool,
    ) {
        let (w, h) = (area.right - area.left, area.bottom - area.top);
        if w < 1. || h < 1. {
            return;
        }
        let view = edit.display();
        let text = if focused {
            view.text.as_ref()
        } else {
            edit.text()
        };
        let layout = edit_layout(self.dw, text, h);
        let (mut width, mut cursor) = (0., 0.);
        if let Some(line) = &layout {
            let mut m = DWRITE_TEXT_METRICS::default();
            unsafe {
                let _ = line.GetMetrics(&mut m);
            }
            width = m.widthIncludingTrailingWhitespace;
            if focused {
                cursor = caret_x(line, text, view.caret);
            }
        }
        let origin = Vector2 {
            x: area.left + origin_x(width, w - 1., cursor, right),
            y: area.top,
        };
        if !edit.composing() {
            let offset = self
                .input
                .get(self.input.cursor() - 1)
                .map_or(0., |target| target.area.left - field_left);
            let line = layout.clone();
            edit.cache_hit(move |text, x| {
                line.as_ref()
                    .map_or(0, |line| hit(line, text, x - offset - origin.x, h * 0.5))
            });
        }
        let cursor = rect_f(
            origin.x + cursor,
            area.top + (h - 18.).max(0.) * 0.5,
            1.,
            h.min(18.),
        );
        if focused {
            self.input.set_text_caret(cursor);
        }
        if !self.input.needs_paint(area) {
            return;
        }
        self.viewport(0., 0., area, |ui| {
            let p = ui.pal;
            if let Some(line) = &layout {
                let rt = ui.rt;
                let paint = |color| {
                    if let Ok(b) = brush(rt, color) {
                        unsafe {
                            rt.DrawTextLayout(origin, line, &b, D2D1_DRAW_TEXT_OPTIONS_NONE);
                        }
                    }
                };
                paint(p.text_primary);
                if focused && !view.selection.is_empty() {
                    for m in runs(line, text, view.selection, origin) {
                        let selected = rect_f(m.left, m.top, m.width, m.height);
                        fill_rect(ui.rt, selected, p.accent);
                        ui.viewport(0., 0., selected, |_| paint(p.accent_text));
                    }
                }
                if focused
                    && let Some(range) = view.composition
                    && !range.is_empty()
                {
                    for m in runs(line, text, range, origin) {
                        fill_rect(
                            ui.rt,
                            rect_f(m.left, m.top + m.height - 1., m.width, 1.),
                            p.accent,
                        );
                    }
                }
            }
            if focused && (!edit.selected() || edit.composing()) {
                fill_rect(ui.rt, cursor, p.text_primary);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn native_hit_offsets_never_split_a_surrogate_pair() {
        let text = "a中😀z";
        let bytes: Vec<_> = (0..=6).map(|at| utf8_offset(text, at)).collect();
        assert_eq!(bytes, [0, 1, 4, 4, 8, 9, 9]);
    }
    #[test]
    fn both_alignments_keep_the_active_caret_visible() {
        for right in [false, true] {
            for cursor in [0., 12., 74., 100.] {
                let x = origin_x(100., 38., cursor, right) + cursor;
                assert!((0. ..=38.).contains(&x));
            }
        }
        assert_eq!(origin_x(20., 38., 20., true), 18.);
    }
}
