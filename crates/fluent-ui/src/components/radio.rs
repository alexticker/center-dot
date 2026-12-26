//! Official Microsoft WinUI 3 `RadioButton` & `RadioButtons` group
//! (`RadioButton_themeresources.xaml` / `RadioButtons_themeresources.xaml` / `RadioButtons.cpp`).
//!
//! Fidelity guarantees:
//! - Exact WinUI 3 geometry: `MinWidth = 120px`, `MinHeight = 32px` (`CONTROL_HEIGHT`), `20×20`
//!   circular indicator (`RADIO_SIZE`) pinned to the top `32px` row (`items_start()` + `h(32)`
//!   wrapper + `pt(6)/pb(6)` label for multi-line fidelity), `8px` gap (`SPACE_S`) to `14px`
//!   (`TYPE_BODY`) body label, and `-7,-3,-7,-3` `FocusVisualMargin` outer keyboard focus ring.
//! - Unchecked (`BackgroundSizing="InnerBorderEdge"`): `ControlAltFillColorSecondary` rest /
//!   `Tertiary` hover / `Quarternary` pressed inside a `1px` `ControlStrongStrokeColorDefault`
//!   ring (`ControlStrongStrokeColorDisabled` when pressed or disabled) with smooth `83ms`
//!   `ControlFastOutSlowIn` transitions within the same check state and zero-flash `Duration="0"`
//!   swaps across `Unchecked <-> Checked`.
//! - Unchecked + Pressed inner-dot bloom: pressing down on an unchecked `RadioButton` immediately
//!   shows the inner dot (`Opacity: 1`) blooming `4px -> 10px` over `167ms` (`ControlFastOutSlowIn`)
//!   and transitioning cleanly from `10px -> 14px` (or `12px`) on selection.
//! - Checked: reactive `AccentFillColorDefault` / `Secondary` / `Tertiary` (`AccentFillColorDisabled`
//!   when disabled) outer circle with a centered `12px` inner dot painted with `InnerBorderEdge`
//!   (`10px` crisp core + `1px` translucent bevel elevation stroke), scaling smoothly `1.0` (`12px`)
//!   rest (`167ms`) / `14/12` (`14px`) hover (`250ms`) / `10/12` (`10px`) pressed (`250ms`) /
//!   `14/12` (`14px`) checked-disabled on `ControlFastOutSlowIn` `(0, 0, 0, 1)`, respecting
//!   `reduce_motion()`.
//! - `radio_group`: vertical stack (`8px` gap = `RadioButtonsRowSpacing`), optional `14px` header
//!   (`8px` bottom margin per `RadioButtonsTopHeaderMargin`, also forwarded to UIA `Radiogroup`
//!   accessible name), single-Tab-stop roving focus, mouse-click focus transfer, clamped
//!   `Up`/`Down`/`Left`/`Right` keyboard navigation (no wrap-around, skips disabled options),
//!   `Ctrl+Arrow` focus movement without changing selection, `SetAcceptsReturn(false)` (`Enter`
//!   ignored; activates on click or `Space`), pointer drag-out clearing visual pressed, and Windows
//!   UIA `AccessibilityRole::Radiogroup` / `AccessibilityRole::Radio`.

use crate::{
    primitives::surface::{
        accent_elevation_gradient, control_elevation_gradient, focus_ring,
        paint_inner_border_edge_chrome, pick_theme,
    },
    tokens::{
        CONTROL_CORNER_RADIUS, CONTROL_HEIGHT, DURATION_FAST_MS, DURATION_FASTER_MS,
        DURATION_NORMAL_MS, FAST_OUT_SLOW_IN, FluentColors, LINE_HEIGHT_BODY, RADIO_SIZE, SPACE_S,
        TYPE_BODY, bezier_easing,
    },
};
use nsh_core::{
    AccessibilityState, Checked, KeyCapture, KeyEvent, MouseEvent,
    element::{AdaptiveColor, FontWeight, Painter, canvas, color as resolve_color, dark},
    geometry::{Axis, px},
    keymap::{Key, Keystroke, Modifiers, When},
    prelude::*,
};
use std::{cell::Cell, rc::Rc};

/// Official WinUI 3 `RadioButton` minimum interactive width (`MinWidth = 120`).
const RADIO_MIN_WIDTH: f32 = 120.0;
/// Official WinUI 3 `RadioButton` `FocusVisualMargin` horizontal offset (`-7px`).
const RADIO_FOCUS_MARGIN_X: f32 = 7.0;
/// Official WinUI 3 `RadioButton` `FocusVisualMargin` vertical offset (`-3px`).
const RADIO_FOCUS_MARGIN_Y: f32 = 3.0;
/// Top/bottom label inset aligning `20px` first line to the top `32px` indicator slot (`6px`).
const RADIO_LABEL_PAD_Y: f32 = 6.0;

