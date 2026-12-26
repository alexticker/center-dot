//! Official Microsoft WinUI 3 `PasswordBox` (`PasswordBox_themeresources.xaml`,
//! `PasswordBox.cpp`, `PasswordBox_Partial.cpp`).
//!
//! - Exact `32px` `BackgroundSizing="InnerBorderEdge"` `TextControl` shell with `2px` curved
//!   elevation focus border matching [`crate::components::text_box`].
//! - Uses native `nsh_core::element::input().masked(...)` so secret text is masked securely at the
//!   platform layer while preserving the caller's real string state.
//! - Right-side `28×24` `RevealButton` (`focusable(false)` so it never steals focus from the
//!   input, `SubtleFillColor*` hover/press, `12px` [`SegoeGlyph::RevealPassword`] `U+F78D`),
//!   shown strictly when `reveal_mode == PasswordRevealMode::Peek`, the box is focused, text
//!   transitioned empty → non-empty while focused, and width exceeds `70px` (`5 × FontSize`).
//! - Pure WinUI 3 desktop hold-to-peek (`RevealPassword(isPressed)`): reveals strictly while
//!   holding pointer down on `RevealButton` or holding `Alt+F8`, immediately re-masking on
//!   release, pointer leave, blur, or empty input.

use crate::{
    components::text_box::{SubmitHandler, text_control_shell_sized},
    primitives::segoe_glyphs::{SegoeGlyph, paint_segoe_glyph},
    tokens::{
        CONTROL_CORNER_RADIUS, CONTROL_HEIGHT, DURATION_FASTER_MS, FAST_OUT_SLOW_IN, FluentColors,
        STROKE_THIN, TYPE_BODY,
    },
};
use nsh_core::{
    KeyEvent, MouseEvent, PressEvent,
    element::{AdaptiveColor, canvas, color as resolve_color, input},
    geometry::{Bounds, Points, px},
    keymap::Modifiers,
    prelude::*,
};
use std::rc::Rc;

/// WinUI 3 `RevealButton` pill width (`28px`) and height (`24px`).
const REVEAL_BUTTON_WIDTH: f32 = 28.0;
const REVEAL_BUTTON_HEIGHT: f32 = 24.0;
/// `PasswordBoxIconFontSize` (`12px` `SegoeIcons.ttf` `U+F78D`).
const REVEAL_GLYPH_SIZE: f32 = 12.0;
/// WinUI 3 `PasswordBox.cpp:434` minimum width (`5 * FontSize = 70px`) required to show `RevealButton`.
const REVEAL_BUTTON_MIN_BOX_WIDTH: f32 = 70.0;

/// Controls how [`password_box`] displays entered characters (`PasswordRevealMode` in WinUI 3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PasswordRevealMode {
    /// Masked by default with the eye `RevealButton` available while typing (WinUI 3 default).
    Peek,
    /// Always masked; the `RevealButton` is never shown.
    Hidden,
    /// Always visible in plain text; the `RevealButton` is not shown.
    Visible,
}

/// Whether the password input should currently mask its characters.
#[inline]
fn should_mask(mode: PasswordRevealMode, peeking: bool) -> bool {
    match mode {
        PasswordRevealMode::Hidden => true,
        PasswordRevealMode::Visible => false,
        PasswordRevealMode::Peek => !peeking,
    }
}

/// Whether the right-side `RevealButton` should be rendered per WinUI 3 `CanInvokeRevealButton`
/// (`PasswordBox.cpp:238-249,370-377,434,578,616-625`).
#[inline]
fn show_reveal_button(
    mode: PasswordRevealMode,
    focused: bool,
    can_show_reveal: bool,
    has_text: bool,
    box_width: f32,
) -> bool {
    mode == PasswordRevealMode::Peek
        && focused
        && can_show_reveal
        && has_text
        && box_width > REVEAL_BUTTON_MIN_BOX_WIDTH
}

/// Pure check for the WinUI 3 `Alt+F8` hold-to-peek key-down chord (`PasswordBox_Partial.cpp:323-355`).
#[inline]
fn is_peek_chord_down(key: &str, code: &str, modifiers: Modifiers) -> bool {
    modifiers.alt && !modifiers.ctrl && !modifiers.cmd && (key == "F8" || code == "F8")
}

/// Pure check for key-up events that terminate an active `Alt+F8` hold-to-peek.
#[inline]
fn is_peek_chord_up(key: &str, code: &str, modifiers: Modifiers) -> bool {
    key == "F8"
        || code == "F8"
        || key == "Alt"
        || code == "AltLeft"
        || code == "AltRight"
        || !modifiers.alt
}

/// Resolves an explicit width (`> 0.0`) or `None` (stretch `w_full()`).
#[inline]
fn resolve_width(width: f32) -> Option<f32> {
    (width.is_finite() && width > 0.0).then_some(width)
}

