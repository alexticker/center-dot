//! Selection controls share sizing and projection for static and bound values.
use crate::{
    Element, ToggleLabels,
    controls::toggle::{SwitchTarget, switch as compact_switch},
    draw::{WEIGHT_NORMAL, label_width},
    input::ToggleState,
    layout::Size,
    paint::{SelectionPaint, TogglePaint},
    style::control_height,
    tokens::{BODY, TOGGLE_LABEL_GAP, TOGGLE_WIDTH},
};
use crate::{Key, Surface, element::Rect, layout::Constraints};
use mica_core::{
    primitives::{Control, Radio, Skin, Styled, Toggle},
    reactive::{IntoProp, Prop, bind},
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
struct SwitchSkin<const ROW: bool> {
    label: &'static str,
}
impl<const ROW: bool> Skin<Toggle> for SwitchSkin<ROW> {
    const MIN_SIZE: Size = crate::controls::toggle::TRACK_SIZE;

    fn measure(&self, toggle: &Toggle, _: Constraints) -> Size {
        if !ROW {
            return Size::new(crate::style::toggle_width(), control_height());
        }
        let width = label_width(&toggle.name, BODY, WEIGHT_NORMAL)
            + TOGGLE_WIDTH
            + 2. * TOGGLE_LABEL_GAP
            + crate::style::toggle_label_width()
            + 4.;
        Size::new(width, control_height())
    }
    fn same_layout(
        &self,
        toggle: &Toggle,
        previous: &Styled<Toggle, Self>,
        _: Constraints,
    ) -> bool {
        !ROW || toggle.name == previous.control.name
    }
    fn paint(&self, toggle: &Toggle, state: &ToggleState, surface: Surface<'_>, area: Rect) {
        if ROW {
            surface.paint_toggle_row(area, &toggle.name, self.label, *state);
        } else {
            crate::controls::toggle::paint_switch(surface, area, self.label, *state);
        }
    }
}

pub(crate) fn switch<'a, const ROW: bool, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    action: A,
    name: Prop<Rc<str>>,
    labels: ToggleLabels<'static>,
    checked: Prop<bool>,
) -> Element<'a, A, P> {
    Element::property(
        action,
        name.zip(checked).map(move |(name, checked)| {
            Toggle {
                name,
                checked: Some(checked),
            }
            .styled(SwitchSkin::<ROW> {
                label: if checked { labels.on } else { labels.off },
            })
        }),
    )
}

/// A full-width toggle row with a visible name and a trailing state label.
pub fn toggle_value<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    key: impl Into<Key>,
    action: A,
    name: impl IntoProp<Rc<str>>,
    labels: ToggleLabels<'static>,
    read: impl FnMut() -> bool + 'static,
) -> Element<'a, A, P> {
    switch::<true, _, _>(action, name.into_prop(), labels, bind(key, read))
}

const CHOICE_MIN: Size = Size {
    width: 20.,
    height: 20.,
};
fn choice_size(name: &str) -> Size {
    Size::new(
        label_width(name, BODY, WEIGHT_NORMAL) + 32.,
        control_height(),
    )
}

#[derive(Clone, PartialEq)]
struct ChoiceSkin;

impl Skin<Toggle> for ChoiceSkin {
    const MIN_SIZE: Size = CHOICE_MIN;
    fn measure(&self, toggle: &Toggle, _: Constraints) -> Size {
        choice_size(&toggle.name)
    }
    fn same_layout(
        &self,
        toggle: &Toggle,
        previous: &Styled<Toggle, Self>,
        _: Constraints,
    ) -> bool {
        toggle.name == previous.control.name
    }
    fn paint(&self, toggle: &Toggle, state: &ToggleState, surface: Surface<'_>, area: Rect) {
        surface.paint_checkbox(area, &toggle.name, toggle.checked, *state)
    }
}
impl Skin<Radio> for ChoiceSkin {
    const MIN_SIZE: Size = CHOICE_MIN;
    fn measure(&self, radio: &Radio, _: Constraints) -> Size {
        choice_size(&radio.name)
    }
    fn same_layout(&self, radio: &Radio, previous: &Styled<Radio, Self>, _: Constraints) -> bool {
        radio.name == previous.control.name
    }
    fn paint(&self, radio: &Radio, state: &ToggleState, surface: Surface<'_>, area: Rect) {
        surface.paint_radio(area, &radio.name, *state)
    }
}

pub fn checkbox<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    name: impl IntoProp<Rc<str>>,
    action: A,
    state: impl IntoProp<Option<bool>>,
) -> Element<'a, A, P> {
    let props = name.into_prop().zip(state.into_prop());
    Element::property(
        action,
        props.map(|(name, checked)| Toggle { name, checked }.styled(ChoiceSkin)),
    )
}

pub fn radio<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    name: impl IntoProp<Rc<str>>,
    action: A,
    selected: impl IntoProp<bool>,
) -> Element<'a, A, P> {
    let props = name.into_prop().zip(selected.into_prop());
    Element::property(
        action,
        props.map(|(name, selected)| Radio { name, selected }.styled(ChoiceSkin)),
    )
}

pub fn check_state<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    key: impl Into<Key>,
    action: A,
    name: impl IntoProp<Rc<str>>,
    read: impl FnMut() -> Option<bool> + 'static,
) -> Element<'a, A, P> {
    checkbox(name, action, bind(key, read))
}
