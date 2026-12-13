//! Fluent controls combine [crate::primitives] with [crate::Surface] painting.
//! Application commands and domain data belong to the host.
mod buttons;
pub mod collections;
pub(crate) mod combo;
pub mod navigation;

pub use buttons::{ButtonContent, ShortcutButtons};

pub(crate) fn flag(value: bool) -> f32 {
    if value { 1. } else { 0. }
}
