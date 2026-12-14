//! Fluent Design controls for Mica. Import [prelude] for the declarative API.
pub use mica_core::{
    Element, Frame, FrameStats, Hit, Input, IntoElement, ItemsRepeater, Key, NodeId, Pointer,
    ScrollBar, Surface, ViewContext, WidgetContext, WindowRuntime, accessibility, damage, dialog,
    element, ime, input, layers, layout, motion, primitives, reactive, rendering, rgb, runtime,
    uia,
};
use mica_core::{WidgetContext as Ui, color_dialog};
mod controls;
mod host;
pub mod paint;
pub mod theme;
pub use host::{testing, window};
pub use paint::draw;
pub use theme::{style, tokens};
pub use widget::{bindings, builders};
pub mod popup {
    pub use crate::controls::menu::MenuItem;
    pub use mica_core::popup::*;
}
pub mod widget;
pub use widget::PageExt;
pub mod prelude {
    pub use crate::{PageExt, builders::*, widget};
    pub use mica_core::prelude::*;
}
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

#[cfg(test)]
mod tests;
