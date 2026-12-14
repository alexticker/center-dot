//! Static and bound buttons share the same retained representation.
use crate::{
    ButtonContent, Element,
    controls::buttons::ButtonsControls,
    draw::{WEIGHT_MEDIUM, WEIGHT_NORMAL, draw_fluent_disabled_button, label_width},
    input::{ButtonState, Drag},
    layout::Size,
    paint::{ButtonsPaint, FluentPaint},
    style::control_height,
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
#[derive(Clone, PartialEq)]
struct Button {
    label: Rc<str>,
    name: Option<Rc<str>>,
    accent: bool,
    enabled: bool,
}
impl Retained for Button {
    type Visual = ButtonState;
    fn measure(&self, limits: Constraints) -> Size {
        let width = if limits.min_size().width == limits.max_size().width {
            limits.min_size().width
        } else {
            (label_width(&self.label, BODY, WEIGHT_NORMAL).ceil() + 24.).max(64.)
        };
        Size::new(width, control_height())
    }
    fn same_layout(&self, previous: &Self, limits: Constraints) -> bool {
        limits.min_size().width == limits.max_size().width || self.label == previous.label
    }
    fn interaction(&self) -> Option<Drag> {
        self.enabled.then_some(Drag::Click)
    }
    fn describe(&self) -> (String, Kind) {
        (
            self.name.as_ref().unwrap_or(&self.label).to_string(),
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

pub(crate) fn action_button<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    action: A,
    label: Cow<'a, str>,
    name: Option<String>,
    accent: bool,
    enabled: bool,
) -> Element<'a, A, P> {
    Element::retained(
        action,
        Button {
            label: label.into(),
            name: name.map(Into::into),
            accent,
            enabled,
        },
    )
}

pub(crate) fn bound_button<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    key: Key,
    action: A,
    name: Option<String>,
    accent: bool,
    enabled: bool,
    mut read: impl FnMut() -> String + 'static,
) -> Element<'a, A, P> {
    let name: Option<Rc<str>> = name.map(Into::into);
    Element::bound(key, action, move || Button {
        label: read().into(),
        name: name.clone(),
        accent,
        enabled,
    })
}

#[derive(Clone, PartialEq)]
struct Link(Rc<str>);
impl Retained for Link {
    type Visual = ButtonState;
    fn measure(&self, _: Constraints) -> Size {
        Size::new(
            label_width(&self.0, BODY, WEIGHT_MEDIUM).ceil() + 16.,
            control_height(),
        )
    }
    fn interaction(&self) -> Option<Drag> {
        Some(Drag::Click)
    }
    fn describe(&self) -> (String, Kind) {
        (self.0.to_string(), Kind::Link)
    }
    fn project(&self, state: &mut dyn Interaction) -> Self::Visual {
        state.button()
    }
    fn paint(&self, state: &ButtonState, surface: Surface<'_>, area: Rect) {
        surface.paint_hyperlink(area, &self.0, *state);
    }
}
pub fn hyperlink<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    label: &str,
    action: A,
) -> Element<'a, A, P> {
    Element::retained(action, Link(label.into()))
}

/// Subscribe a button to a label. A new declaration replaces its dependencies.
pub fn button_text<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    key: impl Into<Key>,
    action: A,
    accent: bool,
    read: impl FnMut() -> String + 'static,
) -> Element<'a, A, P> {
    bound_button(key.into(), action, None, accent, true, read)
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
        name: None,
        accent: false,
        enabled: read(),
    })
}

pub fn button<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    label: impl Into<Cow<'a, str>>,
    action: A,
    accent: bool,
) -> Element<'a, A, P> {
    action_button(action, label.into(), None, accent, true)
}
fn overlay_size(content: ButtonContent<'_>) -> Size {
    let width = match content {
        ButtonContent::Icon(_) => control_height(),
        ButtonContent::Text(text) => label_width(text, 13., WEIGHT_MEDIUM).ceil() + 16.,
    };
    Size::new(width, control_height())
}
pub fn overlay_text<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    action: A,
    name: &'a str,
    kind: Kind,
    text: String,
    fg: Color,
) -> Element<'a, A, P> {
    Element::control(
        text,
        |text, _| overlay_size(ButtonContent::Text(text)),
        move |text, ui, r| ui.overlay_button(r, action, name, kind, ButtonContent::Text(&text), fg),
    )
}
pub fn overlay_button<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    action: A,
    name: &'a str,
    kind: Kind,
    content: ButtonContent<'a>,
    fg: Color,
) -> Element<'a, A, P> {
    Element::control(
        content,
        |content, _| overlay_size(*content),
        move |content, ui, r| ui.overlay_button(r, action, name, kind, content, fg),
    )
}
