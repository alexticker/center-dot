//! Official Microsoft WinUI 3 `CheckBox` (`CheckBox_themeresources.xaml` / `CheckBox.xaml` /
//! `AnimatedAcceptVisualSource.cpp` / `CheckBox_Partial.cpp`).
//!
//! Fidelity guarantees:
//! - Exact WinUI 3 geometry: `MinWidth = 120px`, `MinHeight = 32px` (`CONTROL_HEIGHT`), `20×20`
//!   box (`CHECKBOX_SIZE`) pinned to the top `32px` row (`items_start()` + `h(32)` wrapper +
//!   `pt(6)/pb(6)` label for multi-line alignment), `4px` `ControlCornerRadius`, `8px` gap
//!   (`SPACE_S`) to `14px` (`TYPE_BODY`) body label, and `-7,-3,-7,-3` `FocusVisualMargin` outer
//!   keyboard focus ring.
//! - Unchecked (`BackgroundSizing="InnerBorderEdge"`): `ControlAltFillColorSecondary` rest /
//!   `Tertiary` hover / `Quarternary` pressed inside a `1px` `ControlStrongStrokeColorDefault`
//!   border (`ControlStrongStrokeColorDisabled` when pressed or disabled) with smooth `83ms`
//!   `ControlFastOutSlowIn` hover/press transitions within the same check state and zero-flash
//!   instantaneous `Duration="0"` swaps across `Unchecked <-> Checked`.
//! - Checked / Indeterminate (`OuterBorderEdge`): reactive `AccentFillColorDefault` / `Secondary` /
//!   `Tertiary` (`AccentFillColorDisabled` + `1px` `ControlStrongStrokeColorDisabled` border when
//!   disabled) with Direct2D rounded-cap `AnimatedAcceptVisualSource` vector strokes (`1.225px`
//!   width, centered in `20×20` with `0,+1,0,-1` checkmark optical offset and `8.46×1.225px`
//!   centered indeterminate bar), GPU-animated `TrimEnd` (`0 -> 1`, `317ms`
//!   `cubic-bezier(0.55, 0.0, 0.0, 1.0)`) on check and `TrimStart` (`0 -> 1`, `67ms`
//!   `cubic-bezier(0.167, 0.167, 0.833, 0.833)`) on uncheck, snapping immediately when
//!   `reduce_motion()` is enabled.
//! - Interaction & Accessibility: WinUI 3 `SetAcceptsReturn(false)` (`Enter` does NOT toggle;
//!   activates on pointer click or `Space`, plus `+`/`-` for 2-state `checkbox`), pointer drag-out
//!   clears visual pressed (`pressed && hovered` while preserving keyboard `Space` press), and
//!   Windows UIA `AccessibilityRole::Checkbox` (`Checked::{False, True, Mixed}`).

use crate::{
    primitives::surface::{
        focus_ring, paint_inner_border_edge_chrome, paint_outer_border_edge_ring,
    },
    tokens::{
        CHECKBOX_SIZE, CONTROL_CORNER_RADIUS, CONTROL_HEIGHT, DURATION_FASTER_MS, FAST_OUT_SLOW_IN,
        FluentColors, LINE_HEIGHT_BODY, SPACE_S, TYPE_BODY, bezier_easing,
    },
};
use nsh_core::{
    AccessibilityState, Checked, KeyCapture, KeyEvent, MouseEvent,
    canvas::{LineCap, LineJoin},
    element::{AdaptiveColor, FontWeight, Painter, canvas, color as resolve_color},
    geometry::px,
    keymap::{Key, Keystroke, Modifiers},
    prelude::*,
};
use std::{cell::Cell, rc::Rc};

