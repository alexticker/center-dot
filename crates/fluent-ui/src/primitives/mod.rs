//! Interaction and semantic state, independent of a drawing surface or theme.
//! A custom skin can reuse these primitives with its own visuals.
mod number;
pub(crate) mod search;
pub mod text;
pub use number::{EditResult, NumberEdit};
pub use search::SearchBox;
pub use text::{Composition, TextEdit};

/// Page Up/Down and the advertised UIA LargeChange must agree. Keep
/// arithmetic wide for ranges spanning the entire signed 32-bit domain.
pub(crate) fn range_step(lo: i32, hi: i32) -> i32 {
    ((i64::from(hi) - i64::from(lo)) / 10).max(1) as i32
}
