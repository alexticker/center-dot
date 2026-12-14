//! Mica declarative runtime for Windows.
//!
//! Applications declare one [Element] tree. The [window] host and [testing]
//! host share layout, input, reactive updates, drawing and accessibility.
//! See [rendering::Retained] for independently updatable custom controls.

pub mod accessibility;
pub mod builders;
pub mod core;
pub mod damage;
mod diagnostics;
pub mod draw;
pub mod element;
mod foundation;
pub mod input;
pub mod layers;
mod platform;
pub mod primitives;
pub mod reactive;
pub mod rendering;
mod repeater;
pub mod style;
pub mod testing;
pub mod text;
mod ui;
mod viewport;

pub use builders::IntoElement;
pub use core::{Key, NodeId};
pub use diagnostics::FrameStats;
pub use element::{Element, Frame, ViewContext};
pub use foundation::{layout, motion, theme};
pub use input::{Hit, Input, Pointer, WindowRuntime};
pub use platform::{color_dialog, dialog, ime, popup, uia, window};
pub use repeater::ItemsRepeater;
pub(crate) use ui::Ui;
pub use ui::{Surface, Ui as WidgetContext, rgb};
pub use viewport::ScrollBar;

/// Common imports for layout and reactive components.
pub mod prelude {
    pub use crate::{
        Element, Key, ViewContext,
        builders::*,
        layout::Track,
        reactive::{Runtime, Signal},
    };
}
