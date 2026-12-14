//! Window-local identity, frame dispatch, viewports and animation.
mod context;
pub(crate) mod diagnostics;
mod frame;
pub(crate) use frame::FrameState;
pub use frame::{Frame, ViewContext};
pub mod motion;
mod tree;
mod viewport;

pub use crate::input::WindowRuntime;
pub use context::{Surface, WidgetContext, rgb};
pub use diagnostics::{FramePath, FrameStats, RebuildReason};
pub(crate) use tree::{Identity, InputRole};
pub use tree::{Key, NodeId, Tree};
pub use viewport::ScrollBar;