/// Base diameter of the centered inner check dot (`RadioButtonCheckGlyphSize = 12`).
const RADIO_INNER_DOT_SIZE: f32 = 12.0;
/// Inner dot rest scale (`12 * 1.0 = 12.0px`, matching `RadioButtonCheckGlyphSize`).
const RADIO_DOT_SCALE_REST: f32 = 1.0;
/// Inner dot hover & checked-disabled scale (`12 * 14/12 = 14.0px`).
const RADIO_DOT_SCALE_HOVER: f32 = 14.0 / 12.0;
/// Inner dot pressed scale (`12 * 10/12 = 10.0px`, matching `RadioButtonCheckGlyphPressedSize`
/// and `PressedCheckGlyph` bloom target).
const RADIO_DOT_SCALE_PRESSED: f32 = 10.0 / 12.0;
/// Unchecked pressed bloom start scale (`12 * 4/12 = 4.0px`, matching `PressedCheckGlyph` start).
const RADIO_DOT_SCALE_BLOOM_START: f32 = 4.0 / 12.0;

/// Option item passed to [`radio_group`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RadioOption<T: Copy + PartialEq + 'static> {
    pub value: T,
    pub label: SharedString,
    pub disabled: bool,
}

impl<T: Copy + PartialEq + 'static> RadioOption<T> {
    /// Creates an enabled [`RadioOption`].
    pub fn new(value: T, label: impl Into<SharedString>) -> Self {
        Self {
            value,
            label: label.into(),
            disabled: false,
        }
    }

    /// Creates a disabled [`RadioOption`].
    pub fn disabled(value: T, label: impl Into<SharedString>) -> Self {
        Self {
            value,
            label: label.into(),
            disabled: true,
        }
    }
}

/// Computes the target `(scale, opacity, duration_ms)` of the centered `12px` inner dot.
#[inline]
const fn radio_dot_motion(
    selected: bool,
    disabled: bool,
    hovered: bool,
    pressed: bool,
) -> (f32, f32, f32) {
    if !selected {
        if !disabled && pressed {
            (RADIO_DOT_SCALE_PRESSED, 1.0, DURATION_FAST_MS)
        } else {
            (0.0, 0.0, DURATION_FAST_MS)
        }
    } else if disabled {
        (RADIO_DOT_SCALE_HOVER, 1.0, DURATION_FAST_MS)
    } else if pressed {
        (RADIO_DOT_SCALE_PRESSED, 1.0, DURATION_NORMAL_MS)
    } else if hovered {
        (RADIO_DOT_SCALE_HOVER, 1.0, DURATION_NORMAL_MS)
    } else {
        (RADIO_DOT_SCALE_REST, 1.0, DURATION_FAST_MS)
    }
}

/// Paints the `12×12` WinUI 3 `CheckGlyph` / `PressedCheckGlyph` inner dot with `InnerBorderEdge`:
/// a crisp `10px` core inside a `1px` translucent elevation bevel stroke.
fn paint_radio_inner_dot(selected: bool, disabled: bool, is_dark: bool) -> Painter {
    let radius = RADIO_INNER_DOT_SIZE * 0.5;
    let core_fill = pick_theme(
        if disabled {
            FluentColors::text_on_accent_disabled()
        } else {
            FluentColors::text_on_accent_primary()
        },
        is_dark,
    );
    if disabled {
        paint_inner_border_edge_chrome(
            Painter::new(),
            RADIO_INNER_DOT_SIZE,
            RADIO_INNER_DOT_SIZE,
            radius,
            core_fill,
            pick_theme(FluentColors::control_stroke_default(), is_dark),
        )
    } else if selected {
        paint_inner_border_edge_chrome(
            Painter::new(),
            RADIO_INNER_DOT_SIZE,
            RADIO_INNER_DOT_SIZE,
            radius,
            core_fill,
            accent_elevation_gradient(RADIO_INNER_DOT_SIZE, is_dark),
        )
    } else {
        paint_inner_border_edge_chrome(
            Painter::new(),
            RADIO_INNER_DOT_SIZE,
            RADIO_INNER_DOT_SIZE,
            radius,
            core_fill,
            control_elevation_gradient(RADIO_INNER_DOT_SIZE, is_dark),
        )
    }
}

