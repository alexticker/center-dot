use super::Binding;
use crate::{Element, number::Slider, widget};
use std::borrow::Cow;
/// Accepts a borrowed or owned label, or a keyed [binding](super::bind)
/// that returns a new label when its signals change.
pub fn button<L>(label: L) -> ButtonBuilder<L> {
    ButtonBuilder {
        label,
        accent: false,
        disabled: false,
        name: None,
    }
}

#[must_use = "attach an action with on_click"]
pub struct ButtonBuilder<L> {
    label: L,
    accent: bool,
    disabled: bool,
    name: Option<String>,
}

impl<L> ButtonBuilder<L> {
    pub fn accent(self) -> Self {
        self.accent_if(true)
    }

    pub fn accent_if(mut self, accent: bool) -> Self {
        self.accent = accent;
        self
    }
    /// Override the accessible name, e.g. when an icon is the visual label.
    pub fn name(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }

    pub fn disabled(mut self) -> Self {
        self.disabled = true;
        self
    }
}

impl<'a, L: Into<Cow<'a, str>>> ButtonBuilder<L> {
    pub fn on_click<A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
        self,
        action: A,
    ) -> Element<'a, A, P> {
        widget::action_button(
            action,
            self.label.into(),
            self.name,
            self.accent,
            !self.disabled,
        )
    }
}

impl<F: FnMut() -> String + 'static> ButtonBuilder<Binding<F>> {
    pub fn on_click<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
        self,
        action: A,
    ) -> Element<'a, A, P> {
        widget::bound_button(
            self.label.key,
            action,
            self.name,
            self.accent,
            !self.disabled,
            self.label.read,
        )
    }
}

/// A slider reports an integer value through the application's change event.
pub fn slider<'a>() -> SliderBuilder<'a, i32> {
    SliderBuilder {
        name: "Slider",
        bounds: (0, 100),
        value: 0,
    }
}

#[must_use = "attach an action with on_change"]
pub struct SliderBuilder<'a, V> {
    name: &'a str,
    bounds: (i32, i32),
    value: V,
}

impl<'a, V> SliderBuilder<'a, V> {
    pub fn name(mut self, name: &'a str) -> Self {
        self.name = name;
        self
    }

    pub fn range(mut self, min: i32, max: i32) -> Self {
        self.bounds = (min, max.max(min));
        self
    }

    /// Supply the current value or a keyed [binding](super::bind).
    pub fn value<T>(self, value: T) -> SliderBuilder<'a, T> {
        SliderBuilder {
            name: self.name,
            bounds: self.bounds,
            value,
        }
    }
}

impl<'a> SliderBuilder<'a, i32> {
    pub fn on_change<A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
        self,
        action: A,
    ) -> Element<'a, A, P> {
        widget::slider(Slider {
            name: self.name,
            action,
            value: self.value.clamp(self.bounds.0, self.bounds.1),
            bounds: self.bounds,
        })
    }
}

impl<'a, F: FnMut() -> i32 + 'static> SliderBuilder<'a, Binding<F>> {
    pub fn on_change<A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
        self,
        action: A,
    ) -> Element<'a, A, P> {
        widget::slider_value(
            self.value.key,
            action,
            self.name,
            self.bounds,
            self.value.read,
        )
    }
}
