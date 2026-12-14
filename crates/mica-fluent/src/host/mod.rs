//! Fluent defaults for native windows, popups and offscreen tests.
pub mod testing;
pub mod window;

pub mod popup {
    pub use crate::controls::menu::MenuItem;
    pub use mica_core::popup::*;
}
