//! Device-independent drawing primitives and canvas-local DirectWrite resources.
mod cache;
mod canvas;
mod composition;
mod layers;
mod presenter;
mod primitives;
mod widgets;

pub use crate::damage::DamageSet;
pub use crate::platform::backdrop::{apply_win11_backdrop, monitor_dpi};
pub(crate) use cache::{brush, edit_layout, multiline_layout, text_revision};
pub use cache::{
    draw_ellipsized_text, draw_wrapped_text, label_width, measure_text, measure_wrapped_text,
    text_size,
};
pub use canvas::{D2dCanvas, RenderBackend};
pub(crate) use layers::compose_accent;
pub use layers::{LayerStats, cached_layer};
pub use presenter::{FrameReport, PresentMode, Presentation, WindowTarget};
pub use primitives::*;
pub use widgets::*;

impl DamageSet {
    // Conservative culling for glyph baselines and antialiased image
    // edges. Coordinates must include the scratch DC's tile translation.
    fn tiles(
        &self,
        size: (i32, i32),
        origin: (i32, i32),
        scale: f32,
    ) -> impl Iterator<Item = windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F> + '_ {
        let full = self.rects().len() == 1
            && self.bounds()
                == windows::Win32::Foundation::RECT {
                    right: size.0,
                    bottom: size.1,
                    ..Default::default()
                };
        self.rects().iter().filter(move |_| !full).map(move |r| {
            rect_f(
                ((r.left - origin.0) as f32 - 2.) / scale,
                ((r.top - origin.1) as f32 - 2.) / scale,
                ((r.right - r.left) as f32 + 4.) / scale,
                ((r.bottom - r.top) as f32 + 4.) / scale,
            )
        })
    }
}
