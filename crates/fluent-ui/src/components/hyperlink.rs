//! Official Microsoft WinUI 3 `HyperlinkButton` (`HyperlinkButton_themeresources.xaml`).
//!
//! - Geometry: `32px` min-height (`CONTROL_HEIGHT`), `4px` `ControlCornerRadius`, and
//!   `HyperlinkButtonPadding` (`12px` horizontal, `6px` top, `7px` bottom — matching
//!   `HyperlinkButton_themeresources.xaml` `1 + (11,5,11,6)` and `fluent_button`).
//! - Surface states (`83ms` `ControlFastOutSlowIn`, `0ms` when `reduce_motion()`):
//!   transparent at rest (`SubtleFillColorTransparent`), `SubtleFillColorSecondary` on hover,
//!   `SubtleFillColorTertiary` on press, and `SubtleFillColorDisabled` when disabled.
//! - Foreground states (`14px` Segoe UI Variable): `AccentTextFillColorPrimary` at rest,
//!   `AccentTextFillColorSecondary` on hover, `AccentTextFillColorTertiary` on press, and
//!   `AccentTextFillColorDisabled` when disabled.
//! - Accessibility & focus: UIA [`AccessibilityRole::Link`] with standard WinUI 3 [`focus_ring`].

use crate::{
    primitives::surface::focus_ring,
    tokens::{
        CONTROL_CORNER_RADIUS, CONTROL_HEIGHT, DURATION_FASTER_MS, FAST_OUT_SLOW_IN, FluentColors,
        TYPE_BODY,
    },
};
use nsh_base::button;
use nsh_core::{
    MouseEvent,
    element::{AdaptiveColor, FontWeight},
    geometry::px,
    prelude::*,
};

/// `HyperlinkButtonPadding` horizontal inset (`12px`).
const HYPERLINK_PAD_X: f32 = 12.0;
/// `HyperlinkButtonPadding` top inset (`6px` = `1px` border + `5px` padding).
const HYPERLINK_PAD_TOP: f32 = 6.0;
/// `HyperlinkButtonPadding` bottom inset (`7px` = `1px` border + `6px` padding).
const HYPERLINK_PAD_BOTTOM: f32 = 7.0;

#[inline]
fn hyperlink_bg(hovered: bool, pressed: bool, disabled: bool) -> AdaptiveColor {
    if disabled {
        FluentColors::subtle_disabled()
    } else if pressed {
        FluentColors::subtle_tertiary()
    } else if hovered {
        FluentColors::subtle_secondary()
    } else {
        FluentColors::subtle_transparent()
    }
}

#[inline]
fn hyperlink_fg(hovered: bool, pressed: bool, disabled: bool) -> AdaptiveColor {
    if disabled {
        FluentColors::accent_text_disabled()
    } else if pressed {
        FluentColors::accent_text_tertiary()
    } else if hovered {
        FluentColors::accent_text_secondary()
    } else {
        FluentColors::accent_text_primary()
    }
}

/// Official WinUI 3 interactive `HyperlinkButton` with UIA [`AccessibilityRole::Link`].
pub fn hyperlink_button(
    label: impl IntoReactive<SharedString>,
    on_click: impl Fn() + 'static,
) -> impl IntoElement {
    let (x1, y1, x2, y2) = FAST_OUT_SLOW_IN;
    let hovered = signal(false);
    let pressed = signal(false);

    button()
        .role(Some(AccessibilityRole::Link))
        .cursor(Cursor::Pointer)
        .min_h(px(CONTROL_HEIGHT))
        .pl(px(HYPERLINK_PAD_X))
        .pr(px(HYPERLINK_PAD_X))
        .pt(px(HYPERLINK_PAD_TOP))
        .pb(px(HYPERLINK_PAD_BOTTOM))
        .rounded(px(CONTROL_CORNER_RADIUS))
        .flex_row()
        .items_center()
        .justify_center()
        .bg(move || hyperlink_bg(hovered.get(), pressed.get(), false))
        .transition_colors()
        .duration(move || {
            if reduce_motion() {
                0.0
            } else {
                DURATION_FASTER_MS
            }
        })
        .ease_bezier(x1, y1, x2, y2)
        .focus_visible(focus_ring)
        .on_mouse_enter(move |_: &MouseEvent| hovered.set(true))
        .on_mouse_leave(move |_: &MouseEvent| {
            hovered.set(false);
            pressed.set(false);
        })
        .on_press_down(move |_: &()| pressed.set(true))
        .on_press_up(move |_: &()| pressed.set(false))
        .on_press(move |_: &()| on_click())
        .child(
            text(label)
                .text_size(px(TYPE_BODY))
                .line_height(px(19.0))
                .font_weight(FontWeight::NORMAL)
                .text_color(move || hyperlink_fg(hovered.get(), pressed.get(), false)),
        )
}

/// Disabled WinUI 3 `HyperlinkButton` (`AccentTextFillColorDisabled`, `SubtleFillColorDisabled`,
/// non-interactive, UIA [`AccessibilityRole::Link`]).
pub fn hyperlink_button_disabled(label: impl IntoReactive<SharedString>) -> impl IntoElement {
    button()
        .role(Some(AccessibilityRole::Link))
        .disabled(true)
        .min_h(px(CONTROL_HEIGHT))
        .pl(px(HYPERLINK_PAD_X))
        .pr(px(HYPERLINK_PAD_X))
        .pt(px(HYPERLINK_PAD_TOP))
        .pb(px(HYPERLINK_PAD_BOTTOM))
        .rounded(px(CONTROL_CORNER_RADIUS))
        .flex_row()
        .items_center()
        .justify_center()
        .bg(hyperlink_bg(false, false, true))
        .child(
            text(label)
                .text_size(px(TYPE_BODY))
                .line_height(px(19.0))
                .font_weight(FontWeight::NORMAL)
                .text_color(hyperlink_fg(false, false, true)),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hyperlink_padding_and_min_height_match_winui3_spec() {
        assert_eq!(CONTROL_HEIGHT, 32.0);
        assert_eq!(CONTROL_CORNER_RADIUS, 4.0);
        assert_eq!(HYPERLINK_PAD_X, 12.0);
        assert_eq!(HYPERLINK_PAD_TOP, 6.0);
        assert_eq!(HYPERLINK_PAD_BOTTOM, 7.0);
    }

    #[test]
    fn hyperlink_surface_and_foreground_states_match_winui3_tokens() {
        // Rest
        assert_eq!(
            hyperlink_bg(false, false, false),
            FluentColors::subtle_transparent()
        );
        assert_eq!(
            hyperlink_fg(false, false, false),
            FluentColors::accent_text_primary()
        );

        // PointerOver
        assert_eq!(
            hyperlink_bg(true, false, false),
            FluentColors::subtle_secondary()
        );
        assert_eq!(
            hyperlink_fg(true, false, false),
            FluentColors::accent_text_secondary()
        );

        // Pressed (takes precedence over hover)
        assert_eq!(
            hyperlink_bg(true, true, false),
            FluentColors::subtle_tertiary()
        );
        assert_eq!(
            hyperlink_fg(true, true, false),
            FluentColors::accent_text_tertiary()
        );

        // Disabled (takes precedence over hover & pressed)
        assert_eq!(
            hyperlink_bg(true, true, true),
            FluentColors::subtle_disabled()
        );
        assert_eq!(
            hyperlink_fg(true, true, true),
            FluentColors::accent_text_disabled()
        );
    }
}
