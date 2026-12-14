//! Fluent Design controls for Mica. Import [prelude] for the declarative API.

pub mod builders;
mod controls;
pub mod paint;
pub mod theme;
pub mod widget;

#[cfg(test)]
mod tests;

use mica_core::{
    Element, IntoElement, Key, NodeId, Surface, ViewContext, WidgetContext, WindowRuntime,
    accessibility, element, input, layers, layout, motion, reactive, rgb, uia,
};
#[cfg(test)]
use mica_core::{Frame, FrameStats, Hit, ItemsRepeater, Pointer, ScrollBar, damage};

pub use controls::collections::ListItem;
pub use controls::color::picker;
pub use controls::commands::CommandItem;
pub use controls::feedback::tooltip;
pub use controls::navigation::{Icon, NavItem, PageLayout};

pub use controls::settings::{DETAIL, ROW, SettingsCard, SettingsGroup, ToggleCard};
pub use controls::suggest::{AutoSuggestBox, SuggestionKey, SuggestionStatus};
pub use controls::teaching::TeachingTip;
pub use controls::{ButtonContent, ShortcutButtons, ToggleLabels};
pub use controls::{collections, commands, feedback, navigation, number, settings};
use controls::{search, text};

pub use controls::menu::MenuItem;
use mica_core::{popup, window};
#[cfg(test)]
mod testing {
    pub type TestApp<A, M = (), P = ()> = mica_core::testing::TestHost<A, M, P, super::Fluent>;
}

/// Fluent resources for the host owned by mica-core.
pub struct Fluent;

impl Fluent {
    pub fn appearance() -> mica_core::window::Appearance {
        mica_core::window::Appearance {
            palette: theme::current_palette,
            hint: Some(tooltip::painter),
        }
    }
}
impl mica_core::testing::TestTheme for Fluent {
    fn palette() -> theme::ThemePalette {
        theme::standard(false, mica_core::rgb(0x005fb8))
    }
}
pub use paint::draw;
pub use theme::{style, tokens};
pub use widget::PageExt;

pub mod prelude {
    pub use crate::{PageExt, builders::*, widget};
}
