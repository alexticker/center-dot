//! Two single-select navigation patterns with left and right arrow navigation.
use crate::{
    WidgetContext,
    draw::*,
    uia::{Container, Kind},
};
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F as Rect;

const GAP: f32 = 20.;

fn selector_width(title: &str) -> f32 {
    label_width(title, 16., WEIGHT_SEMIBOLD).ceil() + 2.
}
pub(crate) fn desired_width<A>(items: &[(&str, A)]) -> f32 {
    items
        .iter()
        .map(|(title, _)| selector_width(title))
        .sum::<f32>()
        + GAP * items.len().saturating_sub(1) as f32
}
fn item_widths(available: f32, labels: &[f32]) -> (f32, f32) {
    let gaps = labels.len().saturating_sub(1) as f32;
    let gap = GAP.min(available * 0.2 / gaps.max(1.));
    let span = labels.iter().sum::<f32>().max(1.);
    (gap, ((available - gap * gaps) / span).clamp(0., 1.))
}

pub(crate) trait SelectorControls<A, P>: Sized {
    fn selector_bar(&mut self, r: Rect, name: &str, items: &[(&str, A)], active: A);
    fn icon_selector(&mut self, area: Rect, name: &str, items: &[(&str, &str, A)], active: A);
}
impl<A: Copy + PartialEq, P: Copy + PartialEq> SelectorControls<A, P> for WidgetContext<'_, A, P> {
    /// A left-aligned SelectorBar with a measured label and underline per item.
    /// Supply a unique action per item. Arrow keys switch the active tab.
    fn selector_bar(&mut self, r: Rect, name: &str, items: &[(&str, A)], active: A) {
        if items.is_empty() || r.left >= r.right || r.top >= r.bottom {
            return;
        }
        let labels: Vec<_> = items
            .iter()
            .map(|(title, _)| selector_width(title))
            .collect();
        let (gap, ratio) = item_widths(r.right - r.left, &labels);
        let height = r.bottom - r.top;
        self.input
            .begin_region("selector-bar".into(), name, Container::Tab);
        let start = self.input.cursor();
        let mut x = r.left;
        let p = self.pal;
        for (&(label, id), width) in items.iter().zip(labels) {
            let width = width * ratio;
            let slot = rect_f(x, r.top, width, height);
            let selected = id == active;
            let (over, pressed) = self
                .input
                .register(slot, id, || (label.to_owned(), Kind::TabItem(selected)));
            if self.input.needs_paint(slot) {
                let ink = if pressed {
                    p.text_secondary
                } else if selected {
                    p.text_primary
                } else {
                    lerp_color(p.text_secondary, p.text_primary, over)
                };
                draw_ellipsized_text(
                    self.rt,
                    self.dw,
                    label,
                    rect_f(x, r.top, width, (height - 3.).max(0.)),
                    16.,
                    WEIGHT_SEMIBOLD,
                    ink,
                );
                if selected {
                    let w = 24_f32.min(width);
                    fill_rounded_rect(
                        self.rt,
                        rect_f(x + (width - w) * 0.5, r.bottom - 3., w, 3.),
                        1.5,
                        if p.high_contrast {
                            p.text_primary
                        } else {
                            p.accent
                        },
                    );
                }
            }
            x += width + gap;
        }
        self.input.finish_group(start, false);
        self.input.end_region();
    }

    /// A compact, mutually exclusive icon strip. Each glyph has a separate
    /// accessible name. Good for switching views of the same content.
    fn icon_selector(&mut self, area: Rect, name: &str, items: &[(&str, &str, A)], active: A) {
        if items.is_empty() || area.left >= area.right || area.top >= area.bottom {
            return;
        }
        self.input
            .begin_region("icon-selector".into(), name, Container::Selection);
        let start = self.input.cursor();
        let cell = (area.right - area.left) / items.len() as f32;
        let p = self.pal;
        for (i, &(label, icon, id)) in items.iter().enumerate() {
            let r = rect_f(
                area.left + cell * i as f32,
                area.top,
                cell,
                area.bottom - area.top,
            );
            let selected = id == active;
            let (over, down) = self
                .input
                .register(r, id, || (label.to_owned(), Kind::Choice(selected)));
            if !self.input.needs_paint(r) {
                continue;
            }
            let hot = selected && p.high_contrast;
            let fill = if hot {
                p.accent
            } else if down {
                p.control_pressed
            } else if selected {
                p.selected_bg
            } else {
                let mut ink = p.subtle_hover;
                ink.a *= over;
                ink
            };
            if fill.a > 0. {
                fill_rounded_rect(self.rt, r, 4., fill);
            }
            let ink = if hot {
                p.accent_text
            } else if selected {
                p.accent
            } else {
                p.text_secondary
            };
            draw_fluent_icon(self.rt, self.dw, icon, r, 16_f32.min(cell), ink);
        }
        self.input.finish_group(start, false);
        self.input.end_region();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn selector_labels_leave_room_for_gaps_even_when_constrained() {
        let labels = [70., 130., 80.];
        for width in [4., 90., 246., 380.] {
            let (gap, ratio) = item_widths(width, &labels);
            assert!(2. * gap + ratio * labels.iter().sum::<f32>() <= width + 0.001);
            assert!(ratio > 0. && ratio <= 1.);
        }
    }
}
