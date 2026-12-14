//! Fluent controls combine [crate::primitives] with [crate::Surface] painting.
//! Application commands and domain data belong to the host.
pub(crate) mod buttons;
pub mod collections;
pub mod color;
pub(crate) mod combo;
pub mod commands;
pub mod feedback;
pub(crate) mod menu;
pub mod navigation;
pub mod number;

pub mod search;
pub(crate) mod selection;
pub mod settings;
pub mod suggest;
pub mod teaching;
pub mod text;
pub(crate) mod toggle;

pub use buttons::{ButtonContent, ShortcutButtons};
pub use toggle::ToggleLabels;

pub(crate) fn flag(value: bool) -> f32 {
    if value { 1. } else { 0. }
}

#[cfg(test)]
pub(crate) mod tests;

pub(crate) mod extensions {
    pub(crate) use crate::controls::buttons::ButtonsControls;
    pub(crate) use crate::controls::collections::grid::GridControls;
    pub(crate) use crate::controls::collections::list::ListControls;
    pub(crate) use crate::controls::collections::thumbnail::ThumbnailControls;
    pub(crate) use crate::controls::color::ColorControls;
    pub(crate) use crate::controls::color::picker::ColorPickerControls;
    pub(crate) use crate::controls::color::picker::PickerControls;
    pub(crate) use crate::controls::combo::ComboControls;
    pub(crate) use crate::controls::combo::menu::ComboMenuControls;
    pub(crate) use crate::controls::commands::CommandsControls;
    pub(crate) use crate::controls::feedback::FeedbackControls;
    pub(crate) use crate::controls::feedback::progress::ProgressControls;
    pub(crate) use crate::controls::menu::MenuControls;
    pub(crate) use crate::controls::navigation::NavigationControls;
    pub(crate) use crate::controls::navigation::breadcrumb::BreadcrumbControls;
    pub(crate) use crate::controls::navigation::selector::SelectorControls;
    pub(crate) use crate::controls::navigation::tabs::TabsControls;
    pub(crate) use crate::controls::number::NumberControls;
    pub(crate) use crate::controls::search::SearchControls;
    pub(crate) use crate::controls::selection::SelectionControls;
    pub(crate) use crate::controls::settings::SettingsControls;
    pub(crate) use crate::controls::settings::rows::RowsControls;
    pub(crate) use crate::controls::settings::segments::SegmentsControls;
    pub(crate) use crate::controls::text::TextControls;
    pub(crate) use crate::controls::toggle::ToggleControls;
}
