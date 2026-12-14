//! Fluent Design controls for Mica. Import [prelude] for the declarative API.
pub use mica_core::{
    Element, Frame, FrameStats, Hit, Input, IntoElement, ItemsRepeater, Key, NodeId, Pointer,
    ScrollBar, Surface, ViewContext, WidgetContext, WindowRuntime, accessibility, damage, dialog,
    element, ime, input, layers, layout, motion, primitives, reactive, rendering, rgb, runtime,
    uia,
};
use mica_core::{WidgetContext as Ui, color_dialog};
pub mod bindings;
pub mod builders;
mod controls;
pub mod fluent;
pub mod tokens;
mod widgets;
pub mod draw {
    pub use crate::widgets::*;
    pub use mica_core::draw::*;
}
pub mod style {
    pub use mica_core::style::*;
    pub fn control_height() -> f32 {
        32. + (text_size(20.) - 20.).max(0.).ceil()
    }
    pub(crate) fn toggle_label_width() -> f32 {
        text_size(30.).max(30.).ceil()
    }
    pub(crate) fn toggle_width() -> f32 {
        crate::tokens::TOGGLE_WIDTH + crate::tokens::TOGGLE_LABEL_GAP + toggle_label_width()
    }
}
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

/// Stateless Fluent painting for custom controls.
pub mod paint {
    pub use crate::controls::buttons::ButtonsPaint;
    pub use crate::controls::feedback::progress::ProgressPaint;
    pub use crate::controls::selection::SelectionPaint;
    pub use crate::controls::toggle::TogglePaint;
    pub use crate::fluent::FluentPaint;
}

pub mod theme;
pub mod window {
    pub use mica_core::window::{Application, Context, Event, HintPainter, ToolTip};
    pub fn run<T: Application>(app: T) -> windows_core::Result<()> {
        run_many([app])
    }
    pub fn run_many<T: Application>(apps: impl IntoIterator<Item = T>) -> windows_core::Result<()> {
        mica_core::window::run_with(
            apps,
            mica_core::window::Appearance {
                palette: crate::theme::current_palette,
                hint: Some(crate::tooltip::painter),
            },
        )
    }
}

/// Headless applications use the same Fluent resources as the native host.
pub mod testing {
    pub use mica_core::testing::{SemanticChanges, Snapshot};
    pub struct Fluent;
    impl mica_core::testing::TestTheme for Fluent {
        fn palette() -> crate::theme::ThemePalette {
            crate::theme::standard(false, crate::rgb(0x005fb8))
        }
    }
    pub type TestApp<A, M = (), P = ()> = mica_core::testing::TestHost<A, M, P, Fluent>;
}