/// Resolves the WinUI 3 outer circle fill color when checked.
#[inline]
fn checked_circle_fill(disabled: bool, pressed: bool, hovered: bool) -> AdaptiveColor {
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

/// Resolves the WinUI 3 outer circle stroke color when unchecked.
#[inline]
fn unchecked_circle_stroke(disabled: bool, pressed: bool) -> AdaptiveColor {
    if disabled || pressed {
        FluentColors::control_strong_stroke_disabled()
    } else {
        FluentColors::control_strong_stroke_default()
    }
}

/// Computes the next enabled option index when navigating by `delta` (`-1` for Up/Left,
/// `+1` for Down/Right), skipping all disabled options and clamping at the first/last enabled
/// item (matching WinUI 3 `RadioButtons::MoveFocus`, with no wrap-around).
fn next_enabled_index(
    disabled_flags: &[bool],
    current: Option<usize>,
    delta: isize,
) -> Option<usize> {
    let len = disabled_flags.len();
    if len == 0 || disabled_flags.iter().all(|&d| d) {
        return None;
    }
    match current {
        Some(i) if i < len => {
            if delta >= 0 {
                ((i + 1)..len)
                    .find(|&idx| !disabled_flags[idx])
                    .or_else(|| {
                        if !disabled_flags[i] {
                            Some(i)
                        } else {
                            disabled_flags.iter().rposition(|&d| !d)
                        }
                    })
            } else {
                (0..i).rev().find(|&idx| !disabled_flags[idx]).or_else(|| {
                    if !disabled_flags[i] {
                        Some(i)
                    } else {
                        disabled_flags.iter().position(|&d| !d)
                    }
                })
            }
        }
        _ => {
            if delta >= 0 {
                disabled_flags.iter().position(|&d| !d)
            } else {
                disabled_flags.iter().rposition(|&d| !d)
            }
        }
    }
}

/// Resolves which option acts as the single Tab stop for a [`radio_group`].
fn roving_stop_index<T: Copy + PartialEq>(
    values: &[T],
    disabled_flags: &[bool],
    focused: Option<usize>,
    selected: T,
) -> Option<usize> {
    if let Some(idx) = focused
        && disabled_flags.get(idx).is_some_and(|&d| !d)
    {
        return Some(idx);
    }
    if let Some(idx) = values
        .iter()
        .enumerate()
        .position(|(i, &v)| v == selected && !disabled_flags[i])
    {
        return Some(idx);
    }
    disabled_flags.iter().position(|&d| !d)
}

/// Official WinUI 3 standalone `RadioButton`.
pub fn radio_button(
    label: impl IntoReactive<SharedString>,
    selected: impl Fn() -> bool + 'static,
    on_select: impl Fn() + 'static,
) -> impl IntoElement {
    let is_selected = computed(selected);
    radio_item_interactive(label, is_selected, None, on_select)
}

/// Official WinUI 3 disabled `RadioButton`.
pub fn radio_button_disabled(
    label: impl IntoReactive<SharedString>,
    selected: bool,
) -> impl IntoElement {
    let outer_radius = RADIO_SIZE * 0.5;
    let (dot_scale, dot_opacity, _) = radio_dot_motion(selected, true, false, false);

    let unchecked_chrome = canvas(move || {
        if selected {
            return Painter::new();
        }
        paint_inner_border_edge_chrome(
            Painter::new(),
            RADIO_SIZE,
            RADIO_SIZE,
            outer_radius,
            resolve_color(FluentColors::control_alt_disabled()),
            resolve_color(unchecked_circle_stroke(true, false)),
        )
    })
    .absolute()
    .inset(px(0.0))
    .pointer_events(PointerEvents::None);

    let inner_dot = canvas(move || {
        if !selected {
            return Painter::new();
        }
        paint_radio_inner_dot(true, true, dark())
    })
    .size(px(RADIO_INNER_DOT_SIZE))
    .origin_center()
    .pointer_events(PointerEvents::None)
    .scale(dot_scale)
    .opacity(dot_opacity);

    let circle = view()
        .relative()
        .size(px(RADIO_SIZE))
        .flex_shrink(0.0)
        .rounded_full()
        .items_center()
        .justify_center()
        .pointer_events(PointerEvents::None)
        .bg(if selected {
            checked_circle_fill(true, false, false)
        } else {
            AdaptiveColor::TRANSPARENT
        })
        .child(unchecked_chrome)
        .child(inner_dot);

    let circle_slot = view()
        .h(px(CONTROL_HEIGHT))
        .items_center()
        .justify_center()
        .flex_shrink(0.0)
        .pointer_events(PointerEvents::None)
        .child(circle);

    view()
        .min_w(px(RADIO_MIN_WIDTH))
        .min_h(px(CONTROL_HEIGHT))
        .flex_row()
        .items_start()
        .gap(px(SPACE_S))
        .rounded(px(CONTROL_CORNER_RADIUS))
        .disabled(true)
        .role(AccessibilityRole::Radio)
        .accessibility_state(AccessibilityState {
            checked: Some(if selected {
                Checked::True
            } else {
                Checked::False
            }),
            selected,
            disabled: true,
            ..AccessibilityState::default()
        })
        .child(circle_slot)
        .child(
            text(label)
                .pt(px(RADIO_LABEL_PAD_Y))
                .pb(px(RADIO_LABEL_PAD_Y))
                .text_size(px(TYPE_BODY))
                .line_height(px(LINE_HEIGHT_BODY))
                .font_weight(FontWeight::NORMAL)
                .text_color(FluentColors::text_disabled())
                .pointer_events(PointerEvents::None),
        )
}

/// Official WinUI 3 `RadioButtons` vertical group with `8px` item gap (`RadioButtonsRowSpacing`),
/// optional `14px` header (also exposed as the UIA `Radiogroup` accessible name), single-Tab-stop
/// roving focus, clamped `Up`/`Down`/`Left`/`Right` navigation skipping disabled options, and
/// `Ctrl+Arrow` focus-only navigation.
pub fn radio_group<T: Copy + PartialEq + 'static>(
    header: Option<impl IntoReactive<SharedString>>,
    options: Vec<RadioOption<T>>,
    selected: impl Fn() -> T + 'static,
    on_change: impl Fn(T) + 'static,
) -> impl IntoElement {
    let header_reactive = header.map(IntoReactive::into_reactive);
    let selected_memo = computed(selected);
    let on_change: Rc<dyn Fn(T)> = Rc::new(on_change);

    let values: Rc<Vec<T>> = Rc::new(options.iter().map(|o| o.value).collect());
    let disabled_flags: Rc<Vec<bool>> = Rc::new(options.iter().map(|o| o.disabled).collect());
    let item_refs: Rc<Vec<ElementRef>> =
        Rc::new((0..options.len()).map(|_| element_ref()).collect());
    let focused_idx = signal(Option::<usize>::None);

    let stop_idx = {
        let values = Rc::clone(&values);
        let disabled_flags = Rc::clone(&disabled_flags);
        computed(move || {
            roving_stop_index(
                &values,
                &disabled_flags,
                focused_idx.get(),
                selected_memo.get(),
            )
        })
    };

    // Navigate the radio group with Up/Down/Left/Right while any option holds keyboard focus,
    // clamping at the first/last enabled item and skipping disabled options. Holding `Ctrl` moves
    // focus without mutating selection (letting `Space` commit), matching WinUI 3 `RadioButtons`.
    let step_group: Rc<dyn Fn(isize, bool)> = {
        let values = Rc::clone(&values);
        let disabled_flags = Rc::clone(&disabled_flags);
        let item_refs = Rc::clone(&item_refs);
        let on_change = Rc::clone(&on_change);
        Rc::new(move |delta: isize, select: bool| {
            let cur = focused_idx.get_untracked();
            let Some(next) = next_enabled_index(&disabled_flags, cur, delta) else {
                return;
            };
            if cur == Some(next) {
                return;
            }
            focused_idx.set(Some(next));
            item_refs[next].focus();
            if select {
                let next_val = values[next];
                if selected_memo.get_untracked() != next_val {
                    on_change(next_val);
                }
            }
        })
    };

    {
        let step_group = Rc::clone(&step_group);
        effect(move || {
            if focused_idx.get().is_none() {
                return;
            }
            let opts = KeyOptions {
                when: When::Always,
                repeat: true,
                for_focus: true,
                ..Default::default()
            };
            for (key_name, delta, select) in [
                ("up", -1_isize, true),
                ("left", -1, true),
                ("down", 1, true),
                ("right", 1, true),
                ("ctrl+up", -1, false),
                ("ctrl+left", -1, false),
                ("ctrl+down", 1, false),
                ("ctrl+right", 1, false),
            ] {
                let cb = Rc::clone(&step_group);
                on_key_with(key_name, opts, move |_| cb(delta, select));
            }
        });
    }

    let mut list = view()
        .flex_col()
        .gap(px(SPACE_S))
        .role(AccessibilityRole::Radiogroup)
        .accessibility_orientation(Some(Axis::Vertical));

    if let Some(ref header_label) = header_reactive {
        list = list.label(header_label.clone());
    }

    for (idx, opt) in options.into_iter().enumerate() {
        let opt_val = opt.value;
        if opt.disabled {
            let is_selected = computed(move || selected_memo.get() == opt_val);
            list = list.child(radio_item_disabled_reactive(opt.label, is_selected));
        } else {
            let is_selected = computed(move || selected_memo.get() == opt_val);
            let on_change = Rc::clone(&on_change);
            let node_ref = item_refs[idx];
            let roving = RovingBinding {
                node_ref,
                index: idx,
                stop_idx,
                focused_idx,
            };
            list = list.child(radio_item_interactive(
                opt.label,
                is_selected,
                Some(roving),
                move || on_change(opt_val),
            ));
        }
    }

    let mut root = view().flex_col();
    if let Some(header_text) = header_reactive {
        root = root.child(
            text(header_text)
                .text_size(px(TYPE_BODY))
                .line_height(px(LINE_HEIGHT_BODY))
                .font_weight(FontWeight::NORMAL)
                .text_color(FluentColors::text_primary())
                .mb(px(SPACE_S)),
        );
    }
    root.child(list)
}

