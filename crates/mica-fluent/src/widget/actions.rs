//! Static and bound buttons share the same retained representation.
use crate::{
    ButtonContent, Element, Key, Surface,
    controls::buttons::ButtonsControls,
    draw::{WEIGHT_MEDIUM, WEIGHT_NORMAL, draw_fluent_disabled_button, label_width},
    element::Rect,
    input::ButtonState,
    layout::{Constraints, Size},
    paint::{ButtonsPaint, FluentPaint},
    style::control_height,
    tokens::BODY,
    uia::Kind,
};
use mica_core::{
    primitives::{Button, Control, Link, Skin, Styled},
    reactive::{IntoProp, Prop, bind},
};
use std::rc::Rc;
use windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F as Color;

#[derive(Clone, PartialEq)]
struct ButtonSkin {
    accent: bool,
}
impl Skin<Button> for ButtonSkin {
    fn measure(&self, button: &Button, limits: Constraints) -> Size {
        let width = if limits.min_size().width == limits.max_size().width {
            limits.min_size().width
        } else {
            (label_width(&button.label, BODY, WEIGHT_NORMAL).ceil() + 24.).max(64.)
        };
        Size::new(width, control_height())
    }
    fn same_layout(
        &self,
        button: &Button,
        previous: &Styled<Button, Self>,
        limits: Constraints,
    ) -> bool {
        limits.min_size().width == limits.max_size().width || button.label == previous.control.label
    }
    fn paint(&self, button: &Button, state: &ButtonState, surface: Surface<'_>, area: Rect) {
        if button.enabled {
            surface.paint_button(area, &button.label, self.accent, *state);
        } else {
            draw_fluent_disabled_button(
                surface.rt,
                surface.dw,
                area,
                &button.label,
                self.accent,
                surface.pal,
            );
        }
    }
}

pub(crate) fn action_button<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    action: A,
    label: Prop<Rc<str>>,
    name: Prop<Option<Rc<str>>>,
    accent: Prop<bool>,
    enabled: Prop<bool>,
) -> Element<'a, A, P> {
    let visual =
        label
            .zip(name)
            .zip(accent.zip(enabled))
            .map(|((label, name), (accent, enabled))| {
                Button {
                    label,
                    name,
                    enabled,
                }
                .styled(ButtonSkin { accent })
            });
    Element::property(action, visual)
}

#[derive(Clone, PartialEq)]
struct LinkSkin;
impl Skin<Link> for LinkSkin {
    fn measure(&self, link: &Link, _: Constraints) -> Size {
        Size::new(
            label_width(&link.0, BODY, WEIGHT_MEDIUM).ceil() + 16.,
            control_height(),
        )
    }
    fn paint(&self, link: &Link, state: &ButtonState, surface: Surface<'_>, area: Rect) {
        surface.paint_hyperlink(area, &link.0, *state);
    }
}
pub fn hyperlink<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    label: impl IntoProp<Rc<str>>,
    action: A,
) -> Element<'a, A, P> {
    Element::property(
        action,
        label.into_prop().map(|label| Link(label).styled(LinkSkin)),
    )
}

pub fn button_text<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    key: impl Into<Key>,
    action: A,
    accent: bool,
    read: impl FnMut() -> String + 'static,
) -> Element<'a, A, P> {
    button(bind(key, read), action, accent)
}

pub fn button_enabled<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    key: impl Into<Key>,
    action: A,
    name: impl Into<String>,
    read: impl FnMut() -> bool + 'static,
) -> Element<'a, A, P> {
    crate::builders::button(name.into())
        .enabled(bind(key, read))
        .on_click(action)
}

pub fn button<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    label: impl IntoProp<Rc<str>>,
    action: A,
    accent: impl IntoProp<bool>,
) -> Element<'a, A, P> {
    crate::builders::button(label)
        .accent_if(accent)
        .on_click(action)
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
