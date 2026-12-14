//! Measured, equal-width segmented selectors.
use crate::{
    WidgetContext,
    draw::*,
    tokens::{BODY, CONTROL_RADIUS},
    uia::Kind,
};
use windows::Win32::Graphics::{
    Direct2D::Common::D2D_RECT_F, DirectWrite::DWRITE_TEXT_ALIGNMENT_CENTER,
};

pub(crate) trait SegmentsControls<A, P>: Sized {
    fn segmented(&mut self, y: f32, w: f32, items: &[(&str, A)], active: A);
    fn segments_width(&self, items: &[(&str, A)]) -> f32;
    fn segments(&mut self, area: D2D_RECT_F, items: &[(&str, A)], active: A);
}
impl<A: Copy + PartialEq, P: Copy + PartialEq> SegmentsControls<A, P> for WidgetContext<'_, A, P> {
    fn segmented(&mut self, y: f32, w: f32, items: &[(&str, A)], active: A) {
        if items.is_empty() {
            return;
        }
        let available = (self.content_width() - 136.).max(0.);
        let width = (w * items.len() as f32 + 6.)
            .max(self.segments_width(items))
            .min(available);
        let outer = rect_f(self.right() - 16. - width, y + 12., width, 32.);
        self.segments(outer, items, active);
    }
    /// Desired width of an equal-width selector, sized to its longest label.
    fn segments_width(&self, items: &[(&str, A)]) -> f32 {
        let widest = items
            .iter()
            .map(|(label, _)| measure_text(self.dw, label, BODY, WEIGHT_NORMAL).0)
            .fold(0., f32::max);
        (widest.ceil() + 24.) * items.len() as f32
    }

    /// Segmented selector. UIA and pointer input use the entire cell,
    /// including the margin around the visual highlight.
    fn segments(&mut self, area: D2D_RECT_F, items: &[(&str, A)], active: A) {
        if items.is_empty() || area.right <= area.left || area.bottom <= area.top {
            return;
        }
        self.input
            .begin_region("segments".into(), "", crate::uia::Container::Selection);
        let start = self.input.cursor();
        let cell = (area.right - area.left) / items.len() as f32;
        let height = area.bottom - area.top;
        let p = self.pal;
        fill_rounded_rect(self.rt, area, CONTROL_RADIUS, p.control_alt);
        stroke_rounded_rect(self.rt, area, CONTROL_RADIUS, 1., p.control_border);
        for (i, &(label, action)) in items.iter().enumerate() {
            let selected = action == active;
            let r = rect_f(area.left + i as f32 * cell, area.top, cell, height);
            let state = self.input.toggle_base(r, action, selected, || {
                (label.to_owned(), Kind::Choice(selected))
            });
            let (over, press, progress) = (state.button.hover, state.press, state.position);
            let mut fg = lerp_color(p.text_primary, p.text_secondary, press);
            if selected {
                let fill = if p.high_contrast {
                    fg = p.accent_text;
                    p.accent
                } else {
                    p.control_fill
                };
                fill_rounded_rect(self.rt, r, CONTROL_RADIUS, fill);
                stroke_rounded_rect(self.rt, r, CONTROL_RADIUS, 1., p.control_border);
                if !p.high_contrast {
                    let line = (progress * (16. - 8. * press)).min(cell);
                    let accent = lerp_color(
                        lerp_color(p.accent, p.accent_hover, over),
                        p.accent_pressed,
                        press,
                    );
                    fill_rounded_rect(
                        self.rt,
                        rect_f(r.left + (cell - line) / 2., r.bottom - 3., line, 3.),
                        1.5,
                        accent,
                    );
                }
            } else if over > 0. || press > 0. {
                let mut fill = p.subtle_hover;
                fill.a *= over.max(press);
                let left = if i == 0 { 3. } else { 1. };
                let right = if i + 1 == items.len() { 3. } else { 1. };
                let dx = 0.02 * cell * press;
                let dy = 0.02 * height * press;
                let background = rect_f(
                    r.left + left + dx,
                    r.top + 3. + dy,
                    (cell - left - right - 2. * dx).max(0.),
                    (height - 6. - 2. * dy).max(0.),
                );
                fill_rounded_rect(self.rt, background, CONTROL_RADIUS, fill);
            }
            draw_text(
                self.rt,
                self.dw,
                label,
                r,
                BODY,
                WEIGHT_NORMAL,
                fg,
                DWRITE_TEXT_ALIGNMENT_CENTER,
            );
        }
        self.input.finish_group(start, false);
        self.input.end_region();
    }
}
