//! Window-local identity, frame dispatch, viewports and animation.
mod context;
pub(crate) mod diagnostics;
pub mod motion;
mod tree;
mod viewport;

pub use crate::input::WindowRuntime;
pub use context::{Surface, Ui as WidgetContext, rgb};
pub use diagnostics::FrameStats;
pub(crate) use tree::{Identity, InputRole};
pub use tree::{Key, NodeId, Tree};
pub use viewport::ScrollBar;