#[derive(Clone, Copy)]
struct RovingBinding {
    node_ref: ElementRef,
    index: usize,
    stop_idx: Memo<Option<usize>>,
    focused_idx: Signal<Option<usize>>,
}

fn radio_item_disabled_reactive(
    label: impl IntoReactive<SharedString>,
    is_selected: Memo<bool>,
) -> impl IntoElement {
    let outer_radius = RADIO_SIZE * 0.5;

    let unchecked_chrome = canvas(move || {
        if is_selected.get() {
            return Painter::new();
        }
        paint_inner_border_edge_chrome(
            Painter::new(),
            RADIO_SIZE,
            RADIO_SIZE,
            outer_radius,
            resolve_color(FluentColors::control_alt_disabled()),
            resolve_color(unchecked_circle_stroke(true, false)),
        )
    })
    .absolute()
    .inset(px(0.0))
    .pointer_events(PointerEvents::None);

    let inner_dot = canvas(move || {
        if !is_selected.get() {
            return Painter::new();
        }
        paint_radio_inner_dot(true, true, dark())
    })
    .size(px(RADIO_INNER_DOT_SIZE))
    .origin_center()
    .pointer_events(PointerEvents::None)
    .style_with(move |s| {
        let (scale, opacity, _) = radio_dot_motion(is_selected.get(), true, false, false);
        s.scale(scale).opacity(opacity)
    });

    let circle = view()
        .relative()
        .size(px(RADIO_SIZE))
        .flex_shrink(0.0)
        .rounded_full()
        .items_center()
        .justify_center()
        .pointer_events(PointerEvents::None)
        .bg(move || {
            if is_selected.get() {
                checked_circle_fill(true, false, false)
            } else {
                AdaptiveColor::TRANSPARENT
            }
        })
        .child(unchecked_chrome)
        .child(inner_dot);

    let circle_slot = view()
        .h(px(CONTROL_HEIGHT))
        .items_center()
        .justify_center()
        .flex_shrink(0.0)
        .pointer_events(PointerEvents::None)
        .child(circle);

    view()
        .min_w(px(RADIO_MIN_WIDTH))
        .min_h(px(CONTROL_HEIGHT))
        .flex_row()
        .items_start()
        .gap(px(SPACE_S))
        .rounded(px(CONTROL_CORNER_RADIUS))
        .disabled(true)
        .role(AccessibilityRole::Radio)
        .accessibility_state(move || {
            let on = is_selected.get();
            AccessibilityState {
                checked: Some(if on { Checked::True } else { Checked::False }),
                selected: on,
                disabled: true,
                ..AccessibilityState::default()
            }
        })
        .child(circle_slot)
        .child(
            text(label)
                .pt(px(RADIO_LABEL_PAD_Y))
                .pb(px(RADIO_LABEL_PAD_Y))
                .text_size(px(TYPE_BODY))
                .line_height(px(LINE_HEIGHT_BODY))
                .font_weight(FontWeight::NORMAL)
                .text_color(FluentColors::text_disabled())
                .pointer_events(PointerEvents::None),
        )
}

