//! NumberBox and slider presentation. Editing state lives in [mica_core::text].
#[cfg(test)]
use crate::input::fraction;
use crate::{WidgetContext, draw::*, tokens::SLIDER_THUMB_INSET, uia::Kind};
use crate::{controls::text::TextControls, paint::FluentPaint};
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;

#[cfg(test)]
pub(crate) use mica_core::text::EditResult;
pub(crate) use mica_core::text::NumberEdit;
/// The editor may cover a larger range than the slider.
pub struct NumberBox<'a, A> {
    pub name: &'a str,
    pub action: A,
    pub value: i32,
    pub bounds: (i32, i32),
    pub unit: &'a str,
    pub edit: Option<&'a NumberEdit>,
}
impl<A> NumberBox<'_, A> {
    fn suffix_width(&self) -> f32 {
        if self.unit.is_empty() {
            10.
        } else {
            (label_width(self.unit, 13., WEIGHT_NORMAL).ceil() + 8.).max(26.)
        }
    }
    pub(crate) fn desired_size(&self) -> crate::layout::Size {
        let width = [self.bounds.0, self.bounds.1]
            .into_iter()
            .map(|n| label_width(&n.to_string(), 14., WEIGHT_NORMAL).ceil())
            .fold(0., f32::max);
        crate::layout::Size::new(
            (width + 8. + self.suffix_width()).max(72.),
            crate::style::control_height(),
        )
    }
}
pub struct Slider<'a, A> {
    pub name: &'a str,
    pub action: A,
    pub value: i32,
    pub bounds: (i32, i32),
}
fn layout(left: f32, right: f32, y: f32) -> (D2D_RECT_F, D2D_RECT_F) {
    const BOX_WIDTH: f32 = 72.;
    let width = (right - left).max(0.);
    let pad = ((width - BOX_WIDTH) * 0.5).clamp(0., 16.);
    let editor_width = BOX_WIDTH.min(width);
    let box_left = left + width - pad - editor_width;
    let end = box_left - SLIDER_THUMB_INSET - 8.;
    // Compress the label column before the track becomes too short to drag.
    // Keep room for a compact row's icon, label and thumb.
    let track_left = (left + 188.)
        .min(end - 48.)
        .max(left + 120. + SLIDER_THUMB_INSET);
    (
        rect_f(track_left, y + 18., (end - track_left).max(0.), 20.),
        rect_f(box_left, y + 12., editor_width, 32.),
    )
}
pub(crate) trait NumberControls<A, P>: Sized {
    fn slider_number(
        &mut self,
        y: f32,
        slider_action: A,
        slider_bounds: (i32, i32),
        field: NumberBox<'_, A>,
    );
    fn slider(&mut self, r: D2D_RECT_F, slider: Slider<'_, A>);
    fn number_box(&mut self, r: D2D_RECT_F, field: NumberBox<'_, A>);
}
impl<A: Copy + PartialEq, P: Copy + PartialEq> NumberControls<A, P> for WidgetContext<'_, A, P> {
    /// Keep the numeric editor available when the row is too narrow to fit
    /// both controls after the label column.
    fn slider_number(
        &mut self,
        y: f32,
        slider_action: A,
        slider_bounds: (i32, i32),
        field: NumberBox<'_, A>,
    ) {
        let (track, box_rect) = layout(self.left, self.right(), y);
        if track.right > track.left {
            self.slider(
                track,
                Slider {
                    name: field.name,
                    action: slider_action,
                    value: field.value,
                    bounds: slider_bounds,
                },
            );
        }
        if box_rect.right > box_rect.left {
            self.number_box(box_rect, field);
        }
    }
    fn slider(&mut self, r: D2D_RECT_F, slider: Slider<'_, A>) {
        let Slider {
            name,
            action,
            value,
            bounds: (lo, hi),
        } = slider;
        let area = rect_f(
            r.left - SLIDER_THUMB_INSET,
            r.top - 9.,
            r.right - r.left + 2. * SLIDER_THUMB_INSET,
            38.,
        );
        let mut control = self.control(area);
        let state = control.slider(
            action,
            name,
            value,
            (lo, hi),
            crate::tokens::SLIDER_GEOMETRY,
        );
        control.paint(|surface, _| surface.paint_slider(r, state));
    }
    fn number_box(&mut self, r: D2D_RECT_F, field: NumberBox<'_, A>) {
        let suffix = field.suffix_width().min((r.right - r.left).max(0.));
        let NumberBox {
            name,
            action,
            value,
            bounds: (lo, hi),
            edit,
            unit,
        } = field;
        let value = value.to_string();
        let text = edit.map_or(value.as_str(), |e| e.text());
        let (over, _) = self.input.register_editor(r, action, || {
            (name.to_owned(), Kind::Edit(lo, hi, text.to_owned()))
        });
        // A draft owns the focus treatment only on its actual focus node.
        // Once committed, keyboard focus uses the ordinary outer focus ring.
        let edit = edit.filter(|_| self.input.custom_focus(action));
        if edit.is_none() && !self.input.needs_paint(r) {
            return;
        }
        let p = self.pal;
        fill_rounded_rect(
            self.rt,
            r,
            4.,
            if edit.is_some() {
                p.window_bg
            } else {
                lerp_color(p.control_fill, p.control_hover, over)
            },
        );
        stroke_rounded_rect(self.rt, r, 4., 1., p.control_border);
        let line = if edit.is_some() { 2. } else { 1. };
        fill_rounded_rect(
            self.rt,
            rect_f(r.left + 2., r.bottom - line, r.right - r.left - 4., line),
            line / 2.,
            if edit.is_some() {
                p.accent
            } else {
                p.control_elevation_edge
            },
        );

        let available = (r.right - suffix - r.left - 3.).max(0.);
        if let Some(e) = edit {
            self.edit_line(
                rect_f(r.left + 3., r.top, available, r.bottom - r.top),
                r.left,
                e.editor(),
                true,
                true,
            );
        } else {
            let width = measure_text(self.dw, text, 14., WEIGHT_NORMAL)
                .0
                .min(available);
            self.label(
                text,
                rect_f(
                    r.right - suffix - width,
                    r.top,
                    width + 1.,
                    r.bottom - r.top,
                ),
                14.,
                p.text_primary,
            );
        }
        self.label(
            unit,
            rect_f(
                r.right - suffix + 2.,
                r.top,
                (suffix - 4.).max(0.),
                r.bottom - r.top,
            ),
            13.,
            p.text_secondary,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn narrow_slider_and_editor_keep_disjoint_hit_areas() {
        let left = 192.;
        for width in [0., 32., 96., 228., 260., 280., 304., 464., 544.] {
            let (track, editor) = layout(left, left + width, 60.);
            assert!(editor.left >= left && editor.right <= left + width);
            if width >= 260. {
                assert!(track.right > track.left);
            }
            if track.right > track.left {
                assert!(track.left - SLIDER_THUMB_INSET >= left);
                assert_eq!(editor.left - track.right - SLIDER_THUMB_INSET, 8.);
            }
        }
    }
    #[test]
    fn slider_stops_at_the_gap_and_input_can_exceed_it() {
        let (track, editor) = layout(192., 736., 306.);
        assert_eq!(editor.left - track.right - SLIDER_THUMB_INSET, 8.);
        assert_eq!(editor.right - editor.left, 72.);
        let mut edit = NumberEdit::new(-9999);
        assert_eq!(fraction(edit.value().unwrap(), (-256, 256)), 0.);
        assert_eq!(
            edit.handle_key(40, false, 0, (-9999, 9999)),
            EditResult::Editing
        );
        assert_eq!(edit.value(), Some(-9999));
        assert_eq!(
            edit.handle_key(9, false, 0, (-9999, 9999)),
            EditResult::Next
        );
        assert_eq!(
            edit.handle_key(27, false, 0, (-9999, 9999)),
            EditResult::Cancel
        );
    }
}
