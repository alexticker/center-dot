use super::Element;
use crate::{
    draw::{fill_rounded_rect, rect_f},
    motion::Track,
};

impl<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a> Element<'a, A, P> {
    /// Place a moving selection bar at the active navigation item's edge.
    /// Sample motion even if the new item's rectangle misses the paint tile.
    pub fn navigation_indicator() -> Self {
        Self::widget(|ui, r| {
            let width = r.right - r.left;
            let ink = if ui.pal.high_contrast {
                ui.pal.accent_text
            } else {
                ui.pal.accent
            };
            if ui.input.top_layer().is_none()
                && crate::draw::compose_accent(ui.rt, r, ink, ui.input.motion.enabled)
            {
                return;
            }
            let top = ui.input.motion.sample(Track::Top, r.top);
            let bottom = ui.input.motion.sample(Track::Bottom, r.bottom);
            fill_rounded_rect(
                ui.rt,
                rect_f(r.left, top, width, (bottom - top).max(width)),
                width / 2.,
                ink,
            );
        })
        .sized(3., 16.)
    }
}
