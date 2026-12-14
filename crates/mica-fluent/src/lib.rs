//! Fluent Design controls for Mica. Import [prelude] for the declarative API.

pub mod builders;
mod controls;
mod host;
pub mod paint;
pub mod theme;
pub mod widget;

#[cfg(test)]
mod tests;

use mica_core::color_dialog;
pub use mica_core::{
    Element, Frame, FramePath, FrameStats, Hit, IntoElement, ItemsRepeater, Key, NodeId, Pointer,
    RebuildReason, ScrollBar, Surface, ViewContext, WidgetContext, WindowRuntime, accessibility,
    damage, dialog, element, ime, input, layers, layout, motion, reactive, rendering, rgb, runtime,
    uia,
};

pub use controls::collections::ListItem;
pub use controls::color::picker;
pub use controls::commands::CommandItem;
pub use controls::feedback::tooltip;
pub use controls::navigation::{Icon, NavItem, PageLayout};

pub use controls::settings::{DETAIL, ROW, SettingsCard, SettingsGroup, ToggleCard};
pub use controls::suggest::{AutoSuggestBox, SuggestionKey, SuggestionStatus};
pub use controls::teaching::TeachingTip;
pub use controls::{ButtonContent, ShortcutButtons, ToggleLabels};
pub use controls::{
    collections, color, commands, feedback, navigation, number, search, settings, text,
};

pub use host::{popup, testing, window};
pub use paint::draw;
pub use theme::{style, tokens};
pub use widget::PageExt;

pub mod prelude {
    pub use crate::{PageExt, builders::*, widget};
    pub use mica_core::prelude::*;
}
