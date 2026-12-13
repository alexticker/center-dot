//! Windows controls with a retained tree, reactive bindings and Direct2D painting.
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
pub mod draw;
pub mod fluent;
mod foundation;
pub mod input;
pub mod layers;
mod platform;
pub mod primitives;
pub mod reactive;
mod ui;

pub use core::{Key, NodeId};
pub use foundation::{layout, motion, theme, tokens};
pub use input::{Hit, Input, Pointer, WindowRuntime};
pub use platform::{dialog, ime, popup, uia};
pub use ui::{Surface, Ui, rgb};

pub use controls::collections::ListItem;
pub use controls::navigation::{Icon, NavItem, PageLayout, ScrollBar};
pub use controls::settings::{DETAIL, ROW, SettingsCard, SettingsGroup, ToggleCard};
pub use controls::{ButtonContent, ShortcutButtons, ToggleLabels};
pub use controls::{collections, navigation, settings, text};