/// Official WinUI 3 `CheckBox` minimum interactive width (`MinWidth = 120`).
const CHECKBOX_MIN_WIDTH: f32 = 120.0;
/// Official WinUI 3 `CheckBox` `FocusVisualMargin` horizontal offset (`-7px`).
const CHECKBOX_FOCUS_MARGIN_X: f32 = 7.0;
/// Official WinUI 3 `CheckBox` `FocusVisualMargin` vertical offset (`-3px`).
const CHECKBOX_FOCUS_MARGIN_Y: f32 = 3.0;
/// Top/bottom label inset aligning `20px` first line to the top `32px` indicator slot (`6px`).
const CHECKBOX_LABEL_PAD_Y: f32 = 6.0;

/// Official WinUI 3 `AnimatedAcceptVisualSource` rounded-cap stroke width (`1.225px` / `~1.23px`).
const CHECKBOX_STROKE_WIDTH: f32 = 1.225;
/// `AnimatedAcceptVisualSource` checkmark vertices inside `20×20` (`Margin="0,1,0,-1"` optical
/// offset; symmetric `9.565px` ink width centered at `x = 10.0`, `6.885px` ink height).
const CHECKMARK_P0: (f32, f32) = (5.83, 10.67);
const CHECKMARK_P1: (f32, f32) = (8.50, 13.33);
const CHECKMARK_P2: (f32, f32) = (14.17, 7.67);
/// Exact polyline arc length of the checkmark stroke (`hypot(2.67, 2.66) + hypot(5.67, 5.66)`).
const CHECKMARK_PATH_LEN: f32 = 11.780_4;

/// `AnimatedAcceptVisualSource` centered indeterminate bar (`8.46×1.225px` ink in `20×20`).
const INDETERMINATE_INK_WIDTH: f32 = 8.46;
/// Path length between round-cap centers (`8.46 - 1.225 = 7.235px`).
const INDETERMINATE_PATH_LEN: f32 = INDETERMINATE_INK_WIDTH - CHECKBOX_STROKE_WIDTH;
const INDETERMINATE_X0: f32 = (CHECKBOX_SIZE - INDETERMINATE_PATH_LEN) * 0.5;
const INDETERMINATE_X1: f32 = (CHECKBOX_SIZE + INDETERMINATE_PATH_LEN) * 0.5;
const INDETERMINATE_Y: f32 = CHECKBOX_SIZE * 0.5;

/// Extra dash length ensuring full stroke coverage at `offset = 0.0` with zero rounding seam.
const CHECKBOX_DASH_OVERLAP: f32 = 0.5;
/// Extra gap padding beyond path length so hidden states never wrap into the next dash.
const CHECKBOX_DASH_GAP_PAD: f32 = 6.0;
/// Hidden-state clearance (`1.5px > 0.6125px` round cap radius) preventing any cap peek.
const CHECKBOX_DASH_CLEARANCE: f32 = 1.5;

/// Official WinUI 3 `AnimatedAcceptVisualSource` check draw-in duration (`317ms`, `TrimEnd 0 -> 1`).
const CHECKBOX_DRAW_IN_MS: f32 = 317.0;
/// Official WinUI 3 `AnimatedAcceptVisualSource` check draw-in spline (`(0.55, 0.0, 0.0, 1.0)`).
const CHECKBOX_DRAW_IN_CURVE: (f32, f32, f32, f32) = (0.55, 0.0, 0.0, 1.0);
/// Official WinUI 3 `AnimatedAcceptVisualSource` uncheck erase duration (`67ms`, `TrimStart 0 -> 1`).
const CHECKBOX_ERASE_MS: f32 = 67.0;
/// Official WinUI 3 `AnimatedAcceptVisualSource` uncheck erase spline (`(0.167, 0.167, 0.833, 0.833)`).
const CHECKBOX_ERASE_CURVE: (f32, f32, f32, f32) = (0.167, 0.167, 0.833, 0.833);

/// Three-state value for a WinUI 3 `CheckBox`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckState {
    Unchecked,
    Checked,
    Indeterminate,
}

impl CheckState {
    /// Converts a boolean checked value into [`CheckState::Checked`] or [`CheckState::Unchecked`].
    #[inline]
    pub const fn from_bool(checked: bool) -> Self {
        if checked {
            Self::Checked
        } else {
            Self::Unchecked
        }
    }

