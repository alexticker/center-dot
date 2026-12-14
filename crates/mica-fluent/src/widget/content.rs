//! Text and descriptions with consistent wrapping and typography.
use crate::{
    Element, IntoElement,
    draw::{WEIGHT_NORMAL, draw_wrapped_text, text_size},
    layout::Size,
    tokens::BODY,
};
use crate::{
    Key, Surface,
    element::Rect,
    layout::Constraints,
    rendering::{Interaction, Retained},
    uia::Kind,
};
use std::borrow::Cow;
use std::rc::Rc;
use windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F as Color;
type Label<'a> = Cow<'a, str>;
pub fn label<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    text: impl Into<Label<'a>>,
    size: f32,
    color: Color,
) -> Element<'a, A, P> {
    crate::builders::text(text)
        .size(size)
        .color(color)
        .into_element()
}
pub fn caption<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    text: impl Into<Label<'a>>,
    size: f32,
    color: Color,
) -> Element<'a, A, P> {
    crate::builders::text(text)
        .size(size)
        .color(color)
        .single_line()
        .into_element()
}
pub fn centered<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    text: impl Into<Label<'a>>,
    size: f32,
    color: Color,
) -> Element<'a, A, P> {
    crate::builders::text(text)
        .size(size)
        .color(color)
        .centered()
        .into_element()
}

#[derive(Clone, PartialEq)]
struct Paragraph(Rc<str>);
impl Retained for Paragraph {
    type Visual = ();
    fn measure(&self, limits: Constraints) -> Size {
        text_size(&self.0, BODY, limits.max_size().width)
    }
    fn describe(&self) -> (String, Kind) {
        (self.0.to_string(), Kind::Label)
    }
    fn project(&self, _: &mut dyn Interaction) {}
    fn paint(&self, _: &(), surface: Surface<'_>, area: Rect) {
        draw_wrapped_text(
            surface.rt,
            surface.dw,
            &self.0,
            area,
            BODY,
            WEIGHT_NORMAL,
            surface.pal.text_primary,
        );
    }
}

/// Intrinsically measured text with an accessibility action.
pub fn text_value<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    key: impl Into<Key>,
    action: A,
    mut read: impl FnMut() -> String + 'static,
) -> Element<'a, A, P> {
    Element::bound(key, action, move || Paragraph(read().into()))
}
