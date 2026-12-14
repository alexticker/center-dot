//! Signal-backed Fluent controls. These use the public retained-leaf
//! protocol, including the same input and paint primitives as static controls.
#[cfg(test)]
mod tests;

use crate::{
    Element, Key, Surface, ToggleLabels,
    draw::{WEIGHT_NORMAL, draw_fluent_disabled_button, draw_wrapped_text, label_width, text_size},
    element::Rect,
    feedback::Progress,
    input::Drag,
    layout::{Constraints, Size},
    paint::*,
    primitives::{ButtonState, SliderState, ToggleState},
    rendering::{Interaction, Retained},
    style::control_height,
    tokens::{BODY, TOGGLE_LABEL_GAP, TOGGLE_WIDTH},
    uia::Kind,
    widget,
};
use std::rc::Rc;

#[derive(Clone, PartialEq)]
struct Button {
    label: Rc<str>,
    accent: bool,
    enabled: bool,
}
impl Retained for Button {
    type Visual = ButtonState;
    fn measure(&self, limits: Constraints) -> Size {
        widget::button_size(&self.label, limits)
    }
    fn same_layout(&self, previous: &Self, limits: Constraints) -> bool {
        limits.min_size().width == limits.max_size().width || self.label == previous.label
    }
    fn interaction(&self) -> Option<Drag> {
        self.enabled.then_some(Drag::Click)
    }
    fn describe(&self) -> (String, Kind) {
        (
            self.label.to_string(),
            if self.enabled {
                Kind::Button
            } else {
                Kind::DisabledButton
            },
        )
    }
    fn project(&self, state: &mut dyn Interaction) -> Self::Visual {
        state.button()
    }
    fn paint(&self, state: &ButtonState, surface: Surface<'_>, area: Rect) {
        if self.enabled {
            surface.paint_button(area, &self.label, self.accent, *state);
        } else {
            draw_fluent_disabled_button(
                surface.rt,
                surface.dw,
                area,
                &self.label,
                self.accent,
                surface.pal,
            );
        }
    }
}

/// Subscribe a button to a label. A new declaration replaces its dependencies.
pub fn button_text<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    key: impl Into<Key>,
    action: A,
    accent: bool,
    mut read: impl FnMut() -> String + 'static,
) -> Element<'a, A, P> {
    Element::bound(key, action, move || Button {
        label: read().into(),
        accent,
        enabled: true,
    })
}

pub fn button_enabled<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    key: impl Into<Key>,
    action: A,
    name: impl Into<String>,
    mut read: impl FnMut() -> bool + 'static,
) -> Element<'a, A, P> {
    let label: Rc<str> = name.into().into();
    Element::bound(key, action, move || Button {
        label: label.clone(),
        accent: false,
        enabled: read(),
    })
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

#[derive(Clone, PartialEq)]
struct Slider {
    name: Rc<str>,
    range: (i32, i32),
    value: i32,
}
impl Retained for Slider {
    type Visual = SliderState;
    fn measure(&self, _: Constraints) -> Size {
        widget::slider_size()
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
    Element::bound(key, action, move || Slider {
        name: name.clone(),
        range,
        value: read().clamp(range.0, range.1),
    })
}

#[derive(Clone, PartialEq)]
struct Indicator<const RING: bool> {
    name: Rc<str>,
    value: u8,
}
impl<const RING: bool> Retained for Indicator<RING> {
    type Visual = ();
    fn measure(&self, _: Constraints) -> Size {
        if RING {
            Size::new(control_height(), control_height())
        } else {
            Size::new(120., 4.)
        }
    }
    fn same_layout(&self, _: &Self, _: Constraints) -> bool {
        true
    }
    fn describe(&self) -> (String, Kind) {
        (self.name.to_string(), Progress::Percent(self.value).kind())
    }
    fn project(&self, _: &mut dyn Interaction) {}
    fn paint(&self, _: &(), surface: Surface<'_>, area: Rect) {
        let progress = Progress::Percent(self.value);
        if RING {
            surface.paint_progress_ring(area, progress, false);
        } else {
            surface.paint_progress_bar(area, progress, false);
        }
    }
}

pub fn progress_value<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    key: impl Into<Key>,
    action: A,
    name: impl Into<String>,
    ring: bool,
    mut read: impl FnMut() -> i32 + 'static,
) -> Element<'a, A, P> {
    let name: Rc<str> = name.into().into();
    if ring {
        Element::bound(key, action, move || Indicator::<true> {
            name: name.clone(),
            value: read().clamp(0, 100) as u8,
        })
    } else {
        Element::bound(key, action, move || Indicator::<false> {
            name: name.clone(),
            value: read().clamp(0, 100) as u8,
        })
    }
}

