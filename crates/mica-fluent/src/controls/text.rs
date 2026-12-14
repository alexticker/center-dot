//! A single DirectWrite layout provides glyph positions for painting, hit
//! testing, IME placement and both directions of a selection.
//!
//! ```
//! use mica_core::text::{Composition, TextEdit};
//! let mut name = TextEdit::new("A");
//! name.composition(&Composition::Update { text: "zhong".into(), caret: 5 });
//! assert_eq!(name.text(), "A");
//! assert_eq!(name.display().text, "Azhong");
//! name.composition(&Composition::Commit("中".into()));
//! assert_eq!(name.text(), "A中");
//! assert!(name.undo());
//! assert_eq!(name.text(), "A");
//! ```
use crate::{
    WidgetContext,
    draw::*,
    tokens::{BODY, CONTROL_RADIUS},
    uia::Kind,
};
pub(crate) use mica_core::text::TextEdit;
#[cfg(test)]
pub(crate) use mica_core::text::{Composition, edit::TextInputClient};

use windows::Win32::Graphics::{
    Direct2D::{Common::D2D_RECT_F as Rect, D2D1_DRAW_TEXT_OPTIONS_NONE},
    DirectWrite::DWRITE_TEXT_METRICS,
};

use windows_numerics::Vector2;

use mica_core::text::{Editor, Geometry, caret, runs};
fn origin_x(width: f32, available: f32, cursor: f32, right: bool) -> f32 {
    let end = available - width;
    if right {
        end.max(-cursor)
    } else {
        (available - cursor).min(0.)
    }
}

pub(crate) enum Field {
    Plain,
    Search { show_icon: bool },
}

pub(crate) trait TextControls<A, P>: Sized {
    fn text_box(&mut self, area: Rect, id: A, placeholder: &str, state: &TextEdit);
    fn text_field(&mut self, area: Rect, id: A, placeholder: &str, state: &TextEdit, kind: Field);
    fn edit_line(
        &mut self,
        area: Rect,
        field_left: f32,
        edit: &TextEdit,
        focused: bool,
        right: bool,
    );
}
impl<A: Copy + PartialEq, P: Copy + PartialEq> TextControls<A, P> for WidgetContext<'_, A, P> {
    /// Plain text with ValuePattern and TextPattern support. Keep the editor in
    /// application state and route focused input to its key and IME methods.
    fn text_box(&mut self, area: Rect, id: A, placeholder: &str, state: &TextEdit) {
        self.text_field(area, id, placeholder, state, Field::Plain);
    }

    fn text_field(&mut self, area: Rect, id: A, placeholder: &str, state: &TextEdit, kind: Field) {
        let p = self.pal;
        let show_icon = matches!(kind, Field::Search { show_icon: true });
        let mut field = area;
        if show_icon && !state.text().is_empty() {
            field.right -= 32.;
        }
        let (hover, _) = self.input.register_editor(field, id, || {
            (
                placeholder.to_owned(),
                match kind {
                    Field::Search { .. } => Kind::Search(state.text().to_owned()),
                    Field::Plain => Kind::Text(state.text().to_owned()),
                },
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
        let available = (w - if show_icon { 50. } else { 22. }).max(0.);
        let pad = if state.is_multiline() { 6. } else { 0. };
        let inner = rect_f(
            area.left + 11.,
            area.top + pad,
            available,
            (area.bottom - area.top - 2. * pad).max(0.),
        );
        if state.text().is_empty() && (!focused || !state.composing()) {
            let mut prompt = inner;
            if state.is_multiline() {
                prompt.bottom = prompt.bottom.min(prompt.top + crate::style::text_size(22.));
            }
            self.label(placeholder, prompt, BODY, p.text_secondary);
        }
        self.edit_line(inner, area.left, state, focused, false);
    }

    /// The field's just-registered hit rectangle is already in client DIPs.
    /// Use that translation for clicks, not the canvas' dirty-tile transform.
    fn edit_line(
        &mut self,
        area: Rect,
        field_left: f32,
        edit: &TextEdit,
        focused: bool,
        right: bool,
    ) {
        let (w, h) = (area.right - area.left, area.bottom - area.top);
        let project = |ui: &mut Self, geometry: Geometry| {
            if !right {
                ui.input.attach_editor(|| Editor {
                    policy: edit.policy(),
                    selection: edit.selection(),
                    caret: edit.caret(),
                    geometry: geometry.clone(),
                });
            }
            edit.cache_hit(geometry);
        };
        if w < 1. || h < 1. {
            // Keep UIA policy and selection, dropping the previous size's hit map.
            project(self, Geometry::default());
            return;
        }
        let view = edit.display();
        let text = if focused {
            view.text.as_ref()
        } else {
            edit.text()
        };
        let multiline = edit.is_multiline();
        let shape = |text: &str| {
            if multiline {
                multiline_layout(self.dw, text, w - 1.)
            } else {
                edit_layout(self.dw, text, h)
            }
        };
        let layout = shape(text);
        let top = if multiline {
            0.
        } else {
            (h - 18.).max(0.) * 0.5
        };
        let mut cursor = rect_f(0., top, 1., h.min(18.));
        let (mut width, mut total) = (0., 0.);
        if let Some(line) = &layout {
            let mut m = DWRITE_TEXT_METRICS::default();
            unsafe {
                let _ = line.GetMetrics(&mut m);
            }
            width = m.widthIncludingTrailingWhitespace;
            total = m.height;
            if focused {
                cursor = caret(line, text, view.caret);
            }
        }
        let origin = Vector2 {
            x: area.left
                + if multiline {
                    0.
                } else {
                    origin_x(width, w - 1., cursor.left, right)
                },
            y: area.top
                - if multiline {
                    edit.scroll_offset(h, total, cursor.top..cursor.bottom, focused)
                } else {
                    0.
                },
        };
        let field = self
            .input
            .get(self.input.cursor() - 1)
            .expect("registered editor")
            .area;
        let (dx, dy) = (
            field.left - field_left,
            field.top - area.top + if multiline { 6. } else { 0. },
        );
        let geometry = Geometry {
            origin: Vector2 {
                x: origin.x + dx,
                y: origin.y + dy,
            },
            clip: rect_f(area.left + dx, area.top + dy, w, h),
            line: if text == edit.text() {
                layout.clone()
            } else {
                shape(edit.text())
            },
            multiline,
        };
        project(self, geometry);
        let cursor = rect_f(
            origin.x + cursor.left,
            origin.y + cursor.top,
            1.,
            h.min(cursor.bottom - cursor.top),
        );
        if focused && !edit.is_read_only() {
            let y = cursor
                .top
                .clamp(area.top, area.bottom - (cursor.bottom - cursor.top).min(h));
            self.input
                .set_text_caret(rect_f(cursor.left, y, 1., cursor.bottom - cursor.top));
        }
        if let Some(scroll) = edit.scroll() {
            self.editor_scope(area, scroll, f64::from((total - h).max(0.)));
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
            if focused && !edit.is_read_only() && (!edit.selected() || edit.composing()) {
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
        let bytes: Vec<_> = (0..=6)
            .map(|at| mica_core::text::edit::utf8_offset(text, at))
            .collect();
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
