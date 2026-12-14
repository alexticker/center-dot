//! Measure overflow before placing the most specific ancestors.
use crate::controls::buttons::ButtonsControls;
use crate::{WidgetContext, draw::*, uia::Kind};
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F as Rect;
// Reserve room for the current location and a single overflow action.
fn breadcrumb_start(widths: &[f32], available: f32) -> usize {
    let mut used = 0.;
    for i in (0..widths.len()).rev() {
        used += widths[i] + if i + 1 == widths.len() { 0. } else { 16. };
        if used > available {
            let mut start = (i + 1).min(widths.len() - 1);
            used -= widths[i] + 16.;
            while used + 48. > available && start + 1 < widths.len() {
                used -= widths[start] + 16.;
                start += 1;
            }
            return start;
        }
    }
    0
}

pub(crate) trait BreadcrumbControls<A, P>: Sized {
    fn breadcrumb(&mut self, r: Rect, items: &[(&str, A)], overflow: (&str, A)) -> usize;
}
impl<A: Copy + PartialEq, P: Copy + PartialEq> BreadcrumbControls<A, P>
    for WidgetContext<'_, A, P>
{
    /// Last entry is the current location. Overflow activates the caller's
    /// menu or navigation command. The return value counts hidden ancestors.
    fn breadcrumb(&mut self, r: Rect, items: &[(&str, A)], overflow: (&str, A)) -> usize {
        if items.is_empty() {
            return 0;
        }
        let widths = items
            .iter()
            .map(|(name, _)| measure_text(self.dw, name, 14., WEIGHT_MEDIUM).0.ceil() + 16.)
            .collect::<Vec<_>>();
        let start = breadcrumb_start(&widths, r.right - r.left);
        let mut x = r.left;
        let h = r.bottom - r.top;
        if start > 0 && r.right - x > 64. {
            let hit = rect_f(x, r.top, 32., h);
            let (over, down) = self
                .input
                .register(hit, overflow.1, || (overflow.0.to_owned(), Kind::Button));
            if over > 0.5 || down {
                fill_rounded_rect(self.rt, hit, 4., self.pal.subtle_hover);
            }
            self.centered("…", hit, 14., self.pal.text_primary);
            x += 32.;
        }
        for (i, &(label, id)) in items.iter().enumerate().skip(start) {
            if x > r.left {
                draw_fluent_icon(
                    self.rt,
                    self.dw,
                    "\u{E76C}",
                    rect_f(x, r.top, 16., h),
                    10.,
                    self.pal.text_secondary,
                );
                x += 16.;
            }
            let width = widths[i].min((r.right - x).max(0.));
            let span = rect_f(x, r.top, width, h);
            if i + 1 == items.len() {
                self.input
                    .passive(span, id, || (label.to_owned(), Kind::Label));
                self.centered(label, span, 14., self.pal.text_primary);
            } else {
                self.hyperlink(span, label, id);
            }
            x += width;
        }
        start
    }
}
#[cfg(test)]
mod tests {
    use super::breadcrumb_start;
    #[test]
    fn breadcrumbs_reserve_the_most_specific_ancestor() {
        let w = [80., 70., 60., 72.];
        assert_eq!(breadcrumb_start(&w, 400.), 0);
        assert_eq!(breadcrumb_start(&w, 210.), 2);
        assert_eq!(breadcrumb_start(&w, 90.), 3);
        assert_eq!(breadcrumb_start(&[], 80.), 0);
    }
}
