//! A single-line query with keyboard editing and UI Automation Value support.
use crate::controls::text::Field;
use crate::controls::text::TextControls;
use crate::{WidgetContext, draw::*, uia::Kind};
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F as Rect;

pub(crate) use mica_core::text::SearchBox;
pub(crate) trait SearchControls<A, P>: Sized {
    fn search_box(&mut self, area: Rect, id: A, clear: A, placeholder: &str, state: &SearchBox);
}
impl<A: Copy + PartialEq, P: Copy + PartialEq> SearchControls<A, P> for WidgetContext<'_, A, P> {
    /// The host applies edits, handles commit/cancel and owns the results list.
    fn search_box(&mut self, area: Rect, id: A, clear: A, placeholder: &str, state: &SearchBox) {
        let w = area.right - area.left;
        let h = area.bottom - area.top;
        if w <= 0. || h <= 0. {
            return;
        }
        // Reserve the trailing icon only when the remaining text area is
        // usable. A narrow field must never register a button over a sibling.
        let show_icon = w > 50. && h >= 16.;
        self.text_field(
            area,
            id,
            placeholder,
            state.editor(),
            Field::Search { show_icon },
        );
        if !show_icon {
            return;
        }
        let p = self.pal;
        let populated = !state.text().is_empty();
        let icon = rect_f(area.right - 31., area.top + 2., 29., h - 4.);
        if populated {
            let (over, down) = self
                .input
                .register(icon, clear, || ("Clear search".into(), Kind::Button));
            if over > 0. || down {
                fill_rounded_rect(self.rt, icon, 4., p.subtle_hover);
            }
        }
        draw_fluent_icon(
            self.rt,
            self.dw,
            if populated { "\u{E711}" } else { "\u{E721}" },
            icon,
            12.,
            p.text_secondary,
        );
    }
}
