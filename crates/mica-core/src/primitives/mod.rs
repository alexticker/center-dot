//! Interaction and semantic state, independent of a drawing surface or theme.
//! A custom skin can reuse these primitives with its own visuals.
mod number;
pub(crate) mod search;
pub mod text;
pub use number::{EditResult, NumberEdit};
pub use search::SearchBox;
pub use text::{Composition, TextEdit};

pub use crate::input::{ButtonState, SliderState, ToggleState};
