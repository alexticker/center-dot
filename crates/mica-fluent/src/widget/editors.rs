//! Editors retain their draft and IME state in the host.
use crate::{
    Element,
    controls::{
        combo::ComboControls, number::NumberControls, search::SearchControls, text::TextControls,
    },
    draw::{WEIGHT_NORMAL, label_width},
    layout::Size,
    number::NumberBox,
    search::SearchBox,
    style::control_height,
    text::TextEdit,
    tokens::BODY,
};
use crate::{Key, Surface, element::Rect, layout::Constraints};
use crate::{input::SliderState, paint::FluentPaint};
use mica_core::{
    primitives::{Control, Skin, Slider, Styled},
    reactive::{IntoProp, Prop, bind},
};
use std::rc::Rc;

pub fn number_box<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    field: NumberBox<'a, A>,
) -> Element<'a, A, P> {
    Element::control(
        field,
        |field, _| field.desired_size(),
        |field, ui, r| ui.number_box(r, field),
    )
}
pub fn text_box<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    id: A,
    placeholder: &'a str,
    state: &'a TextEdit,
) -> Element<'a, A, P> {
    Element::control(
        state,
        |state, _| {
            let lines = if state.is_multiline() { 5. } else { 1. };
            Size::new(160., 12. + (control_height() - 12.) * lines)
        },
        move |state, ui, r| ui.text_box(r, id, placeholder, state),
    )
}
pub fn search_box<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    id: A,
    clear: A,
    hint: &'a str,
    state: &'a SearchBox,
) -> Element<'a, A, P> {
    Element::control(
        state,
        |_, _| Size::new(200., control_height()),
        move |state, ui, r| ui.search_box(r, id, clear, hint, state),
    )
}
pub fn combo_box<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    label: &'a str,
    id: A,
    items: impl AsRef<[(&'a str, A)]> + 'a,
    selected: A,
) -> Element<'a, A, P> {
    Element::control(
        items,
        |items, limits| {
            let width = if limits.min_size().width == limits.max_size().width {
                limits.min_size().width
            } else {
                items
                    .as_ref()
                    .iter()
                    .map(|(label, _)| label_width(label, BODY, WEIGHT_NORMAL).ceil() + 44.)
                    .fold(120., f32::max)
            };
            Size::new(width, control_height())
        },
        move |items, ui, r| ui.combo_box(r, label, id, items.as_ref(), selected),
    )
}

#[derive(Clone, PartialEq)]
struct SliderSkin;

impl Skin<Slider> for SliderSkin {
    fn measure(&self, _: &Slider, _: Constraints) -> Size {
        Size::new(120., control_height())
    }
    fn same_layout(&self, _: &Slider, _: &Styled<Slider, Self>, _: Constraints) -> bool {
        true
    }
    fn paint(&self, _: &Slider, state: &SliderState, surface: Surface<'_>, area: Rect) {
        surface.paint_slider_area(area, *state);
    }
}

pub(crate) fn slider_control<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    action: A,
    name: Prop<Rc<str>>,
    range: Prop<(i32, i32)>,
    value: Prop<i32>,
) -> Element<'a, A, P> {
    let props = name.zip(range).zip(value);
    Element::property(
        action,
        props.map(|((name, range), value)| {
            Slider::new(name, range, value, crate::tokens::SLIDER_GEOMETRY).styled(SliderSkin)
        }),
    )
}

pub fn slider<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    field: crate::number::Slider<'_, A>,
) -> Element<'a, A, P> {
    slider_control(
        field.action,
        field.name.into_prop(),
        Prop::value(field.bounds),
        Prop::value(field.value),
    )
}

pub fn slider_value<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    key: impl Into<Key>,
    action: A,
    name: impl IntoProp<Rc<str>>,
    range: (i32, i32),
    read: impl FnMut() -> i32 + 'static,
) -> Element<'a, A, P> {
    slider_control(
        action,
        name.into_prop(),
        Prop::value(range),
        bind(key, read),
    )
}