    /// Returns `true` when in [`CheckState::Checked`].
    #[inline]
    pub const fn is_checked(self) -> bool {
        matches!(self, Self::Checked)
    }

    /// Standard tri-state cycle: `Unchecked -> Checked -> Indeterminate -> Unchecked`.
    #[inline]
    pub const fn next(self) -> Self {
        match self {
            Self::Unchecked => Self::Checked,
            Self::Checked => Self::Indeterminate,
            Self::Indeterminate => Self::Unchecked,
        }
    }

    /// Maps this check state to the NSH / UIA [`Checked`] accessibility state.
    #[inline]
    pub const fn to_checked(self) -> Checked {
        match self {
            Self::Unchecked => Checked::False,
            Self::Checked => Checked::True,
            Self::Indeterminate => Checked::Mixed,
        }
    }
}

/// Returns the Direct2D vector path length for a filled [`CheckState`].
#[inline]
const fn check_shape_length(state: CheckState) -> f32 {
    match state {
        CheckState::Checked => CHECKMARK_PATH_LEN,
        CheckState::Indeterminate => INDETERMINATE_PATH_LEN,
        CheckState::Unchecked => 0.0,
    }
}

/// Returns `(dash_len, gap_len, period)` for GPU-animated `TrimEnd`/`TrimStart` stroke dashing.
#[inline]
const fn check_shape_dash_metrics(path_len: f32) -> (f32, f32, f32) {
    let dash = path_len + CHECKBOX_DASH_OVERLAP;
    let gap = path_len + CHECKBOX_DASH_GAP_PAD;
    (dash, gap, dash + gap)
}

/// Paints the `AnimatedAcceptVisualSource` Checked checkmark or Indeterminate horizontal bar
/// onto `painter` (caller configures stroke color, width, cap/join, and optional dash offset).
fn paint_check_shape(painter: Painter, state: CheckState) -> Painter {
    match state {
        CheckState::Checked => painter
            .begin_path()
            .move_to(px(CHECKMARK_P0.0), px(CHECKMARK_P0.1))
            .line_to(px(CHECKMARK_P1.0), px(CHECKMARK_P1.1))
            .line_to(px(CHECKMARK_P2.0), px(CHECKMARK_P2.1))
            .stroke(),
        CheckState::Indeterminate => painter
            .begin_path()
            .move_to(px(INDETERMINATE_X0), px(INDETERMINATE_Y))
            .line_to(px(INDETERMINATE_X1), px(INDETERMINATE_Y))
            .stroke(),
        CheckState::Unchecked => painter,
    }
}

/// Resolves the WinUI 3 check-box fill color for Checked/Indeterminate states.
#[inline]
fn checked_fill_color(disabled: bool, pressed: bool, hovered: bool) -> AdaptiveColor {
    if disabled {
        FluentColors::accent_disabled()
    } else if pressed {
        FluentColors::accent_tertiary()
    } else if hovered {
        FluentColors::accent_secondary()
    } else {
        FluentColors::accent_default()
    }
}

/// Resolves the WinUI 3 check-box border stroke color for Unchecked states.
#[inline]
fn unchecked_stroke_color(disabled: bool, pressed: bool) -> AdaptiveColor {
    if disabled || pressed {
        FluentColors::control_strong_stroke_disabled()
    } else {
        FluentColors::control_strong_stroke_default()
    }
}

/// Resolves the WinUI 3 glyph foreground color inside Checked/Indeterminate boxes.
#[inline]
fn glyph_foreground_color(disabled: bool, pressed: bool) -> AdaptiveColor {
    if disabled {
        FluentColors::text_on_accent_disabled()
    } else if pressed {
        FluentColors::text_on_accent_secondary()
    } else {
        FluentColors::text_on_accent_primary()
    }
}

