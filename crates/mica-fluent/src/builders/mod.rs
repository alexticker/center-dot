//! Fluent builders. Terminal methods attach the app's typed action and return
//! the same [Element](crate::Element) used by layout, accessibility and retained painting.
//!
//! ```
//! use mica_fluent::prelude::*;
//!
//! #[derive(Clone, Copy, PartialEq)]
//! enum Action { Save, Opacity }
//!
//! fn appearance(opacity: i32) -> impl IntoElement<'static, Action> {
//!     settings_group("Appearance")
//!         .child(settings_card("Opacity").icon("\u{E706}").content(
//!             slider().name("Opacity").range(0, 100).value(opacity).on_change(Action::Opacity)
//!         ))
//!         .child(button("Save").accent().on_click(Action::Save))
//! }
//! ```

mod actions;
mod content;
mod selection;
mod settings;

pub use actions::*;
pub use content::*;
pub use selection::*;
pub use settings::*;

use crate::Key;

/// A keyed read passed to a reactive property. The callback stays unboxed
/// until the receiving control subscribes to it.
pub struct Binding<F> {
    key: Key,
    read: F,
}

/// Read signals in the callback so the control can track its dependencies.
/// Keys only need to be unique among siblings.
pub fn bind<T, F: FnMut() -> T + 'static>(key: impl Into<Key>, read: F) -> Binding<F> {
    Binding {
        key: key.into(),
        read,
    }
}
