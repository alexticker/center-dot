//! List item with a thumbnail slot and optional secondary commands.
use crate::controls::buttons::ButtonsControls;
use crate::{WidgetContext, draw::*, rgb, uia::Kind};
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
pub struct ListItem<'a, A> {
    pub name: &'a str,
    pub actions: Option<[(A, &'a str); 2]>,
    pub select: (A, &'a str),
    pub selected_label: &'a str,
    pub selected: bool,
}
pub(crate) fn slot(card: D2D_RECT_F) -> D2D_RECT_F {
    rect_f(card.left + 12., card.top + 8., 56., 48.)
}
pub(crate) trait ThumbnailControls<A, P>: Sized {
    fn list_item(&mut self, y: f32, item: ListItem<'_, A>) -> D2D_RECT_F;
}
impl<A: Copy + PartialEq, P: Copy + PartialEq> ThumbnailControls<A, P> for WidgetContext<'_, A, P> {
    /// Draw a list row and return its thumbnail slot for the host to populate.
    fn list_item(&mut self, y: f32, item: ListItem<'_, A>) -> D2D_RECT_F {
        let right = self.right();
        let custom = item.actions.is_some();
        let card = rect_f(self.left, y, self.content_width(), 64.);
        draw_fluent_card(self.rt, card, 0., false, self.pal);
        let tile = slot(card);
        fill_rounded_rect(self.rt, tile, 5., rgb(0x202733));
        let available = if custom { right - 270. } else { right - 110. };
        let name_width = available - self.left - 82.;
        draw_ellipsized_text(
            self.rt,
            self.dw,
            item.name,
            rect_f(self.left + 82., y, name_width, 64.),
            crate::tokens::BODY,
            WEIGHT_NORMAL,
            self.pal.text_primary,
        );

        if let Some([first, second]) = item.actions {
            for ((action, label), offset, width) in [(first, 258., 82.), (second, 168., 68.)] {
                self.named_button(
                    rect_f(right - offset, y + 16., width, 32.),
                    label,
                    action,
                    false,
                    || (format!("{} {}", label, item.name), Kind::Button),
                );
            }
        }
        let (action, label) = item.select;
        self.named_button(
            rect_f(right - 92., y + 16., 76., 32.),
            if item.selected {
                item.selected_label
            } else {
                label
            },
            action,
            item.selected,
            || {
                (
                    format!("{} {}", label, item.name),
                    Kind::Choice(item.selected),
                )
            },
        );
        tile
    }
}