/// Official WinUI 3 two-state `CheckBox`.
pub fn checkbox(
    label: impl IntoReactive<SharedString>,
    checked: impl Fn() -> bool + 'static,
    on_change: impl Fn(bool) + 'static,
) -> impl IntoElement {
    let state = computed(move || CheckState::from_bool(checked()));
    let on_change: Rc<dyn Fn(bool)> = Rc::new(on_change);
    let on_activate = {
        let on_change = Rc::clone(&on_change);
        move |cur: CheckState| on_change(!cur.is_checked())
    };
    checkbox_interactive(label, state, Some(on_change), on_activate)
}

/// Official WinUI 3 tri-state `CheckBox` cycling `Unchecked -> Checked -> Indeterminate -> Unchecked`
/// (or caller-controlled via `on_change`).
pub fn checkbox_tri_state(
    label: impl IntoReactive<SharedString>,
    state: impl Fn() -> CheckState + 'static,
    on_change: impl Fn(CheckState) + 'static,
) -> impl IntoElement {
    let state = computed(state);
    checkbox_interactive(label, state, None, move |cur| {
        on_change(cur.next());
    })
}

/// Official WinUI 3 disabled `CheckBox` in any [`CheckState`].
pub fn checkbox_disabled(
    label: impl IntoReactive<SharedString>,
    state: CheckState,
) -> impl IntoElement {
    let is_filled = state != CheckState::Unchecked;

    let box_chrome = canvas(move || {
        if is_filled {
            // `CheckBoxCheckBackgroundStrokeCheckedDisabled = ControlStrongStrokeColorDisabledBrush`
            paint_outer_border_edge_ring(
                Painter::new(),
                CHECKBOX_SIZE,
                CHECKBOX_SIZE,
                CONTROL_CORNER_RADIUS,
                resolve_color(FluentColors::control_strong_stroke_disabled()),
            )
        } else {
            paint_inner_border_edge_chrome(
                Painter::new(),
                CHECKBOX_SIZE,
                CHECKBOX_SIZE,
                CONTROL_CORNER_RADIUS,
                resolve_color(FluentColors::control_alt_disabled()),
                resolve_color(unchecked_stroke_color(true, false)),
            )
        }
    })
    .absolute()
    .inset(px(0.0))
    .pointer_events(PointerEvents::None);

    let glyph_view = canvas(move || {
        if !is_filled {
            return Painter::new();
        }
        let ink = resolve_color(glyph_foreground_color(true, false));
        paint_check_shape(
            Painter::new()
                .stroke_color(ink)
                .line_width(px(CHECKBOX_STROKE_WIDTH))
                .line_cap(LineCap::Round)
                .line_join(LineJoin::Round),
            state,
        )
    })
    .absolute()
    .inset(px(0.0))
    .pointer_events(PointerEvents::None);

    let indicator = view()
        .relative()
        .size(px(CHECKBOX_SIZE))
        .flex_shrink(0.0)
        .rounded(px(CONTROL_CORNER_RADIUS))
        .pointer_events(PointerEvents::None)
        .bg(if is_filled {
            checked_fill_color(true, false, false)
        } else {
            AdaptiveColor::TRANSPARENT
        })
        .child(box_chrome)
        .child(glyph_view);

    let indicator_slot = view()
        .h(px(CONTROL_HEIGHT))
        .items_center()
        .justify_center()
        .flex_shrink(0.0)
        .pointer_events(PointerEvents::None)
        .child(indicator);

    view()
        .min_w(px(CHECKBOX_MIN_WIDTH))
        .min_h(px(CONTROL_HEIGHT))
        .flex_row()
        .items_start()
        .gap(px(SPACE_S))
        .rounded(px(CONTROL_CORNER_RADIUS))
        .disabled(true)
        .role(AccessibilityRole::Checkbox)
        .accessibility_state(AccessibilityState {
            checked: Some(state.to_checked()),
            disabled: true,
            ..AccessibilityState::default()
        })
        .child(indicator_slot)
        .child(
            text(label)
                .pt(px(CHECKBOX_LABEL_PAD_Y))
                .pb(px(CHECKBOX_LABEL_PAD_Y))
                .text_size(px(TYPE_BODY))
                .line_height(px(LINE_HEIGHT_BODY))
                .font_weight(FontWeight::NORMAL)
                .text_color(FluentColors::text_disabled())
                .pointer_events(PointerEvents::None),
        )
}

