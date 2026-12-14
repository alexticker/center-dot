//! Widget presentation combines the engine input runtime with Fluent visuals.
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
