//! Text editing models and the DirectWrite geometry used by input and UIA.
pub mod edit;
mod geometry;
mod number;
pub(crate) mod search;

pub use edit::{Composition, TextEdit, TextInputClient};
pub use geometry::{Editor, Geometry, caret, runs};
pub use number::{EditResult, NumberEdit};
pub use search::SearchBox;
