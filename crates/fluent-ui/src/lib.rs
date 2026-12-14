//! Windows controls with a retained tree, reactive bindings and Direct2D painting.
//!
//! Keep one [WindowRuntime] per window. Call [WindowRuntime::begin_frame],
//! project existing controls or [Ui::mount] a [rendering::View], then call
//! [Ui::finish] before [WindowRuntime::publish]. Use [Key] for stable siblings
//! and [NodeId] for focus. Application actions can be shared across controls.
//! [primitives] handle input and semantics. [Surface] provides Fluent visuals.
//! [testing::TestApp] drives a scene with the same input path without a window.
//!
//! ```
//! use fluent_ui::{SettingsCard, ToggleLabels, Ui};
//!
//! #[derive(Clone, Copy, PartialEq)]
//! enum Command { Notifications }
//!
//! fn paint(ui: &mut Ui<'_, Command, u8>, enabled: bool) {
//!     let row = SettingsCard::new("\u{EA8F}", "Notifications")
//!         .toggle(Command::Notifications, enabled);
//!     ui.toggle_row(12., row, ToggleLabels { on: "On", off: "Off" });
//! }
//! ```
//!
//! Modules expose controls by purpose. [window] is optional. For a custom
//! message loop, integrate [Input], [draw] and [uia] directly.
pub mod accessibility;
mod controls;
pub mod core;
mod damage;
pub mod element;
pub use element::{Element, ViewContext};
pub mod draw;
pub mod fluent;
mod foundation;
pub mod input;
pub mod layers;
mod platform;
pub mod primitives;
pub mod reactive;
pub mod rendering;
pub mod testing;
mod ui;

pub use core::{Key, NodeId};
pub use element::Frame;
pub use foundation::{layout, motion, theme, tokens};
pub use input::{Hit, Input, Pointer, WindowRuntime};
pub use platform::{dialog, ime, popup, uia, window};
pub use ui::{Surface, Ui, rgb};

pub use controls::collections::ListItem;
pub use controls::color::picker;
pub use controls::commands::CommandItem;
pub use controls::feedback::tooltip;
pub use controls::navigation::{Icon, NavItem, PageLayout, ScrollBar};
pub use controls::settings::{DETAIL, ROW, SettingsCard, SettingsGroup, ToggleCard};
pub use controls::{ButtonContent, ShortcutButtons, ToggleLabels};
pub use controls::{
    collections, color, commands, feedback, navigation, number, search, settings, text,
};

// Keep existing clients building while new code imports by component family.
#[doc(hidden)]
pub mod extras {
    pub use crate::collections::{GridViewport, ListViewport, TreeItem};
    pub use crate::feedback::{Badge, InfoBar, Progress, Severity};
    pub use crate::navigation::Tab;
}
