//! Selection controls share sizing and projection for static and bound values.
use crate::{
    Element, ToggleLabels,
    controls::toggle::{SwitchTarget, switch as compact_switch},
    draw::{WEIGHT_NORMAL, label_width},
    input::{Drag, ToggleState},
    layout::Size,
    paint::{SelectionPaint, TogglePaint},
    style::control_height,
    tokens::{BODY, TOGGLE_LABEL_GAP, TOGGLE_WIDTH},
};
use crate::{
    Key, Surface,
    element::Rect,
    layout::Constraints,
    rendering::{Interaction, Retained},
    uia::Kind,
};
use std::rc::Rc;
/// Anchor a compact switch to the trailing edge of an overlay. Its
/// interaction target only covers the switch and its state label.
pub fn toggle<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    id: A,
    state: (&'a str, bool),
    labels: ToggleLabels<'a>,
) -> Element<'a, A, P> {
    compact_switch(SwitchTarget::Compact, id, state, labels)
}
pub fn toggle_button<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    id: A,
    state: (&'a str, bool),
    labels: ToggleLabels<'a>,
) -> Element<'a, A, P> {
    compact_switch(SwitchTarget::Command, id, state, labels)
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
            + crate::style::toggle_label_width()
            + 4.;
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

pub(crate) fn switch<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    action: A,
    name: &str,
    labels: ToggleLabels<'static>,
    checked: bool,
) -> Element<'a, A, P> {
    Element::retained(
        action,
        Switch::<false> {
            name: name.into(),
            checked,
            label: if checked { labels.on } else { labels.off },
        },
    )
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
struct Choice<const RADIO: bool> {
    name: Rc<str>,
    value: Option<bool>,
}
impl<const RADIO: bool> Retained for Choice<RADIO> {
    type Visual = ToggleState;
    const MIN_SIZE: Size = Size {
        width: 20.,
        height: 20.,
    };
    fn measure(&self, _: Constraints) -> Size {
        choice_size(&self.name)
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
            if RADIO {
                Kind::Choice(self.value == Some(true))
            } else {
                self.value.map_or(Kind::Mixed, Kind::Toggle)
            },
        )
    }
    fn project(&self, state: &mut dyn Interaction) -> Self::Visual {
        state.toggle(self.value.unwrap_or(true))
    }
    fn paint(&self, state: &ToggleState, surface: Surface<'_>, area: Rect) {
        if RADIO {
            surface.paint_radio(area, &self.name, *state)
        } else {
            surface.paint_checkbox(area, &self.name, self.value, *state)
        }
    }
}

fn choice_size(name: &str) -> Size {
    Size::new(
        label_width(name, BODY, WEIGHT_NORMAL) + 32.,
        control_height(),
    )
}

pub fn checkbox<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    name: &str,
    action: A,
    state: impl Into<Option<bool>>,
) -> Element<'a, A, P> {
    Element::retained(
        action,
        Choice::<false> {
            name: name.into(),
            value: state.into(),
        },
    )
}

pub fn radio<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    name: &str,
    action: A,
    selected: bool,
) -> Element<'a, A, P> {
    Element::retained(
        action,
        Choice::<true> {
            name: name.into(),
            value: Some(selected),
        },
    )
}

pub(crate) fn radio_value<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    key: Key,
    name: &str,
    action: A,
    mut read: impl FnMut() -> bool + 'static,
) -> Element<'a, A, P> {
    let name: Rc<str> = name.into();
    Element::bound(key, action, move || Choice::<true> {
        name: name.clone(),
        value: Some(read()),
    })
}

pub fn check_state<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    key: impl Into<Key>,
    action: A,
    name: impl Into<String>,
    mut read: impl FnMut() -> Option<bool> + 'static,
) -> Element<'a, A, P> {
    let name: Rc<str> = name.into().into();
    Element::bound(key, action, move || Choice::<false> {
        name: name.clone(),
        value: read(),
    })
}
