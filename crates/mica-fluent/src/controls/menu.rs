//! Tray menu content. Native positioning and animation live in [mica_core::popup].
use crate::{WidgetContext, draw::*, popup::Popup, theme::rgba, uia::Kind};
pub struct MenuItem<'a, A> {
    pub glyph: &'a str,
    pub label: &'a str,
    pub accessible_name: Option<&'a str>,
    pub action: A,
    pub separator_before: bool,
}
pub(crate) trait MenuControls<A, P>: Sized {
    fn menu(&mut self, popup: Popup, items: &[MenuItem<'_, A>]);
}
impl<A: Copy + PartialEq, P: Copy + PartialEq> MenuControls<A, P> for WidgetContext<'_, A, P> {
    fn menu(&mut self, popup: Popup, items: &[MenuItem<'_, A>]) {
        let width = popup.width as f32;
        let tint = if self.pal.high_contrast {
            self.pal.window_bg
        } else if self.pal.is_dark {
            rgba(44, 44, 44, 0.44)
        } else {
            rgba(253, 253, 253, 0.62)
        };
        fill_rect(self.rt, rect_f(0., 0., width, popup.height as f32), tint);

        let mut y = 5.;
        for item in items {
            if item.separator_before {
                fill_rect(
                    self.rt,
                    rect_f(8., y, width - 16., 1.),
                    self.pal.control_border,
                );
                y += 3.;
            }
            let r = rect_f(5., y, width - 10., 37.);
            let (hover, down) = self.input.register(r, item.action, || {
                (
                    item.accessible_name.unwrap_or(item.label).to_owned(),
                    Kind::Menu,
                )
            });
            if hover > 0. || down {
                fill_rounded_rect(self.rt, r, 4., self.pal.subtle_hover);
            }
            draw_fluent_icon(
                self.rt,
                self.dw,
                item.glyph,
                rect_f(14., y, 24., 37.),
                15.,
                self.pal.text_primary,
            );
            self.label(
                item.label,
                rect_f(48., y, width - 61., 37.),
                14.,
                self.pal.text_primary,
            );
            y += 38.;
        }
    }
}
