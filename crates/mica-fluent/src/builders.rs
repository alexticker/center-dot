//! Fluent builders. Terminal methods attach the app's typed action and return
//! the same [Element] used by layout, accessibility and retained painting.
//!
//! ```
//! use mica_fluent::prelude::*;
//!
//! #[derive(Clone, Copy, PartialEq)]
//! enum Action { Save, Opacity }
//!
//! fn appearance(opacity: i32) -> impl IntoElement<'static, Action> {
//!     settings_group("Appearance")
//!         .child(settings_card("Opacity").icon("\u{E706}").content(
//!             slider().name("Opacity").range(0, 100).value(opacity).on_change(Action::Opacity)
//!         ))
//!         .child(button("Save").accent().on_click(Action::Save))
//! }
//! ```

use crate::{
    SettingsCard, ToggleLabels, draw::*, number::Slider, style, tokens, uia::Kind, widget,
};
use mica_core::{
    Element, Key,
    builders::{Flow, IntoElement, column},
    layout::Size,
};
use std::borrow::Cow;
use windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F as Color;

/// A keyed read passed to a reactive property. The callback stays unboxed
/// until the receiving control subscribes to it.
pub struct Binding<F> {
    pub key: Key,
    pub read: F,
}

/// Read signals in the callback so the control can track its dependencies.
/// Keys only need to be unique among siblings.
pub fn bind<T, F: FnMut() -> T + 'static>(key: impl Into<Key>, read: F) -> Binding<F> {
    Binding {
        key: key.into(),
        read,
    }
}

/// Accepts a borrowed or owned label, or a keyed [binding](bind())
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
}

impl<'a, L: Into<Cow<'a, str>>> ButtonBuilder<L> {
    /// Override the accessible name, e.g. when an icon is the visual label.
    pub fn name(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }

    pub fn disabled(mut self) -> Self {
        self.disabled = true;
        self
    }

    pub fn on_click<A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
        self,
        action: A,
    ) -> Element<'a, A, P> {
        let Self {
            label,
            accent,
            disabled,
            name,
        } = self;
        let label = label.into();
        if disabled {
            return Element::custom(
                label,
                |label, limits| widget::button_size(label, limits),
                move |label, control| {
                    control.passive(
                        action,
                        name.as_deref().unwrap_or(&label),
                        Kind::DisabledButton,
                    );
                    control.paint(|s, r| {
                        draw_fluent_disabled_button(s.rt, s.dw, r, &label, accent, s.pal)
                    });
                },
            );
        }
        match name {
            Some(name) => widget::named_button(label, action, accent, name),
            None => widget::button(label, action, accent),
        }
    }
}

impl<F: FnMut() -> String + 'static> ButtonBuilder<Binding<F>> {
    pub fn on_click<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
        self,
        action: A,
    ) -> Element<'a, A, P> {
        widget::button_text(self.label.key, action, self.accent, self.label.read)
    }
}

#[derive(Clone, Copy)]
pub enum Typography {
    Caption,
    Body,
    Subtitle,
    Title,
}

#[derive(Clone, Copy)]
enum TextLayout {
    Wrap,
    SingleLine,
    Centered,
}

/// A wrapping paragraph. The foreground follows the current theme unless
/// [TextBuilder::color] is set explicitly.
pub fn text<'a>(label: impl Into<Cow<'a, str>>) -> TextBuilder<'a> {
    TextBuilder {
        label: label.into(),
        size: tokens::BODY,
        color: None,
        layout: TextLayout::Wrap,
        semibold: false,
    }
}

#[must_use = "insert the text into a parent or call into_element"]
pub struct TextBuilder<'a> {
    label: Cow<'a, str>,
    size: f32,
    color: Option<Color>,
    layout: TextLayout,
    semibold: bool,
}

impl TextBuilder<'_> {
    pub fn typography(mut self, typography: Typography) -> Self {
        self.size = match typography {
            Typography::Caption => tokens::CAPTION,
            Typography::Body => tokens::BODY,
            Typography::Subtitle => tokens::SUBTITLE,
            Typography::Title => tokens::TITLE,
        };
        self.semibold = matches!(typography, Typography::Title | Typography::Subtitle);
        self
    }

    pub fn size(mut self, size: f32) -> Self {
        self.size = size;
        self
    }

    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }

    pub fn single_line(mut self) -> Self {
        self.layout = TextLayout::SingleLine;
        self
    }

    /// Center a single line of text.
    pub fn centered(mut self) -> Self {
        self.layout = TextLayout::Centered;
        self
    }
}