fn radio_item_interactive(
    label: impl IntoReactive<SharedString>,
    is_selected: Memo<bool>,
    roving: Option<RovingBinding>,
    on_select: impl Fn() + 'static,
) -> impl IntoElement {
    let (x1, y1, x2, y2) = FAST_OUT_SLOW_IN;
    let outer_radius = RADIO_SIZE * 0.5;
    let hovered = signal(false);
    let pointer_pressed = signal(false);
    let key_pressed = signal(false);
    // Gate visual pressed styling on `pointer_pressed && hovered` so dragging the pointer outside
    // clears pressed visuals while preserving keyboard `Space` press feedback.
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
    // `Checked -> Unchecked` transitions to eliminate any 83ms flash.
    let unchecked_anim = animated_value(1.0);
    let unchecked_paint = unchecked_anim.interpolate_colors(
        &[0.0, 1.0, 2.0],
        &[
            FluentColors::control_alt_quarternary(),
            FluentColors::control_alt_secondary(),
            FluentColors::control_alt_tertiary(),
        ],
    );
    let initial_selected = untracked(|| is_selected.get());
    let last_target = Cell::new(1.0_f32);
    let was_unchecked = Cell::new(!initial_selected);
    effect(move || {
        let cur_unchecked = !is_selected.get();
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
            last_target.set(target);
            unchecked_anim.set(target);
        } else if (target - last_target.get()).abs() > 1e-3 {
            last_target.set(target);
            if reduce_motion() || !cur_unchecked {
                unchecked_anim.set(target);
            } else {
                unchecked_anim.timing(target, DURATION_FASTER_MS, bezier_easing(FAST_OUT_SLOW_IN));
            }
        }
    });

    // GPU-driven inner-dot scale & opacity animation supporting:
    // - Unchecked + Pressed immediate bloom (`4px -> 10px` over `167ms`, `Opacity: 1`),
    // - Clean continuation into `14px` (hover) or `12px` (rest) upon selection,
    // - Checked hover (`14px`, `250ms`) / press (`10px`, `250ms`) / rest (`12px`, `167ms`).
    let (init_scale, init_opacity, _) = radio_dot_motion(initial_selected, false, false, false);
    let init_dot_scale = if init_opacity > 0.0 {
        init_scale
    } else {
        RADIO_DOT_SCALE_BLOOM_START
    };
    let dot_scale_anim = animated_value(init_dot_scale);
    let dot_opacity_anim = animated_value(init_opacity);
    let dot_was_visible = Cell::new(init_opacity > 0.0);
    let last_dot_scale = Cell::new(init_dot_scale);
    effect(move || {
        let sel = is_selected.get();
        let hov = hovered.get();
        let prs = is_pressed();
        let (target_scale, target_opacity, dur) = radio_dot_motion(sel, false, hov, prs);
        let now_visible = target_opacity > 0.0;
        let prev_visible = dot_was_visible.replace(now_visible);

        if !now_visible {
            dot_opacity_anim.set(0.0);
            dot_scale_anim.set(RADIO_DOT_SCALE_BLOOM_START);
            last_dot_scale.set(RADIO_DOT_SCALE_BLOOM_START);
        } else if !prev_visible {
            dot_opacity_anim.set(1.0);
            last_dot_scale.set(target_scale);
            if reduce_motion() {
                dot_scale_anim.set(target_scale);
            } else {
                let start = if !sel {
                    RADIO_DOT_SCALE_BLOOM_START
                } else {
                    0.0
                };
                dot_scale_anim.set(start);
                dot_scale_anim.timing(target_scale, dur, bezier_easing(FAST_OUT_SLOW_IN));
            }
        } else if (target_scale - last_dot_scale.get()).abs() > 1e-4 {
            last_dot_scale.set(target_scale);
            if reduce_motion() {
                dot_scale_anim.set(target_scale);
            } else {
                dot_scale_anim.timing(target_scale, dur, bezier_easing(FAST_OUT_SLOW_IN));
            }
        }
    });

    let unchecked_chrome = canvas(move || {
        if is_selected.get() {
            return Painter::new();
        }
        paint_inner_border_edge_chrome(
            Painter::new(),
            RADIO_SIZE,
            RADIO_SIZE,
            outer_radius,
            &unchecked_paint,
            resolve_color(unchecked_circle_stroke(false, is_pressed())),
        )
    })
    .absolute()
    .inset(px(0.0))
    .pointer_events(PointerEvents::None);

    // Checked outer circle fill layer: snaps `opacity` instantaneously (`Duration="0"`) across
    // `Unchecked <-> Checked` swaps to eliminate any 83ms border flash while preserving smooth
    // `83ms` hover/press accent transitions within the selected state.
    let checked_bg = view()
        .absolute()
        .inset(px(0.0))
        .rounded_full()
        .pointer_events(PointerEvents::None)
        .bg(move || checked_circle_fill(false, is_pressed(), hovered.get()))
        .transition_colors()
        .duration(faster_ms)
        .ease_bezier(x1, y1, x2, y2)
        .style_with(move |s| s.opacity(if is_selected.get() { 1.0 } else { 0.0 }));

    let inner_dot = canvas(move || {
        let sel = is_selected.get();
        let prs = is_pressed();
        if !sel && !prs {
            return Painter::new();
        }
        paint_radio_inner_dot(sel, false, dark())
    })
    .size(px(RADIO_INNER_DOT_SIZE))
    .origin_center()
    .pointer_events(PointerEvents::None)
    .bind_scale(&dot_scale_anim)
    .bind_opacity(&dot_opacity_anim);

    let circle = view()
        .relative()
        .size(px(RADIO_SIZE))
        .flex_shrink(0.0)
        .rounded_full()
        .items_center()
        .justify_center()
        .pointer_events(PointerEvents::None)
        .child(unchecked_chrome)
        .child(checked_bg)
        .child(inner_dot);

    let circle_slot = view()
        .h(px(CONTROL_HEIGHT))
        .items_center()
        .justify_center()
        .flex_shrink(0.0)
        .pointer_events(PointerEvents::None)
        .child(circle);

    // WinUI 3 `FocusVisualMargin="-7,-3,-7,-3"` outer keyboard focus ring adorner.
    let focus_visual = view()
        .absolute()
        .left(px(-RADIO_FOCUS_MARGIN_X))
        .right(px(-RADIO_FOCUS_MARGIN_X))
        .top(px(-RADIO_FOCUS_MARGIN_Y))
        .bottom(px(-RADIO_FOCUS_MARGIN_Y))
        .rounded(px(CONTROL_CORNER_RADIUS))
        .pointer_events(PointerEvents::None)
        .group_focus_visible(focus_ring);

    // WinUI 3 `SetAcceptsReturn(false)`: capture plain `Enter` so only pointer click and `Space`
    // select the option.
    let enter_capture = KeyCapture::keys([Keystroke {
        modifiers: Modifiers::default(),
        key: Key::Enter,
    }]);

    let row = view()
        .relative()
        .group()
        .min_w(px(RADIO_MIN_WIDTH))
        .min_h(px(CONTROL_HEIGHT))
        .flex_row()
        .items_start()
        .gap(px(SPACE_S))
        .rounded(px(CONTROL_CORNER_RADIUS))
        .role(AccessibilityRole::Radio)
        .capture_keys(enter_capture)
        .accessibility_state(move || {
            let on = is_selected.get();
            AccessibilityState {
                checked: Some(if on { Checked::True } else { Checked::False }),
                selected: on,
                ..AccessibilityState::default()
            }
        })
        .on_mouse_enter(move |_: &MouseEvent| hovered.set(true))
        .on_mouse_leave(move |_: &MouseEvent| hovered.set(false))
        .on_press_down(move |_: &()| pointer_pressed.set(true))
        .on_press_up(move |_: &()| pointer_pressed.set(false))
        .on_key_down(move |e: &KeyEvent| {
            if e.key == " " && !e.modifiers.ctrl && !e.modifiers.alt && !e.modifiers.cmd {
                key_pressed.set(true);
            }
        })
        .on_key_up(move |e: &KeyEvent| {
            if e.key == " " {
                key_pressed.set(false);
            }
        })
        .on_press(move |_: &()| {
            if !is_selected.get_untracked() {
                on_select();
            }
            if let Some(binding) = roving {
                binding.focused_idx.set(Some(binding.index));
                binding.node_ref.focus();
            }
        });

    let row = match roving {
        Some(binding) => row
            .element_ref(&binding.node_ref)
            .focusable(move || binding.stop_idx.get() == Some(binding.index))
            .on_focus(move || binding.focused_idx.set(Some(binding.index)))
            .on_blur(move || {
                key_pressed.set(false);
                if binding.focused_idx.get_untracked() == Some(binding.index) {
                    binding.focused_idx.set(None);
                }
            }),
        None => row.focusable(true).on_blur(move || key_pressed.set(false)),
    };

    row.child(focus_visual).child(circle_slot).child(
        text(label)
            .pt(px(RADIO_LABEL_PAD_Y))
            .pb(px(RADIO_LABEL_PAD_Y))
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
    fn radio_dot_motion_matches_winui3_scales_and_durations() {
        // Unchecked rest / hover / disabled stay hidden.
        assert_eq!(
            radio_dot_motion(false, false, false, false),
            (0.0, 0.0, DURATION_FAST_MS)
        );
        assert_eq!(
            radio_dot_motion(false, false, true, false),
            (0.0, 0.0, DURATION_FAST_MS)
        );
        assert_eq!(
            radio_dot_motion(false, true, true, true),
            (0.0, 0.0, DURATION_FAST_MS)
        );
        // Unchecked + Pressed blooms 4px -> 10px over 167ms with Opacity 1.
        assert_eq!(
            radio_dot_motion(false, false, true, true),
            (RADIO_DOT_SCALE_PRESSED, 1.0, DURATION_FAST_MS)
        );
        // Checked states: 12px rest (167ms), 14px hover (250ms), 10px pressed (250ms), 14px disabled.
        assert_eq!(
            radio_dot_motion(true, false, false, false),
            (RADIO_DOT_SCALE_REST, 1.0, DURATION_FAST_MS)
        );
        assert_eq!(
            radio_dot_motion(true, false, true, false),
            (RADIO_DOT_SCALE_HOVER, 1.0, DURATION_NORMAL_MS)
        );
        assert_eq!(
            radio_dot_motion(true, false, true, true),
            (RADIO_DOT_SCALE_PRESSED, 1.0, DURATION_NORMAL_MS)
        );
        assert_eq!(
            radio_dot_motion(true, true, false, false),
            (RADIO_DOT_SCALE_HOVER, 1.0, DURATION_FAST_MS)
        );
        assert!((RADIO_INNER_DOT_SIZE * RADIO_DOT_SCALE_BLOOM_START - 4.0).abs() < 1e-5);
        assert!((RADIO_INNER_DOT_SIZE * RADIO_DOT_SCALE_REST - 12.0).abs() < 1e-5);
        assert!((RADIO_INNER_DOT_SIZE * RADIO_DOT_SCALE_HOVER - 14.0).abs() < 1e-5);
        assert!((RADIO_INNER_DOT_SIZE * RADIO_DOT_SCALE_PRESSED - 10.0).abs() < 1e-5);

        for &selected in &[false, true] {
            for &disabled in &[false, true] {
                for &is_dark in &[false, true] {
                    let _ = paint_radio_inner_dot(selected, disabled, is_dark);
                }
            }
        }
    }

    #[test]
    fn keyboard_navigation_clamps_at_bounds_and_skips_disabled_options() {
        // Options: [enabled, disabled, enabled, disabled, enabled]
        let flags = [false, true, false, true, false];

        // Forward (Down / Right) skips disabled and clamps at last enabled (4).
        assert_eq!(next_enabled_index(&flags, Some(0), 1), Some(2));
        assert_eq!(next_enabled_index(&flags, Some(2), 1), Some(4));
        assert_eq!(next_enabled_index(&flags, Some(4), 1), Some(4));

        // Backward (Up / Left) skips disabled and clamps at first enabled (0).
        assert_eq!(next_enabled_index(&flags, Some(4), -1), Some(2));
        assert_eq!(next_enabled_index(&flags, Some(2), -1), Some(0));
        assert_eq!(next_enabled_index(&flags, Some(0), -1), Some(0));

        // Leading/trailing disabled items still clamp at inner enabled bounds.
        let padded = [true, false, true, false, true];
        assert_eq!(next_enabled_index(&padded, Some(1), -1), Some(1));
        assert_eq!(next_enabled_index(&padded, Some(1), 1), Some(3));
        assert_eq!(next_enabled_index(&padded, Some(3), 1), Some(3));
        assert_eq!(next_enabled_index(&padded, Some(3), -1), Some(1));

        // No current focus picks first (forward) or last (backward) enabled item.
        assert_eq!(next_enabled_index(&flags, None, 1), Some(0));
        assert_eq!(next_enabled_index(&flags, None, -1), Some(4));
        assert_eq!(next_enabled_index(&padded, None, 1), Some(1));
        assert_eq!(next_enabled_index(&padded, None, -1), Some(3));

        // Single enabled option stays on itself.
        let single = [true, false, true];
        assert_eq!(next_enabled_index(&single, Some(1), 1), Some(1));
        assert_eq!(next_enabled_index(&single, Some(1), -1), Some(1));

        // Empty or all disabled returns None.
        assert_eq!(next_enabled_index(&[], None, 1), None);
        assert_eq!(next_enabled_index(&[true, true], Some(0), 1), None);
    }

    #[test]
    fn roving_stop_prefers_focused_then_selected_then_first_enabled() {
        let values = [10, 20, 30];
        let flags = [true, false, false];

        // Focused enabled item wins
        assert_eq!(roving_stop_index(&values, &flags, Some(2), 20), Some(2));
        // Focused disabled item falls back to selected enabled item
        assert_eq!(roving_stop_index(&values, &flags, Some(0), 30), Some(2));
        // Selected disabled item falls back to first enabled item
        assert_eq!(roving_stop_index(&values, &flags, None, 10), Some(1));
        // All disabled yields None
        assert_eq!(
            roving_stop_index(&values, &[true, true, true], None, 10),
            None
        );
    }

    #[test]
    fn radio_option_constructors_and_geometry_tokens() {
        let a = RadioOption::new(1, "Alpha");
        assert_eq!(a.value, 1);
        assert_eq!(a.label.as_ref(), "Alpha");
        assert!(!a.disabled);

        let b = RadioOption::disabled(2, "Beta");
        assert_eq!(b.value, 2);
        assert_eq!(b.label.as_ref(), "Beta");
        assert!(b.disabled);

        assert_eq!(RADIO_SIZE, 20.0);
        assert_eq!(CONTROL_HEIGHT, 32.0);
        assert_eq!(RADIO_MIN_WIDTH, 120.0);
        assert_eq!(RADIO_FOCUS_MARGIN_X, 7.0);
        assert_eq!(RADIO_FOCUS_MARGIN_Y, 3.0);
        assert_eq!(RADIO_LABEL_PAD_Y, 6.0);
        assert_eq!(SPACE_S, 8.0);
        assert_eq!(RADIO_INNER_DOT_SIZE, 12.0);
    }
}
