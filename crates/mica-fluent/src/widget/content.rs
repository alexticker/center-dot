//! Text and descriptions with consistent wrapping and typography.
use crate::{Element, IntoElement, Key};
use mica_core::reactive::{IntoProp, bind};
use std::rc::Rc;
use windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F as Color;

pub fn label<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    text: impl IntoProp<Rc<str>>,
    size: impl IntoProp<f32>,
    color: impl IntoProp<Color>,
) -> Element<'a, A, P> {
    crate::builders::text(text)
        .size(size)
        .color(color)
        .into_element()
}
pub fn caption<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    text: impl IntoProp<Rc<str>>,
    size: impl IntoProp<f32>,
    color: impl IntoProp<Color>,
) -> Element<'a, A, P> {
    crate::builders::text(text)
        .size(size)
        .color(color)
        .single_line()
        .into_element()
}
pub fn centered<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    text: impl IntoProp<Rc<str>>,
    size: impl IntoProp<f32>,
    color: impl IntoProp<Color>,
) -> Element<'a, A, P> {
    crate::builders::text(text)
        .size(size)
        .color(color)
        .centered()
        .into_element()
}

/// Intrinsically measured text with an accessibility action.
pub fn text_value<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    key: impl Into<Key>,
    action: A,
    read: impl FnMut() -> String + 'static,
) -> Element<'a, A, P> {
    crate::builders::text(bind(key, read)).on_read(action)
}