fn checkbox_interactive(
    label: impl IntoReactive<SharedString>,
    state: Memo<CheckState>,
    on_set_two_state: Option<Rc<dyn Fn(bool)>>,
    on_activate: impl Fn(CheckState) + 'static,
) -> impl IntoElement {
    let (x1, y1, x2, y2) = FAST_OUT_SLOW_IN;
    let hovered = signal(false);
    let pointer_pressed = signal(false);
    let key_pressed = signal(false);
    // Gate visual pressed state on `pointer_pressed && hovered` so dragging the pointer outside
    // clears pressed styling while preserving keyboard `Space` press feedback.
    let is_pressed = move || (pointer_pressed.get() && hovered.get()) || key_pressed.get();

    let faster_ms = move || {
        if reduce_motion() {
            0.0
        } else {
            DURATION_FASTER_MS
        }
    };

    // Smooth 83ms `ControlFastOutSlowIn` background transition for Unchecked `InnerBorderEdge`
    // fill (`0.0 = Pressed`, `1.0 = Normal`, `2.0 = PointerOver`), snapping instantaneously on
    // `Checked/Indeterminate -> Unchecked` transitions to avoid any 83ms flash.
    let unchecked_anim = animated_value(1.0);
    let unchecked_paint = unchecked_anim.interpolate_colors(
        &[0.0, 1.0, 2.0],
        &[
            FluentColors::control_alt_quarternary(),
            FluentColors::control_alt_secondary(),
            FluentColors::control_alt_tertiary(),
        ],
    );
    let initial_state = untracked(|| state.get());
    let last_unchecked_target = Cell::new(1.0_f32);
    let was_unchecked = Cell::new(initial_state == CheckState::Unchecked);
    effect(move || {
        let cur_unchecked = state.get() == CheckState::Unchecked;
        let prev_unchecked = was_unchecked.replace(cur_unchecked);
        let target = if !cur_unchecked {
            1.0
        } else if is_pressed() {
            0.0
        } else if hovered.get() {
            2.0
        } else {
            1.0
        };
        if !prev_unchecked && cur_unchecked {
            last_unchecked_target.set(target);
            unchecked_anim.set(target);
        } else if (target - last_unchecked_target.get()).abs() > 1e-3 {
            last_unchecked_target.set(target);
            if reduce_motion() || !cur_unchecked {
                unchecked_anim.set(target);
            } else {
                unchecked_anim.timing(target, DURATION_FASTER_MS, bezier_easing(FAST_OUT_SLOW_IN));
            }
        }
    });

    // GPU-driven `AnimatedAcceptVisualSource` `TrimEnd` (check draw-in: 317ms) & `TrimStart`
    // (uncheck erase: 67ms) stroke dash animation.
    let visible_shape = signal(if initial_state == CheckState::Unchecked {
        None
    } else {
        Some(initial_state)
    });
    let initial_dash_offset = if initial_state == CheckState::Unchecked {
        let (dash, _, _) = check_shape_dash_metrics(CHECKMARK_PATH_LEN);
        dash + CHECKBOX_DASH_CLEARANCE
    } else {
        0.0
    };
    let dash_offset = animated_value(initial_dash_offset);
    let prev_anim_state = Cell::new(initial_state);
    effect(move || {
        let cur = state.get();
        let prev = prev_anim_state.replace(cur);
        if cur == prev {
            return;
        }
        match cur {
            CheckState::Checked | CheckState::Indeterminate => {
                visible_shape.set(Some(cur));
                if reduce_motion() {
                    dash_offset.set(0.0);
                } else {
                    let (dash, _, _) = check_shape_dash_metrics(check_shape_length(cur));
                    dash_offset.set(dash + CHECKBOX_DASH_CLEARANCE);
                    dash_offset.timing(
                        0.0,
                        CHECKBOX_DRAW_IN_MS,
                        bezier_easing(CHECKBOX_DRAW_IN_CURVE),
                    );
                }
            }
            CheckState::Unchecked => {
                if reduce_motion() {
                    visible_shape.set(None);
                    let (dash, _, _) = check_shape_dash_metrics(CHECKMARK_PATH_LEN);
                    dash_offset.set(dash + CHECKBOX_DASH_CLEARANCE);
                } else if prev != CheckState::Unchecked {
                    visible_shape.set(Some(prev));
                    let len = check_shape_length(prev);
                    let (_, _, period) = check_shape_dash_metrics(len);
                    dash_offset.set(period);
                    dash_offset.timing(
                        period - len - CHECKBOX_DASH_CLEARANCE,
                        CHECKBOX_ERASE_MS,
                        bezier_easing(CHECKBOX_ERASE_CURVE),
                    );
                }
            }
        }
    });

    let unchecked_chrome = canvas(move || {
        if state.get() != CheckState::Unchecked {
            return Painter::new();
        }
        paint_inner_border_edge_chrome(
            Painter::new(),
            CHECKBOX_SIZE,
            CHECKBOX_SIZE,
            CONTROL_CORNER_RADIUS,
            &unchecked_paint,
            resolve_color(unchecked_stroke_color(false, is_pressed())),
        )
    })
    .absolute()
    .inset(px(0.0))
    .pointer_events(PointerEvents::None);

    // Checked/Indeterminate fill layer: snaps `opacity` instantaneously (`Duration="0"`) across
    // `Unchecked <-> Checked` swaps to prevent any 83ms flash while preserving 83ms hover/press
    // color transitions within the checked state and live Windows accent reactivity.
    let checked_bg = view()
        .absolute()
        .inset(px(0.0))
        .rounded(px(CONTROL_CORNER_RADIUS))
        .pointer_events(PointerEvents::None)
        .bg(move || checked_fill_color(false, is_pressed(), hovered.get()))
        .transition_colors()
        .duration(faster_ms)
        .ease_bezier(x1, y1, x2, y2)
        .style_with(move |s| {
            s.opacity(if state.get() == CheckState::Unchecked {
                0.0
            } else {
                1.0
            })
        });

    let glyph_view = canvas(move || {
        let Some(shape) = visible_shape.get() else {
            return Painter::new();
        };
        let ink = resolve_color(glyph_foreground_color(false, is_pressed()));
        let (dash, gap, _) = check_shape_dash_metrics(check_shape_length(shape));
        paint_check_shape(
            Painter::new()
                .stroke_color(ink)
                .line_width(px(CHECKBOX_STROKE_WIDTH))
                .line_cap(LineCap::Round)
                .line_join(LineJoin::Round)
                .line_dash(&[px(dash), px(gap)])
                .line_dash_offset(&dash_offset),
            shape,
        )
    })
    .absolute()
    .inset(px(0.0))
    .pointer_events(PointerEvents::None);

    let indicator = view()
        .relative()
        .size(px(CHECKBOX_SIZE))
        .flex_shrink(0.0)
        .rounded(px(CONTROL_CORNER_RADIUS))
        .pointer_events(PointerEvents::None)
        .child(unchecked_chrome)
        .child(checked_bg)
        .child(glyph_view);

    let indicator_slot = view()
        .h(px(CONTROL_HEIGHT))
        .items_center()
        .justify_center()
        .flex_shrink(0.0)
        .pointer_events(PointerEvents::None)
        .child(indicator);

    // WinUI 3 `FocusVisualMargin="-7,-3,-7,-3"` outer keyboard focus ring adorner.
    let focus_visual = view()
        .absolute()
        .left(px(-CHECKBOX_FOCUS_MARGIN_X))
        .right(px(-CHECKBOX_FOCUS_MARGIN_X))
        .top(px(-CHECKBOX_FOCUS_MARGIN_Y))
        .bottom(px(-CHECKBOX_FOCUS_MARGIN_Y))
        .rounded(px(CONTROL_CORNER_RADIUS))
        .pointer_events(PointerEvents::None)
        .group_focus_visible(focus_ring);

    // WinUI 3 `SetAcceptsReturn(false)`: capture plain `Enter` so only pointer click and `Space`
    // (plus `+`/`-` for 2-state `checkbox`) activate the control.
    let enter_capture = KeyCapture::keys([Keystroke {
        modifiers: Modifiers::default(),
        key: Key::Enter,
    }]);

    view()
        .relative()
        .group()
        .min_w(px(CHECKBOX_MIN_WIDTH))
        .min_h(px(CONTROL_HEIGHT))
        .flex_row()
        .items_start()
        .gap(px(SPACE_S))
        .rounded(px(CONTROL_CORNER_RADIUS))
        .role(AccessibilityRole::Checkbox)
        .focusable(true)
        .capture_keys(enter_capture)
        .accessibility_state(move || AccessibilityState {
            checked: Some(state.get().to_checked()),
            ..AccessibilityState::default()
        })
        .on_mouse_enter(move |_: &MouseEvent| hovered.set(true))
        .on_mouse_leave(move |_: &MouseEvent| hovered.set(false))
        .on_press_down(move |_: &()| pointer_pressed.set(true))
        .on_press_up(move |_: &()| pointer_pressed.set(false))
        .on_blur(move || key_pressed.set(false))
        .on_key_down(move |e: &KeyEvent| {
            let no_cmd_mods = !e.modifiers.ctrl && !e.modifiers.alt && !e.modifiers.cmd;
            if e.key == " " && no_cmd_mods {
                key_pressed.set(true);
            } else if !e.repeat
                && no_cmd_mods
                && let Some(ref set_two_state) = on_set_two_state
            {
                if e.key == "+" && !state.get_untracked().is_checked() {
                    set_two_state(true);
                } else if e.key == "-" && state.get_untracked().is_checked() {
                    set_two_state(false);
                }
            }
        })
        .on_key_up(move |e: &KeyEvent| {
            if e.key == " " {
                key_pressed.set(false);
            }
        })
        .on_press(move |_: &()| on_activate(state.get_untracked()))
        .child(focus_visual)
        .child(indicator_slot)
        .child(
            text(label)
                .pt(px(CHECKBOX_LABEL_PAD_Y))
                .pb(px(CHECKBOX_LABEL_PAD_Y))
                .text_size(px(TYPE_BODY))
                .line_height(px(LINE_HEIGHT_BODY))
                .font_weight(FontWeight::NORMAL)
                .text_color(FluentColors::text_primary())
                .pointer_events(PointerEvents::None),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn check_state_cycle_and_bool_conversions() {
        assert_eq!(CheckState::from_bool(false), CheckState::Unchecked);
        assert_eq!(CheckState::from_bool(true), CheckState::Checked);
        assert!(!CheckState::Unchecked.is_checked());
        assert!(CheckState::Checked.is_checked());
        assert!(!CheckState::Indeterminate.is_checked());

        assert_eq!(CheckState::Unchecked.next(), CheckState::Checked);
        assert_eq!(CheckState::Checked.next(), CheckState::Indeterminate);
        assert_eq!(CheckState::Indeterminate.next(), CheckState::Unchecked);
    }

    #[test]
    fn check_state_maps_to_uia_checked_and_animated_vector_geometry() {
        assert_eq!(CheckState::Unchecked.to_checked(), Checked::False);
        assert_eq!(CheckState::Checked.to_checked(), Checked::True);
        assert_eq!(CheckState::Indeterminate.to_checked(), Checked::Mixed);

        // Verify exact `AnimatedAcceptVisualSource` checkmark geometry & path length.
        let seg1 = (CHECKMARK_P1.0 - CHECKMARK_P0.0).hypot(CHECKMARK_P1.1 - CHECKMARK_P0.1);
        let seg2 = (CHECKMARK_P2.0 - CHECKMARK_P1.0).hypot(CHECKMARK_P2.1 - CHECKMARK_P1.1);
        assert!(((seg1 + seg2) - CHECKMARK_PATH_LEN).abs() < 1e-3);
        assert!(((CHECKMARK_P0.0 + CHECKMARK_P2.0) * 0.5 - CHECKBOX_SIZE * 0.5).abs() < 1e-4);

        // Verify `8.46×1.225px` centered indeterminate bar geometry.
        assert!((INDETERMINATE_INK_WIDTH - 8.46).abs() < 1e-4);
        assert!(
            ((INDETERMINATE_X1 - INDETERMINATE_X0) + CHECKBOX_STROKE_WIDTH - 8.46).abs() < 1e-4
        );
        assert!(((INDETERMINATE_X0 + INDETERMINATE_X1) * 0.5 - CHECKBOX_SIZE * 0.5).abs() < 1e-4);
        assert_eq!(INDETERMINATE_Y, CHECKBOX_SIZE * 0.5);

        // Verify dash clearance prevents any round-cap peek when hidden.
        const {
            assert!(CHECKBOX_DASH_CLEARANCE > CHECKBOX_STROKE_WIDTH * 0.5);
        }
        for state in [CheckState::Checked, CheckState::Indeterminate] {
            let len = check_shape_length(state);
            let (dash, gap, period) = check_shape_dash_metrics(len);
            assert!(dash > len);
            assert!(gap > len + 2.0 * CHECKBOX_DASH_CLEARANCE);
            assert!((period - (dash + gap)).abs() < 1e-5);
            let _ = paint_check_shape(Painter::new(), state);
        }
        assert_eq!(check_shape_length(CheckState::Unchecked), 0.0);
    }

    #[test]
    fn checkbox_winui3_geometry_motion_and_token_mappings() {
        assert_eq!(CHECKBOX_SIZE, 20.0);
        assert_eq!(CONTROL_HEIGHT, 32.0);
        assert_eq!(CHECKBOX_MIN_WIDTH, 120.0);
        assert_eq!(CHECKBOX_FOCUS_MARGIN_X, 7.0);
        assert_eq!(CHECKBOX_FOCUS_MARGIN_Y, 3.0);
        assert_eq!(CHECKBOX_LABEL_PAD_Y, 6.0);
        assert_eq!(CONTROL_CORNER_RADIUS, 4.0);
        assert_eq!(SPACE_S, 8.0);
        assert_eq!(CHECKBOX_STROKE_WIDTH, 1.225);
        assert_eq!(CHECKBOX_DRAW_IN_MS, 317.0);
        assert_eq!(CHECKBOX_DRAW_IN_CURVE, (0.55, 0.0, 0.0, 1.0));
        assert_eq!(CHECKBOX_ERASE_MS, 67.0);
        assert_eq!(CHECKBOX_ERASE_CURVE, (0.167, 0.167, 0.833, 0.833));

        assert_eq!(
            checked_fill_color(true, false, false),
            FluentColors::accent_disabled()
        );
        assert_eq!(
            checked_fill_color(false, true, true),
            FluentColors::accent_tertiary()
        );
        assert_eq!(
            checked_fill_color(false, false, true),
            FluentColors::accent_secondary()
        );
        assert_eq!(
            checked_fill_color(false, false, false),
            FluentColors::accent_default()
        );

        assert_eq!(
            unchecked_stroke_color(false, false),
            FluentColors::control_strong_stroke_default()
        );
        assert_eq!(
            unchecked_stroke_color(false, true),
            FluentColors::control_strong_stroke_disabled()
        );
        assert_eq!(
            unchecked_stroke_color(true, false),
            FluentColors::control_strong_stroke_disabled()
        );

        assert_eq!(
            glyph_foreground_color(false, false),
            FluentColors::text_on_accent_primary()
        );
        assert_eq!(
            glyph_foreground_color(false, true),
            FluentColors::text_on_accent_secondary()
        );
        assert_eq!(
            glyph_foreground_color(true, false),
            FluentColors::text_on_accent_disabled()
        );
    }
}
