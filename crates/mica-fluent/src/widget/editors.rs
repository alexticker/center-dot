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
use crate::{
    Key, Surface,
    element::Rect,
    layout::Constraints,
    rendering::{Interaction, Retained},
    uia::Kind,
};
use crate::{
    input::{Drag, SliderState},
    paint::FluentPaint,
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
struct Slider {
    name: Rc<str>,
    range: (i32, i32),
    value: i32,
}
impl Slider {
    fn new(name: Rc<str>, (min, max): (i32, i32), value: i32) -> Self {
        let max = max.max(min);
        Self {
            name,
            range: (min, max),
            value: value.clamp(min, max),
        }
    }
}

pub fn slider<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    field: crate::number::Slider<'_, A>,
) -> Element<'a, A, P> {
    Element::retained(
        field.action,
        Slider::new(field.name.into(), field.bounds, field.value),
    )
}

impl Retained for Slider {
    type Visual = SliderState;
    fn measure(&self, _: Constraints) -> Size {
        Size::new(120., control_height())
    }
    fn same_layout(&self, _: &Self, _: Constraints) -> bool {
        true
    }
    fn interaction(&self) -> Option<Drag> {
        Some(Drag::Slider(
            self.range.0,
            self.range.1,
            self.value,
            crate::tokens::SLIDER_GEOMETRY,
        ))
    }
    fn describe(&self) -> (String, Kind) {
        (
            self.name.to_string(),
            Kind::Slider(self.range.0, self.range.1, self.value),
        )
    }
    fn project(&self, state: &mut dyn Interaction) -> Self::Visual {
        state.slider(self.value, self.range)
    }
    fn paint(&self, state: &SliderState, surface: Surface<'_>, area: Rect) {
        surface.paint_slider_area(area, *state);
    }
}

pub fn slider_value<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    key: impl Into<Key>,
    action: A,
    name: impl Into<String>,
    range: (i32, i32),
    mut read: impl FnMut() -> i32 + 'static,
) -> Element<'a, A, P> {
    let name: Rc<str> = name.into().into();
    Element::bound(key, action, move || {
        Slider::new(name.clone(), range, read())
    })
}
