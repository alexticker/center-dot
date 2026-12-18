//! Official WinUI 3 `Button` (`Standard`, `Accent`, `Subtle`, `Destructive`).
//!
//! Includes authentic WinUI 3 pressed text dimming (`TextFillColorSecondary` /
//! `TextOnAccentFillColorSecondary`) and reactive Windows system accent color.

use crate::{
    motion::{DURATION_FASTER_MS, FAST_OUT_SLOW_IN},
    theme::{
        FluentColors,
        geometry::{CONTROL_CORNER_RADIUS, CONTROL_HEIGHT, TYPE_BODY},
    },
};
use nsh_base::button;
use nsh_core::{
    element::{AdaptiveColor, FontWeight, IntoProp},
    geometry::px,
    prelude::*,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ButtonVariant {
    Standard,
    Accent,
    Subtle,
    Destructive,
}

pub fn fluent_button<M>(
    variant: ButtonVariant,
    label: impl IntoReactive<SharedString>,
    disabled: impl IntoProp<bool, M>,
    on_press: impl Fn() + 'static,
) -> impl IntoElement {
    fluent_button_inner(variant, label, disabled, false, on_press)
}

/// Full-width stretched WinUI 3 `Button` (used in `ContentDialog` equal-width `CommandSpace`).
pub fn fluent_button_stretch<M>(
    variant: ButtonVariant,
    label: impl IntoReactive<SharedString>,
    disabled: impl IntoProp<bool, M>,
    on_press: impl Fn() + 'static,
) -> impl IntoElement {
    fluent_button_inner(variant, label, disabled, true, on_press)
}

fn fluent_button_inner<M>(
    variant: ButtonVariant,
    label: impl IntoReactive<SharedString>,
    disabled: impl IntoProp<bool, M>,
    stretch: bool,
    on_press: impl Fn() + 'static,
) -> impl IntoElement {
    let (x1, y1, x2, y2) = FAST_OUT_SLOW_IN;
    let (label_color, pressed_label_color) = match variant {
        ButtonVariant::Accent | ButtonVariant::Destructive => (
            FluentColors::text_on_accent(),
            FluentColors::text_on_accent_secondary(),
        ),
        ButtonVariant::Standard | ButtonVariant::Subtle => {
            (FluentColors::text_primary(), FluentColors::text_secondary())
        }
    };

    let mut base = button()
        .group()
        .disabled(disabled)
        .h(px(CONTROL_HEIGHT))
        .px(px(if variant == ButtonVariant::Subtle {
            10.0
        } else {
            12.0
        }))
        .rounded(px(CONTROL_CORNER_RADIUS))
        .flex_row()
        .items_center()
        .justify_center()
        .gap(px(6.0))
        .transition_colors()
        .duration(DURATION_FASTER_MS)
        .ease_bezier(x1, y1, x2, y2)
        .disabled_style(|s| s.opacity(0.4))
        .focus_visible(|s| {
            s.ring(px(2.0))
                .ring_color(FluentColors::focus_stroke_outer())
                .ring_offset(px(1.0))
                .ring_offset_color(FluentColors::focus_stroke_inner())
        })
        .on_press(move |_: &()| on_press());
    if stretch {
        base = base.w_full();
    }

    let styled = match variant {
        ButtonVariant::Standard => base
            .bg(FluentColors::control_default())
            .border(px(1.0))
            .border_color(FluentColors::control_stroke_default())
            .border_b_color(FluentColors::control_stroke_secondary())
            .hover(|s| s.bg(FluentColors::control_secondary()))
            .active(|s| {
                s.bg(FluentColors::control_tertiary())
                    .border_b_color(FluentColors::control_stroke_default())
            }),
        ButtonVariant::Accent => base
            .bg(FluentColors::accent_default)
            .border(px(1.0))
            .border_color(FluentColors::control_stroke_on_accent())
            .border_b_color(FluentColors::control_stroke_on_accent_bottom())
            .hover(|s| s.bg(FluentColors::accent_secondary()))
            .active(|s| {
                s.bg(FluentColors::accent_tertiary())
                    .border_color(AdaptiveColor::TRANSPARENT)
                    .border_b_color(AdaptiveColor::TRANSPARENT)
            }),
        ButtonVariant::Subtle => base
            .bg(AdaptiveColor::TRANSPARENT)
            .hover(|s| s.bg(FluentColors::subtle_secondary()))
            .active(|s| s.bg(FluentColors::subtle_tertiary())),
        ButtonVariant::Destructive => base
            .bg(FluentColors::critical())
            .border(px(1.0))
            .border_color(FluentColors::control_stroke_on_accent())
            .border_b_color(FluentColors::control_stroke_on_accent_bottom())
            .hover(|s| s.bg(FluentColors::critical_secondary()))
            .active(|s| {
                s.bg(FluentColors::critical_tertiary())
                    .border_b_color(FluentColors::control_stroke_on_accent())
            }),
    };

    styled.child(
        text(label)
            .text_size(px(TYPE_BODY - 0.5))
            .font_weight(FontWeight::NORMAL)
            .text_color(label_color)
            .group_active(move |s| s.text_color(pressed_label_color)),
    )
}

pub fn accent_button<M>(
    label: impl IntoReactive<SharedString>,
    disabled: impl IntoProp<bool, M>,
    on_press: impl Fn() + 'static,
) -> impl IntoElement {
    fluent_button(ButtonVariant::Accent, label, disabled, on_press)
}

pub fn subtle_button<M>(
    label: impl IntoReactive<SharedString>,
    disabled: impl IntoProp<bool, M>,
    on_press: impl Fn() + 'static,
) -> impl IntoElement {
    fluent_button(ButtonVariant::Subtle, label, disabled, on_press)
}

pub fn destructive_button(
    label: impl IntoReactive<SharedString>,
    on_press: impl Fn() + 'static,
) -> impl IntoElement {
    fluent_button(ButtonVariant::Destructive, label, false, on_press)
}