/// Official WinUI 3 `PasswordBox` with curved `2px` accent focus bevel, native input masking,
/// and non-focus-stealing `28×24` hold-to-peek `RevealButton` (`Alt+F8` supported).
pub fn password_box(
    value: impl Fn() -> SharedString + 'static,
    placeholder: impl IntoReactive<SharedString>,
    reveal_mode: PasswordRevealMode,
    width: f32,
    on_change: impl Fn(SharedString) + 'static,
    on_submit: Option<SubmitHandler>,
) -> impl IntoElement {
    let (x1, y1, x2, y2) = FAST_OUT_SLOW_IN;
    let value_fn: Rc<dyn Fn() -> SharedString> = Rc::new(value);
    let has_text = {
        let value_fn = Rc::clone(&value_fn);
        computed(move || !value_fn().is_empty())
    };

    let focused = signal(false);
    let can_show_reveal = signal(false);
    let peeking = signal(false);
    let key_peeking = signal(false);
    let box_width = signal(resolve_width(width).unwrap_or(0.0));
    let prev_has_text = stored(untracked(|| !value_fn().is_empty()));
    let input_ref = element_ref();

    // WinUI 3 `m_fCanShowRevealButton`: enabled only on an empty -> non-empty transition while
    // focused, and cleared immediately whenever the password becomes empty.
    effect(move || {
        let now_has_text = has_text.get();
        let had_text = prev_has_text.replace(now_has_text);
        if !now_has_text {
            can_show_reveal.set(false);
            peeking.set(false);
            key_peeking.set(false);
        } else if !had_text && focused.get_untracked() {
            can_show_reveal.set(true);
        }
    });

    let placeholder_string = placeholder.into_reactive().map(|s| s.to_string());
    let value_for_input = Rc::clone(&value_fn);

    let mut field = input()
        .element_ref(&input_ref)
        .flex_1()
        .h_full()
        .min_w(px(0.0))
        .pl(px(10.0))
        .pr(px(4.0))
        .py(px(0.0))
        .bg(AdaptiveColor::TRANSPARENT)
        .border(px(0.0))
        .text_size(px(TYPE_BODY))
        .text_color(FluentColors::text_primary())
        .placeholder_color(move || resolve_color(FluentColors::text_secondary()))
        .selection_color(move || resolve_color(FluentColors::accent_default()))
        .auto_correct(false)
        .auto_capitalize(AutoCapitalize::None)
        .value(move || value_for_input().to_string())
        .placeholder(placeholder_string)
        .masked(move || should_mask(reveal_mode, peeking.get()))
        .on_focus(move || {
            focused.set(true);
            can_show_reveal.set(false);
            prev_has_text.replace(has_text.get_untracked());
        })
        .on_blur(move || {
            focused.set(false);
            can_show_reveal.set(false);
            peeking.set(false);
            key_peeking.set(false);
        })
        .on_change(move |typed: &str| {
            if typed.is_empty() {
                can_show_reveal.set(false);
                peeking.set(false);
                key_peeking.set(false);
            }
            on_change(SharedString::from(typed.to_owned()));
        });

    if let Some(submit_cb) = on_submit {
        field = field.on_submit(move |s: &str| submit_cb(s));
    }

    let reveal_button = when(
        move || {
            show_reveal_button(
                reveal_mode,
                focused.get(),
                can_show_reveal.get(),
                has_text.get(),
                box_width.get(),
            )
        },
        move || {
            let reveal_hovered = signal(false);
            let glyph = canvas(move || {
                let ink = resolve_color(if peeking.get() {
                    FluentColors::text_tertiary()
                } else {
                    FluentColors::text_secondary()
                });
                paint_segoe_glyph(SegoeGlyph::RevealPassword, REVEAL_GLYPH_SIZE, ink)
            })
            .size(px(REVEAL_GLYPH_SIZE))
            .pointer_events(PointerEvents::None);

            view()
                .focusable(false)
                .role(AccessibilityRole::Button)
                .label("Reveal password")
                .w(px(REVEAL_BUTTON_WIDTH))
                .h(px(REVEAL_BUTTON_HEIGHT))
                .mr(px(3.0))
                .rounded(px(CONTROL_CORNER_RADIUS))
                .flex_shrink(0.0)
                .items_center()
                .justify_center()
                .bg(move || {
                    if peeking.get() {
                        FluentColors::subtle_tertiary()
                    } else if reveal_hovered.get() {
                        FluentColors::subtle_secondary()
                    } else {
                        FluentColors::subtle_transparent()
                    }
                })
                .transition_colors()
                .duration(move || {
                    if reduce_motion() {
                        0.0
                    } else {
                        DURATION_FASTER_MS
                    }
                })
                .ease_bezier(x1, y1, x2, y2)
                .on_mouse_enter(move |_: &MouseEvent| reveal_hovered.set(true))
                .on_mouse_leave(move |_: &MouseEvent| {
                    reveal_hovered.set(false);
                    peeking.set(false);
                })
                .on_press_down(move |_: &PressEvent| {
                    if !focused.get_untracked() {
                        input_ref.focus();
                    }
                    peeking.set(true);
                })
                .on_press_up(move |_: &PressEvent| {
                    peeking.set(false);
                })
                .child(glyph)
        },
    );

    let body = view()
        .focusable(false)
        .size_full()
        .flex_row()
        .items_center()
        .on_layout(move |b: &Bounds<Points>| {
            let full_w = b.size.width.0 + 2.0 * STROKE_THIN;
            if (box_width.get_untracked() - full_w).abs() > 0.5 {
                box_width.set(full_w);
            }
        })
        .on_key_down(move |ev: &KeyEvent| {
            if is_peek_chord_down(ev.key.as_ref(), ev.code.as_ref(), ev.modifiers)
                && show_reveal_button(
                    reveal_mode,
                    focused.get_untracked(),
                    can_show_reveal.get_untracked(),
                    has_text.get_untracked(),
                    box_width.get_untracked(),
                )
            {
                key_peeking.set(true);
                peeking.set(true);
            }
        })
        .on_key_up(move |ev: &KeyEvent| {
            if key_peeking.get_untracked()
                && is_peek_chord_up(ev.key.as_ref(), ev.code.as_ref(), ev.modifiers)
            {
                key_peeking.set(false);
                peeking.set(false);
            }
        })
        .on_press_down(move |_: &PressEvent| {
            if !focused.get_untracked() {
                input_ref.focus();
            }
        })
        .child(field)
        .child(reveal_button);

    text_control_shell_sized(resolve_width(width), CONTROL_HEIGHT, focused, body)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reveal_modes_control_masking_and_button_visibility() {
        // Hidden: always masked, button never shown.
        assert!(should_mask(PasswordRevealMode::Hidden, false));
        assert!(should_mask(PasswordRevealMode::Hidden, true));
        assert!(!show_reveal_button(
            PasswordRevealMode::Hidden,
            true,
            true,
            true,
            200.0
        ));

        // Visible: never masked, button never shown.
        assert!(!should_mask(PasswordRevealMode::Visible, false));
        assert!(!should_mask(PasswordRevealMode::Visible, true));
        assert!(!show_reveal_button(
            PasswordRevealMode::Visible,
            true,
            true,
            true,
            200.0
        ));

        // Peek: pure hold-to-peek masking; RevealButton gated on focused + can_show + has_text + width > 70.
        assert!(should_mask(PasswordRevealMode::Peek, false));
        assert!(!should_mask(PasswordRevealMode::Peek, true));
        assert!(show_reveal_button(
            PasswordRevealMode::Peek,
            true,
            true,
            true,
            71.0
        ));
        assert!(!show_reveal_button(
            PasswordRevealMode::Peek,
            false,
            true,
            true,
            200.0
        ));
        assert!(!show_reveal_button(
            PasswordRevealMode::Peek,
            true,
            false,
            true,
            200.0
        ));
        assert!(!show_reveal_button(
            PasswordRevealMode::Peek,
            true,
            true,
            false,
            200.0
        ));
        assert!(!show_reveal_button(
            PasswordRevealMode::Peek,
            true,
            true,
            true,
            70.0
        ));
    }

    #[test]
    fn alt_f8_peek_shortcut_chords_match_winui3_spec() {
        let alt = Modifiers {
            alt: true,
            ..Default::default()
        };
        let ctrl_alt = Modifiers {
            ctrl: true,
            alt: true,
            ..Default::default()
        };
        let none = Modifiers::default();

        assert!(is_peek_chord_down("F8", "F8", alt));
        assert!(!is_peek_chord_down("F8", "F8", none));
        assert!(!is_peek_chord_down("F8", "F8", ctrl_alt));
        assert!(!is_peek_chord_down("F7", "F7", alt));

        assert!(is_peek_chord_up("F8", "F8", alt));
        assert!(is_peek_chord_up("Alt", "AltLeft", none));
        assert!(is_peek_chord_up("a", "KeyA", none));
        assert!(!is_peek_chord_up("Shift", "ShiftLeft", alt));
    }

    #[test]
    fn width_resolution_and_reveal_glyph_are_valid() {
        assert_eq!(resolve_width(240.0), Some(240.0));
        assert_eq!(resolve_width(0.0), None);
        assert_eq!(resolve_width(-10.0), None);
        assert_eq!(resolve_width(f32::NAN), None);
        assert_eq!(REVEAL_BUTTON_WIDTH, 28.0);
        assert_eq!(REVEAL_BUTTON_HEIGHT, 24.0);
        assert_eq!(REVEAL_BUTTON_MIN_BOX_WIDTH, 70.0);
        assert_eq!(SegoeGlyph::RevealPassword.codepoint(), '\u{F78D}');
        assert!(!SegoeGlyph::RevealPassword.path().is_empty());
    }
}