impl<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a> IntoElement<'a, A, P>
    for TextBuilder<'a>
{
    fn into_element(self) -> Element<'a, A, P> {
        let Self {
            label,
            size,
            color,
            layout,
            semibold,
        } = self;
        let weight = if semibold {
            WEIGHT_SEMIBOLD
        } else if matches!(layout, TextLayout::Centered) {
            WEIGHT_MEDIUM
        } else {
            WEIGHT_NORMAL
        };
        Element::custom(
            label,
            move |label, c| match layout {
                TextLayout::Wrap => text_size_with_weight(label, size, weight, c.max_size().width),
                _ => Size::new(
                    label_width(label, size, weight),
                    style::text_size(size) + 8.,
                ),
            },
            move |label, control| {
                control.paint(|s, r| {
                    let color = color.unwrap_or(s.pal.text_primary);
                    match layout {
                        TextLayout::Wrap => {
                            draw_wrapped_text(s.rt, s.dw, &label, r, size, weight, color)
                        }
                        _ => {
                            let alignment = if matches!(layout, TextLayout::Centered) {
                                windows::Win32::Graphics::DirectWrite::DWRITE_TEXT_ALIGNMENT_CENTER
                            } else {
                                ALIGN_LEFT
                            };
                            draw_text(s.rt, s.dw, &label, r, size, weight, color, alignment);
                        }
                    }
                })
            },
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

    /// Supply the current value or a keyed [binding](bind()).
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

/// A standalone switch. Its entire allocated rectangle accepts input.
/// The accessible name is not drawn next to the on/off label.
pub fn toggle_switch<'a>() -> ToggleSwitchBuilder<'a, bool> {
    ToggleSwitchBuilder {
        name: "Toggle",
        labels: ToggleLabels {
            on: "On",
            off: "Off",
        },
        checked: false,
    }
}

#[must_use = "attach an action with on_change"]
pub struct ToggleSwitchBuilder<'a, V> {
    name: &'a str,
    labels: ToggleLabels<'static>,
    checked: V,
}

impl<'a, V> ToggleSwitchBuilder<'a, V> {
    pub fn name(mut self, name: &'a str) -> Self {
        self.name = name;
        self
    }

    pub fn labels(mut self, labels: ToggleLabels<'static>) -> Self {
        self.labels = labels;
        self
    }

    /// Supply the current state or a keyed [binding](bind()).
    pub fn checked<T>(self, checked: T) -> ToggleSwitchBuilder<'a, T> {
        ToggleSwitchBuilder {
            name: self.name,
            labels: self.labels,
            checked,
        }
    }
}

impl<'a> ToggleSwitchBuilder<'a, bool> {
    pub fn on_change<A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
        self,
        action: A,
    ) -> Element<'a, A, P> {
        Element::custom(
            self,
            |_, _| Size::new(style::toggle_width(), style::control_height()),
            move |switch, control| {
                let state = control.toggle(action, switch.name, switch.checked);
                let label = if switch.checked {
                    switch.labels.on
                } else {
                    switch.labels.off
                };
                control.paint(|s, r| crate::controls::toggle::paint_switch(s, r, label, state));
            },
        )
    }
}

impl<'a, F: FnMut() -> bool + 'static> ToggleSwitchBuilder<'a, Binding<F>> {
    pub fn on_change<A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
        self,
        action: A,
    ) -> Element<'a, A, P> {
        crate::bindings::switch_value::<false, _, _>(
            self.checked.key,
            action,
            self.name,
            self.labels,
            self.checked.read,
        )
    }
}

/// A titled section of individually measured cards.
pub fn settings_group<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    title: &'a str,
) -> Flow<'a, A, P> {
    column().gap(4.).child(widget::section_title(title))
}

pub fn settings_card(title: &str) -> SettingsCardBuilder<'_> {
    SettingsCardBuilder {
        title,
        icon: "",
        description: None,
        compact: false,
        width: 0.,
        adaptive: true,
    }
}

#[must_use = "give this card a trailing control with content"]
pub struct SettingsCardBuilder<'a> {
    title: &'a str,
    icon: &'a str,
    description: Option<&'a str>,
    compact: bool,
    width: f32,
    adaptive: bool,
}

impl<'a> SettingsCardBuilder<'a> {
    pub fn icon(mut self, glyph: &'a str) -> Self {
        self.icon = glyph;
        self
    }

    pub fn description(mut self, description: &'a str) -> Self {
        self.description = Some(description);
        self
    }

    pub fn compact(mut self) -> Self {
        self.compact = true;
        self
    }

    /// Reserve a fixed width for the trailing control.
    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self.adaptive = false;
        self
    }

    /// Measure the trailing control with a lower bound on its width.
    pub fn min_width(mut self, width: f32) -> Self {
        self.width = width;
        self.adaptive = true;
        self
    }

    pub fn content<A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
        self,
        child: impl IntoElement<'a, A, P>,
    ) -> Element<'a, A, P> {
        let mut card = SettingsCard::new(self.icon, self.title);
        if let Some(description) = self.description {
            card = card.description(description);
        }
        if self.compact {
            card = card.compact();
        }
        let child = child.into_element();
        if self.adaptive {
            widget::adaptive_setting(card, self.width, child)
        } else {
            widget::setting(card, self.width, child)
        }
    }
}

/// A two-state or tri-state check box. `None` represents a mixed selection.
pub fn checkbox(label: &str) -> CheckboxBuilder<'_, bool> {
    CheckboxBuilder {
        label,
        checked: false,
    }
}

#[must_use = "attach an action with on_change"]
pub struct CheckboxBuilder<'a, V> {
    label: &'a str,
    checked: V,
}

impl<'a, V> CheckboxBuilder<'a, V> {
    /// Accepts either a boolean, `Option<bool>`, or a binding of either type.
    pub fn checked<T>(self, checked: T) -> CheckboxBuilder<'a, T> {
        CheckboxBuilder {
            label: self.label,
            checked,
        }
    }
}

impl<'a, T: Into<Option<bool>>> CheckboxBuilder<'a, T> {
    pub fn on_change<A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
        self,
        action: A,
    ) -> Element<'a, A, P> {
        widget::checkbox(self.label, action, self.checked)
    }
}

impl<'a, T: Into<Option<bool>>, F: FnMut() -> T + 'static> CheckboxBuilder<'a, Binding<F>> {
    pub fn on_change<A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
        self,
        action: A,
    ) -> Element<'a, A, P> {
        let mut read = self.checked.read;
        widget::check_state(self.checked.key, action, self.label, move || read().into())
    }
}
