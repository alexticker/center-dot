//! Device-independent drawing primitives and canvas-local DirectWrite resources.
mod cache;
mod canvas;
mod primitives;
mod widgets;

pub use crate::platform::backdrop::{apply_win11_backdrop, monitor_dpi};
pub(crate) use cache::{brush, edit_layout};
pub use cache::{draw_ellipsized_text, measure_text};
pub use canvas::{D2dCanvas, RenderBackend};
pub use primitives::*;
pub use widgets::*;
