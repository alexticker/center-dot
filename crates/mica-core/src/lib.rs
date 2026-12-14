//! Mica declarative runtime for Windows.
//!
//! Applications declare one [Element] tree. The [window] host and [testing]
//! host share layout, input, reactive updates, drawing and accessibility.
//! See [rendering::Retained] for independently updatable custom controls.

pub mod accessibility;
pub mod draw;
pub mod element;
pub mod input;
pub mod layers;
pub mod layout;
mod platform;
pub mod primitives;
pub mod reactive;
pub mod rendering;
pub mod runtime;
pub mod style;
pub mod testing;
pub mod text;

pub use builders::IntoElement;
pub use element::{Element, Frame, ItemsRepeater, ViewContext, builders};
pub use input::{Hit, Input, Pointer};
pub use platform::{color_dialog, dialog, ime, popup, uia, window};
pub use rendering::damage;
pub use runtime::{
    FrameStats, Key, NodeId, ScrollBar, Surface, WidgetContext, WindowRuntime, motion, rgb,
};
pub(crate) use runtime::{WidgetContext as Ui, diagnostics};
pub use style::theme;

/// Common imports for layout and reactive components.
pub mod prelude {
    pub use crate::{
        Element, Key, ViewContext,
        builders::*,
        layout::{Align, Justify, Track},
        reactive::{Runtime, Signal},
    };
}