#[derive(Clone, PartialEq)]
struct Switch<const ROW: bool> {
    name: Rc<str>,
    checked: bool,
    label: &'static str,
}
impl<const ROW: bool> Retained for Switch<ROW> {
    type Visual = ToggleState;
    const MIN_SIZE: Size = crate::controls::toggle::TRACK_SIZE;

    fn measure(&self, _: Constraints) -> Size {
        if !ROW {
            return Size::new(crate::style::toggle_width(), control_height());
        }
        let width = label_width(&self.name, BODY, WEIGHT_NORMAL)
            + TOGGLE_WIDTH
            + 2. * TOGGLE_LABEL_GAP
            + 34.;
        Size::new(width, control_height())
    }
    fn same_layout(&self, previous: &Self, _: Constraints) -> bool {
        self.name == previous.name
    }
    fn interaction(&self) -> Option<Drag> {
        Some(Drag::Click)
    }
    fn describe(&self) -> (String, Kind) {
        (self.name.to_string(), Kind::Toggle(self.checked))
    }
    fn project(&self, state: &mut dyn Interaction) -> Self::Visual {
        state.toggle(self.checked)
    }
    fn paint(&self, state: &ToggleState, surface: Surface<'_>, area: Rect) {
        if ROW {
            surface.paint_toggle_row(area, &self.name, self.label, *state);
        } else {
            crate::controls::toggle::paint_switch(surface, area, self.label, *state);
        }
    }
}

/// A full-width toggle row with a visible name and a trailing state label.
pub fn toggle_value<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    key: impl Into<Key>,
    action: A,
    name: impl Into<String>,
    labels: ToggleLabels<'static>,
    read: impl FnMut() -> bool + 'static,
) -> Element<'a, A, P> {
    switch_value::<true, _, _>(key, action, name, labels, read)
}

pub(crate) fn switch_value<
    'a,
    const ROW: bool,
    A: Copy + PartialEq + 'a,
    P: Copy + PartialEq + 'a,
>(
    key: impl Into<Key>,
    action: A,
    name: impl Into<String>,
    labels: ToggleLabels<'static>,
    mut read: impl FnMut() -> bool + 'static,
) -> Element<'a, A, P> {
    let name: Rc<str> = name.into().into();
    Element::bound(key, action, move || {
        let checked = read();
        Switch::<ROW> {
            name: name.clone(),
            checked,
            label: if checked { labels.on } else { labels.off },
        }
    })
}

#[derive(Clone, PartialEq)]
struct CheckBox {
    name: Rc<str>,
    value: Option<bool>,
}
impl Retained for CheckBox {
    type Visual = ToggleState;
    fn measure(&self, _: Constraints) -> Size {
        widget::checkbox_size(&self.name)
    }
    fn same_layout(&self, previous: &Self, _: Constraints) -> bool {
        self.name == previous.name
    }
    fn interaction(&self) -> Option<Drag> {
        Some(Drag::Click)
    }
    fn describe(&self) -> (String, Kind) {
        (
            self.name.to_string(),
            self.value.map_or(Kind::Mixed, Kind::Toggle),
        )
    }
    fn project(&self, state: &mut dyn Interaction) -> Self::Visual {
        state.toggle(self.value.unwrap_or(true))
    }
    fn paint(&self, state: &ToggleState, surface: Surface<'_>, area: Rect) {
        surface.paint_checkbox(area, &self.name, self.value, *state);
    }
}

pub fn check_state<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    key: impl Into<Key>,
    action: A,
    name: impl Into<String>,
    mut read: impl FnMut() -> Option<bool> + 'static,
) -> Element<'a, A, P> {
    let name: Rc<str> = name.into().into();
    Element::bound(key, action, move || CheckBox {
        name: name.clone(),
        value: read(),
    })
}
