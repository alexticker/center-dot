//! Mica declarative runtime for Windows.
//!
//! Applications declare one [Element] tree. The [window] host and [testing]
//! host share layout, input, reactive updates, drawing and accessibility.
//! See [rendering::Retained] for independently updatable custom controls.

pub mod accessibility;
pub mod animation;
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
pub use element::{Context, Element, ItemsRepeater, Slot, Slots, Template, builders};
pub use input::{Hit, Pointer};
pub use platform::{color_dialog, dialog, ime, popup, uia, window};
pub use rendering::damage;
pub(crate) use runtime::diagnostics;
pub use runtime::{
    Frame, FramePath, FrameStats, Key, NodeId, RebuildReason, ScrollBar, Surface, ViewContext,
    WidgetContext, WindowRuntime, motion, rgb,
};
pub use style::theme;

/// Common imports for layout and reactive components.
pub mod prelude {
    pub use crate::{
        Context, Element, Key, Slot, Slots, Template, ViewContext,
        animation::{Direction, Easing, Keyframes, Spring, Transition},
        builders::*,
        input::{
            EventResponse, Modifiers, PointerDevice, PointerEvent, PointerKind, RoutedEvent,
            Shortcut,
        },
        layout::{Align, Justify, Track, taffy},
        reactive::{
            Cancellation, IntoProp, Prop, Resource, ResourceState, Runtime, Signal, Task, bind,
        },
    };
}
