//! Device-independent drawing primitives and canvas-local DirectWrite resources.
mod cache;
mod canvas;
mod primitives;
mod widgets;

pub use crate::platform::backdrop::{apply_win11_backdrop, monitor_dpi};
pub(crate) use cache::{brush, edit_layout, text_revision};
pub use cache::{
    draw_ellipsized_text, draw_wrapped_text, label_width, measure_text, measure_wrapped_text,
    text_size,
};
pub use canvas::{D2dCanvas, RenderBackend};
pub use primitives::*;
pub use widgets::*;
