//! Control metrics that react to system and subtree text scaling.
pub(crate) use mica_core::style::*;
pub fn control_height() -> f32 {
    32. + (text_size(20.) - 20.).max(0.).ceil()
}
pub(crate) fn toggle_label_width() -> f32 {
    text_size(30.).max(30.).ceil()
}
pub(crate) fn toggle_width() -> f32 {
    crate::tokens::TOGGLE_WIDTH + crate::tokens::TOGGLE_LABEL_GAP + toggle_label_width()
}
