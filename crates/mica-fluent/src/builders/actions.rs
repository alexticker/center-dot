use crate::{Element, widget};
use mica_core::reactive::{IntoProp, Prop};
use std::rc::Rc;

/// Subtree defaults supplied by [mica_core::Element::provide]. An explicit
/// builder option always has the last word.
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct ButtonStyle {
    pub accent: bool,
}

/// Each property accepts a literal, signal, memo, derived closure or keyed
/// binding. Multiple live properties share one control and input identity.
pub fn button(label: impl IntoProp<Rc<str>>) -> ButtonBuilder {
    ButtonBuilder {
        label: label.into_prop(),
        accent: Prop::value(
            mica_core::Context::get::<ButtonStyle>().is_some_and(|style| style.accent),
        ),
        enabled: Prop::value(true),
        name: Prop::value(None),
    }
}

#[must_use = "attach an action with on_click"]
pub struct ButtonBuilder {
    label: Prop<Rc<str>>,
    accent: Prop<bool>,
    enabled: Prop<bool>,
    name: Prop<Option<Rc<str>>>,
}

impl ButtonBuilder {
    pub fn accent(self) -> Self {
        self.accent_if(true)
    }

    pub fn accent_if(mut self, accent: impl IntoProp<bool>) -> Self {
        self.accent = accent.into_prop();
        self
    }

    /// Override the accessible name, e.g. when an icon is the visual label.
    pub fn name(mut self, name: impl IntoProp<Rc<str>>) -> Self {
        self.name = name.into_prop().map(Some);
        self
    }

    pub fn disabled(self) -> Self {
        self.enabled(false)
    }

    pub fn disabled_if(mut self, disabled: impl IntoProp<bool>) -> Self {
        self.enabled = disabled.into_prop().map(|disabled| !disabled);
        self
    }

    pub fn enabled(mut self, enabled: impl IntoProp<bool>) -> Self {
        self.enabled = enabled.into_prop();
        self
    }

    pub fn on_click<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
        self,
        action: A,
    ) -> Element<'a, A, P> {
        widget::action_button(action, self.label, self.name, self.accent, self.enabled)
    }
}

/// A slider reports an integer value through the application's change event.
pub fn slider() -> SliderBuilder {
    SliderBuilder {
        name: "Slider".into_prop(),
        bounds: Prop::value((0, 100)),
        value: Prop::value(0),
    }
}

#[must_use = "attach an action with on_change"]
pub struct SliderBuilder {
    name: Prop<Rc<str>>,
    bounds: Prop<(i32, i32)>,
    value: Prop<i32>,
}

impl SliderBuilder {
    pub fn name(mut self, name: impl IntoProp<Rc<str>>) -> Self {
        self.name = name.into_prop();
        self
    }

    pub fn range(mut self, min: impl IntoProp<i32>, max: impl IntoProp<i32>) -> Self {
        self.bounds = min.into_prop().zip(max.into_prop());
        self
    }

    pub fn value(mut self, value: impl IntoProp<i32>) -> Self {
        self.value = value.into_prop();
        self
    }

    pub fn on_change<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
        self,
        action: A,
    ) -> Element<'a, A, P> {
        widget::slider_control(action, self.name, self.bounds, self.value)
    }
}
