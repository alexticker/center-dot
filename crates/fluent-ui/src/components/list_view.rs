//! Official Microsoft WinUI 3 `ListView` & `ListViewItem` (`ListViewItem_themeresources.xaml` &
//! `ListView_themeresources.xaml`):
//! - Single selection ([`list_view`]) and multi-selection ([`list_view_multi`]).
//! - `LIST_ITEM_HEIGHT = 40px` outer item slot (`0px` list gap, `40px` stride) with WinUI 3's
//!   `s_backplateMargin = (4, 2, 4, 2)` inset producing a `36px` visible hover/selected pill with
//!   `4px` visual gap between pills and `4px` `ControlCornerRadius`.
//! - Exact WinUI 3 `ListViewItem` fill states: resting transparent -> `SubtleFillColorSecondary`
//!   hover -> `SubtleFillColorTertiary` press; selected rows use `SubtleFillColorSecondary` at
//!   rest (`SubtleFillColorTertiary` hover / `SubtleFillColorSecondary` press); disabled rows
//!   render at `0.3` opacity (`ListViewItemDisabledThemeOpacity`).
//! - Single-selection left `SelectionIndicator`: `3×16px` (`1.5px` radius, scaling to
//!   `max(16, rowHeight - 40)` on tall rows) `AccentFillColorDefault` pill at `x = 0` inside the
//!   `4px`-inset backplate (`x = 4` outer), with `16,0,12,0` outer padding (`pl(12).pr(8)` inner).
//!   Select animates opacity `0 → 1` (`83ms` linear) + `scale_y` `0 → 1` (`167ms`
//!   `CURVE_CHEVRON_FLIP`), press squishes `scale_y` to `0.625` (`167ms`), honoring `reduce_motion()`.
//! - Multi-selection inline check box (`ListViewItemCheckMode="Inline"`): `20×20px` (`3px`
//!   `ListViewItemCheckBoxCornerRadius`), `10px` left pad inside the `4px` backplate (`14px`
//!   outer), `10px` gap to content, `1px` border unchecked / `0px` border checked, `16px`
//!   `SegoeGlyph::CheckMark`.
//! - Single-Tab-stop roving `focusable` (`TabNavigation="Once"`), `SingleSelectionFollowsFocus`
//!   on `Up`/`Down`/`Home`/`End` (focus-only when `Ctrl` held or in Multi-select + `Space`/`Enter`
//!   activation), [`focus_ring`], and UIA `List` / `Option` roles.

use crate::{
    icons::{IconSource, paint_icon},
    primitives::{
        segoe_glyphs::{SegoeGlyph, paint_segoe_glyph},
        surface::focus_ring,
    },
    tokens::{
        CHECKBOX_SIZE, CONTROL_CORNER_RADIUS, CURVE_CHEVRON_FLIP, CURVE_LINEAR, DURATION_FAST_MS,
        DURATION_FASTER_MS, FAST_OUT_SLOW_IN, FluentColors, LIST_ITEM_HEIGHT, NAV_INDICATOR_HEIGHT,
        NAV_INDICATOR_WIDTH, SPACE_S, STROKE_THIN, TYPE_BODY, TYPE_CAPTION, bezier_easing,
    },
};
use nsh_core::{
    AccessibilityRole, AccessibilityState, Checked, MouseEvent, PressEvent, TransformKind,
    element::{AdaptiveColor, FontWeight, canvas, color as resolve_color},
    geometry::{Bounds, Points, px},
    keymap::When,
    prelude::*,
};
use std::rc::Rc;

const LIST_ITEM_GAP: f32 = 0.0; // 40px stride via 2px top + 2px bottom backplate margin (4px gap)
const LIST_ITEM_BACKPLATE_MARGIN_X: f32 = 4.0; // s_backplateMargin.left / right
const LIST_ITEM_BACKPLATE_MARGIN_Y: f32 = 2.0; // s_backplateMargin.top / bottom
const LIST_ITEM_BACKPLATE_MIN_HEIGHT: f32 = LIST_ITEM_HEIGHT - 2.0 * LIST_ITEM_BACKPLATE_MARGIN_Y; // 36px
const LIST_ITEM_SINGLE_PAD_LEFT: f32 = 12.0; // 4px backplate + 12px = 16px outer
const LIST_ITEM_SINGLE_PAD_RIGHT: f32 = 8.0; // 4px backplate + 8px = 12px outer
const LIST_ITEM_MULTI_PAD_LEFT: f32 = 10.0; // 4px backplate + 10px = 14px outer
const LIST_ITEM_MULTI_PAD_RIGHT: f32 = 8.0; // 4px backplate + 8px = 12px outer
const LIST_ITEM_MULTI_CONTENT_GAP: f32 = 10.0; // 14px + 20px checkbox + 10px = 44px content offset
const LIST_ITEM_PAD_Y: f32 = 6.0;
const LIST_ITEM_ICON_SIZE: f32 = 16.0;
const LIST_ITEM_CONTENT_GAP: f32 = 12.0;
const LIST_ITEM_CHECKBOX_RADIUS: f32 = 3.0; // ListViewItemCheckBoxCornerRadius
const LIST_ITEM_INDICATOR_RADIUS: f32 = 1.5; // ListViewItemSelectionIndicatorCornerRadius
const LIST_ITEM_INDICATOR_PRESS_SCALE_Y: f32 = 0.625; // 16px -> 10px press shrink
const LIST_ITEM_CHECK_GLYPH_SIZE: f32 = 16.0; // s_checkMarkGlyphFontSize = 16.0f
const LIST_ITEM_DISABLED_OPACITY: f32 = 0.3; // ListViewItemDisabledThemeOpacity = 0.3

/// Data specification for an item rendered by [`list_view`] or [`list_view_multi`].
#[derive(Clone, Debug, PartialEq)]
pub struct ListViewItemSpec<T: Clone + PartialEq + 'static> {
    pub value: T,
    pub title: SharedString,
    pub subtitle: Option<SharedString>,
    pub icon: Option<IconSource>,
    pub trailing: Option<SharedString>,
    pub disabled: bool,
}

impl<T: Clone + PartialEq + 'static> ListViewItemSpec<T> {
    /// Creates a minimal enabled list item with a title and no icon, subtitle, or trailing text.
    pub fn new(value: T, title: impl Into<SharedString>) -> Self {
        Self {
            value,
            title: title.into(),
            subtitle: None,
            icon: None,
            trailing: None,
            disabled: false,
        }
    }
}

/// Computes the WinUI 3 `SelectionIndicator` height for a row of height `row_height`
/// (`max(16.0, row_height - 40.0)` per `ListViewBaseItemChrome.cpp`).
#[inline]
fn selection_indicator_height(row_height: f32) -> f32 {
    NAV_INDICATOR_HEIGHT.max(row_height - LIST_ITEM_HEIGHT)
}

/// Finds the first enabled index in `enabled`.
fn first_enabled_index(enabled: &[bool]) -> Option<usize> {
    enabled.iter().position(|&ok| ok)
}

/// Finds the last enabled index in `enabled`.
fn last_enabled_index(enabled: &[bool]) -> Option<usize> {
    enabled.iter().rposition(|&ok| ok)
}

/// Finds the previous enabled index strictly before `current` (clamping at the first enabled item).
fn prev_enabled_index(enabled: &[bool], current: usize) -> Option<usize> {
    if current > 0
        && let Some(prev) = enabled[..current].iter().rposition(|&ok| ok)
    {
        return Some(prev);
    }
    first_enabled_index(enabled)
}

/// Finds the next enabled index strictly after `current` (clamping at the last enabled item).
fn next_enabled_index(enabled: &[bool], current: usize) -> Option<usize> {
    if current + 1 < enabled.len()
        && let Some(rel) = enabled[current + 1..].iter().position(|&ok| ok)
    {
        return Some(current + 1 + rel);
    }
    last_enabled_index(enabled)
}

/// Resolves the single roving Tab-stop index (`TabNavigation="Once"`).
///
/// While an enabled item holds focus it stays the stop; otherwise Single-select prefers the
/// currently selected enabled item (falling back to last focused / first enabled), while
/// Multi-select prefers the last focused enabled item (falling back to first selected / enabled).
fn roving_stop_index(
    enabled: &[bool],
    mode: SelectionMode,
    focused_idx: Option<usize>,
    selected_idx: Option<usize>,
    last_focused_idx: Option<usize>,
) -> Option<usize> {
    let is_enabled = |idx: usize| enabled.get(idx).copied().unwrap_or(false);
    if let Some(i) = focused_idx
        && is_enabled(i)
    {
        return Some(i);
    }
    let candidates = match mode {
        SelectionMode::Single => [selected_idx, last_focused_idx],
        SelectionMode::Multi => [last_focused_idx, selected_idx],
    };
    for cand in candidates.into_iter().flatten() {
        if is_enabled(cand) {
            return Some(cand);
        }
    }
    first_enabled_index(enabled)
}

/// Renders a `16px`-tall leading [`IconSource`] matching `ListViewItem` foreground tokens.
fn leading_icon(source: IconSource, disabled: bool) -> impl IntoElement {
    let width = source.width_for_size(LIST_ITEM_ICON_SIZE);
    let painter = canvas(move || {
        let ink = resolve_color(if disabled {
            FluentColors::text_disabled()
        } else {
            FluentColors::text_primary()
        });
        paint_icon(source, LIST_ITEM_ICON_SIZE, ink)
    })
    .w(px(width))
    .h(px(LIST_ITEM_ICON_SIZE))
    .pointer_events(PointerEvents::None);

    view()
        .w(px(width))
        .h(px(LIST_ITEM_ICON_SIZE))
        .flex_shrink(0.0)
        .items_center()
        .justify_center()
        .child(painter)
}

/// Official WinUI 3 `ListViewItem` inline `20×20` multi-selection check indicator
/// (`ListViewItemCheckMode="Inline"`, `ListViewItemCheckBoxCornerRadius=3`, `0px` border when
/// checked, `16px` `SegoeGlyph::CheckMark`).
fn multi_check_indicator(
    checked: Rc<dyn Fn() -> bool>,
    hovered: Signal<bool>,
    pressed: Signal<bool>,
    disabled: bool,
) -> impl IntoElement {
    let (x1, y1, x2, y2) = FAST_OUT_SLOW_IN;
    let checked_bg = Rc::clone(&checked);
    let checked_border_w = Rc::clone(&checked);
    let checked_border_c = Rc::clone(&checked);
    let checked_glyph = Rc::clone(&checked);

    let check_glyph = canvas(move || {
        if !checked_glyph() {
            return nsh_core::element::Painter::new();
        }
        let ink = resolve_color(if disabled {
            FluentColors::text_on_accent_disabled()
        } else if pressed.get() {
            FluentColors::text_on_accent_secondary()
        } else {
            FluentColors::text_on_accent_primary()
        });
        paint_segoe_glyph(SegoeGlyph::CheckMark, LIST_ITEM_CHECK_GLYPH_SIZE, ink)
    })
    .size(px(LIST_ITEM_CHECK_GLYPH_SIZE))
    .pointer_events(PointerEvents::None);

    view()
        .size(px(CHECKBOX_SIZE))
        .flex_shrink(0.0)
        .rounded(px(LIST_ITEM_CHECKBOX_RADIUS))
        .items_center()
        .justify_center()
        .border(move || px(if checked_border_w() { 0.0 } else { STROKE_THIN }))
        .border_color(move || {
            if checked_border_c() {
                AdaptiveColor::TRANSPARENT
            } else if disabled {
                FluentColors::control_strong_stroke_disabled()
            } else {
                FluentColors::control_strong_stroke_default()
            }
        })
        .bg(move || {
            if checked_bg() {
                if disabled {
                    FluentColors::accent_disabled()
                } else if pressed.get() {
                    FluentColors::accent_tertiary()
                } else if hovered.get() {
                    FluentColors::accent_secondary()
                } else {
                    FluentColors::accent_default()
                }
            } else {
                FluentColors::control_alt_secondary()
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
        .pointer_events(PointerEvents::None)
        .child(check_glyph)
}

/// Official WinUI 3 `ListViewItem` single-selection `3×16` rounded left indicator pill at `x = 0`
/// inside the `4px`-inset backplate (`x = 4` outer), scaling to `max(16, row_height - 40)` on
/// tall rows, animating opacity (`83ms` linear) + `scale_y` `0 → 1` (`167ms` `CURVE_CHEVRON_FLIP`),
/// and squishing `scale_y` to `0.625` on press (`0ms` when `reduce_motion()`).
fn selection_indicator_pill(
    is_selected: Rc<dyn Fn() -> bool>,
    pressed: Signal<bool>,
    row_height: Signal<f32>,
    disabled: bool,
) -> impl IntoElement {
    let initial_selected = untracked(|| is_selected());
    let ind_opacity = animated_value(if initial_selected { 1.0_f32 } else { 0.0_f32 });
    let ind_scale_y = animated_value(if initial_selected { 1.0_f32 } else { 0.0_f32 });
    let last_state = stored((initial_selected, false));

    {
        let selected_vis = Rc::clone(&is_selected);
        effect(move || {
            let sel = selected_vis();
            let is_pressed = !disabled && pressed.get();
            let (prev_sel, prev_pressed) = last_state.get();
            if sel == prev_sel && is_pressed == prev_pressed {
                return;
            }
            last_state.replace((sel, is_pressed));

            let target_opacity = if sel { 1.0_f32 } else { 0.0_f32 };
            let target_scale_y = if !sel {
                0.0_f32
            } else if is_pressed {
                LIST_ITEM_INDICATOR_PRESS_SCALE_Y
            } else {
                1.0_f32
            };

            if reduce_motion() {
                ind_opacity.set(target_opacity);
                ind_scale_y.set(target_scale_y);
                return;
            }

            if sel != prev_sel {
                let _ = ind_opacity.timing(
                    target_opacity,
                    DURATION_FASTER_MS,
                    bezier_easing(CURVE_LINEAR),
                );
                if sel {
                    ind_scale_y.set(0.0);
                    let _ = ind_scale_y.timing(
                        target_scale_y,
                        DURATION_FAST_MS,
                        bezier_easing(CURVE_CHEVRON_FLIP),
                    );
                } else {
                    let _ = ind_scale_y.timing(
                        0.0,
                        DURATION_FASTER_MS,
                        bezier_easing(CURVE_CHEVRON_FLIP),
                    );
                }
            } else if sel && is_pressed != prev_pressed {
                let _ = ind_scale_y.timing(
                    target_scale_y,
                    DURATION_FAST_MS,
                    bezier_easing(FAST_OUT_SLOW_IN),
                );
            }
        });
    }

    view()
        .absolute()
        .left(px(0.0))
        .top(px(0.0))
        .bottom(px(0.0))
        .justify_center()
        .pointer_events(PointerEvents::None)
        .child(
            view()
                .w(px(NAV_INDICATOR_WIDTH))
                .h(move || px(selection_indicator_height(row_height.get())))
                .rounded(px(LIST_ITEM_INDICATOR_RADIUS))
                .origin_center()
                .bg(move || {
                    if disabled {
                        FluentColors::accent_disabled()
                    } else {
                        FluentColors::accent_default()
                    }
                })
                .bind_opacity(&ind_opacity)
                .bind_transform(TransformKind::ScaleY, &ind_scale_y),
        )
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SelectionMode {
    Single,
    Multi,
}

fn list_view_inner<T: Clone + PartialEq + 'static>(
    items: Vec<ListViewItemSpec<T>>,
    mode: SelectionMode,
    is_selected_fn: Rc<dyn Fn(&T) -> bool>,
    on_activate: Rc<dyn Fn(T)>,
) -> impl IntoElement {
    let (x1, y1, x2, y2) = FAST_OUT_SLOW_IN;
    let focused_idx: Signal<Option<usize>> = signal(None);
    let last_focused_idx: Signal<Option<usize>> = signal(None);

    let enabled_flags: Rc<Vec<bool>> = Rc::new(items.iter().map(|i| !i.disabled).collect());
    let values: Rc<Vec<T>> = Rc::new(items.iter().map(|i| i.value.clone()).collect());
    let item_refs: Rc<Vec<ElementRef>> = Rc::new((0..items.len()).map(|_| element_ref()).collect());

    let tab_stop_idx = {
        let enabled_flags = Rc::clone(&enabled_flags);
        let values = Rc::clone(&values);
        let is_selected_fn = Rc::clone(&is_selected_fn);
        computed(move || {
            let selected_idx = values
                .iter()
                .enumerate()
                .find(|(i, v)| enabled_flags[*i] && is_selected_fn(v))
                .map(|(i, _)| i);
            roving_stop_index(
                &enabled_flags,
                mode,
                focused_idx.get(),
                selected_idx,
                last_focused_idx.get(),
            )
        })
    };

    // Keyboard navigation while any list item holds focus:
    // - Up / Down / Home / End: move focus AND immediately activate in Single mode
    //   (`SingleSelectionFollowsFocus = true`); Multi mode moves focus only.
    // - Ctrl+Up / Ctrl+Down / Ctrl+Home / Ctrl+End: focus-only movement in both modes.
    // - Space / Enter: activate / toggle focused item.
    {
        let enabled_flags = Rc::clone(&enabled_flags);
        let values = Rc::clone(&values);
        let item_refs = Rc::clone(&item_refs);
        let on_activate = Rc::clone(&on_activate);
        effect(move || {
            if focused_idx.get().is_none() {
                return;
            }
            let nav_opts = KeyOptions {
                when: When::Always,
                repeat: true,
                for_focus: true,
                ..Default::default()
            };
            let single_opts = KeyOptions {
                when: When::Always,
                repeat: false,
                for_focus: true,
                ..Default::default()
            };

            let move_focus: Rc<dyn Fn(usize, bool)> = {
                let refs = Rc::clone(&item_refs);
                let vals = Rc::clone(&values);
                let activate = Rc::clone(&on_activate);
                Rc::new(move |next: usize, follow_selection: bool| {
                    focused_idx.set(Some(next));
                    last_focused_idx.set(Some(next));
                    refs[next].focus();
                    if follow_selection && mode == SelectionMode::Single {
                        activate(vals[next].clone());
                    }
                })
            };

            for (key, follow) in [("up", true), ("ctrl+up", false)] {
                let flags = Rc::clone(&enabled_flags);
                let move_fn = Rc::clone(&move_focus);
                on_key_with(key, nav_opts, move |_| {
                    if let Some(cur) = focused_idx.get_untracked()
                        && let Some(next) = prev_enabled_index(&flags, cur)
                    {
                        move_fn(next, follow);
                    }
                });
            }
            for (key, follow) in [("down", true), ("ctrl+down", false)] {
                let flags = Rc::clone(&enabled_flags);
                let move_fn = Rc::clone(&move_focus);
                on_key_with(key, nav_opts, move |_| {
                    if let Some(cur) = focused_idx.get_untracked()
                        && let Some(next) = next_enabled_index(&flags, cur)
                    {
                        move_fn(next, follow);
                    }
                });
            }
            for (key, follow) in [("home", true), ("ctrl+home", false)] {
                let flags = Rc::clone(&enabled_flags);
                let move_fn = Rc::clone(&move_focus);
                on_key_with(key, single_opts, move |_| {
                    if let Some(first) = first_enabled_index(&flags) {
                        move_fn(first, follow);
                    }
                });
            }
            for (key, follow) in [("end", true), ("ctrl+end", false)] {
                let flags = Rc::clone(&enabled_flags);
                let move_fn = Rc::clone(&move_focus);
                on_key_with(key, single_opts, move |_| {
                    if let Some(last) = last_enabled_index(&flags) {
                        move_fn(last, follow);
                    }
                });
            }
            for key in ["enter", "space"] {
                let flags = Rc::clone(&enabled_flags);
                let vals = Rc::clone(&values);
                let activate = Rc::clone(&on_activate);
                on_key_with(key, single_opts, move |_| {
                    if let Some(cur) = focused_idx.get_untracked()
                        && flags.get(cur).copied().unwrap_or(false)
                        && let Some(val) = vals.get(cur)
                    {
                        activate(val.clone());
                    }
                });
            }
        });
    }

    let mut list = view()
        .w_full()
        .flex_col()
        .gap(px(LIST_ITEM_GAP))
        .role(AccessibilityRole::List);

    for (idx, item) in items.into_iter().enumerate() {
        let disabled = item.disabled;
        let item_ref = item_refs[idx];
        let hovered = signal(false);
        let pressed = signal(false);
        let row_height = signal(LIST_ITEM_HEIGHT);

        let val_for_sel = item.value.clone();
        let sel_fn = Rc::clone(&is_selected_fn);
        let is_selected: Rc<dyn Fn() -> bool> = Rc::new(move || sel_fn(&val_for_sel));

        let val_for_press = item.value.clone();
        let activate_press = Rc::clone(&on_activate);

        let sel_bg = Rc::clone(&is_selected);
        let sel_a11y = Rc::clone(&is_selected);

        let a11y_label = item.title.clone();
        let mut text_col = view()
            .flex_1()
            .min_w(px(0.0))
            .flex_col()
            .justify_center()
            .child(
                text(item.title)
                    .text_size(px(TYPE_BODY))
                    .font_weight(FontWeight::NORMAL)
                    .text_color(if disabled {
                        FluentColors::text_disabled()
                    } else {
                        FluentColors::text_primary()
                    }),
            );

        if let Some(subtitle) = item.subtitle {
            text_col = text_col.child(
                text(subtitle)
                    .text_size(px(TYPE_CAPTION))
                    .font_weight(FontWeight::NORMAL)
                    .text_color(if disabled {
                        FluentColors::text_disabled()
                    } else {
                        FluentColors::text_secondary()
                    }),
            );
        }

        let (pad_left, pad_right, content_gap) = match mode {
            SelectionMode::Single => (
                LIST_ITEM_SINGLE_PAD_LEFT,
                LIST_ITEM_SINGLE_PAD_RIGHT,
                LIST_ITEM_CONTENT_GAP,
            ),
            SelectionMode::Multi => (
                LIST_ITEM_MULTI_PAD_LEFT,
                LIST_ITEM_MULTI_PAD_RIGHT,
                LIST_ITEM_MULTI_CONTENT_GAP,
            ),
        };

        let mut backplate = view()
            .relative()
            .w_full()
            .flex_1()
            .min_h(px(LIST_ITEM_BACKPLATE_MIN_HEIGHT))
            .pl(px(pad_left))
            .pr(px(pad_right))
            .py(px(LIST_ITEM_PAD_Y))
            .rounded(px(CONTROL_CORNER_RADIUS))
            .flex_row()
            .items_center()
            .gap(px(content_gap))
            .bg(move || {
                let selected = sel_bg();
                if disabled {
                    if selected {
                        FluentColors::subtle_secondary()
                    } else {
                        FluentColors::subtle_transparent()
                    }
                } else if selected {
                    if pressed.get() {
                        FluentColors::subtle_secondary()
                    } else if hovered.get() {
                        FluentColors::subtle_tertiary()
                    } else {
                        FluentColors::subtle_secondary()
                    }
                } else if pressed.get() {
                    FluentColors::subtle_tertiary()
                } else if hovered.get() {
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
            .ease_bezier(x1, y1, x2, y2);

        match mode {
            SelectionMode::Single => {
                backplate = backplate.child(selection_indicator_pill(
                    Rc::clone(&is_selected),
                    pressed,
                    row_height,
                    disabled,
                ));
            }
            SelectionMode::Multi => {
                backplate = backplate.child(multi_check_indicator(
                    Rc::clone(&is_selected),
                    hovered,
                    pressed,
                    disabled,
                ));
            }
        }

        if let Some(icon_src) = item.icon {
            backplate = backplate.child(leading_icon(icon_src, disabled));
        }

        backplate = backplate.child(text_col);

        if let Some(trailing) = item.trailing {
            backplate = backplate.child(
                text(trailing)
                    .text_size(px(TYPE_CAPTION))
                    .font_weight(FontWeight::NORMAL)
                    .text_color(if disabled {
                        FluentColors::text_disabled()
                    } else {
                        FluentColors::text_secondary()
                    })
                    .flex_shrink(0.0)
                    .ml(px(SPACE_S)),
            );
        }

        let row = view()
            .element_ref(&item_ref)
            .w_full()
            .min_h(px(LIST_ITEM_HEIGHT))
            .px(px(LIST_ITEM_BACKPLATE_MARGIN_X))
            .py(px(LIST_ITEM_BACKPLATE_MARGIN_Y))
            .flex_col()
            .rounded(px(CONTROL_CORNER_RADIUS))
            .opacity(if disabled {
                LIST_ITEM_DISABLED_OPACITY
            } else {
                1.0
            })
            .focusable(move || !disabled && tab_stop_idx.get() == Some(idx))
            .disabled(disabled)
            .role(AccessibilityRole::Option)
            .label(a11y_label)
            .accessibility_state(move || {
                let selected = sel_a11y();
                AccessibilityState {
                    disabled,
                    selected,
                    checked: (mode == SelectionMode::Multi).then_some(if selected {
                        Checked::True
                    } else {
                        Checked::False
                    }),
                    ..Default::default()
                }
            })
            .focus_visible(focus_ring)
            .on_layout(move |b: &Bounds<Points>| {
                let h = b.size.height.0;
                if h > 1.0 && (row_height.get_untracked() - h).abs() > 0.5 {
                    row_height.set(h);
                }
            })
            .on_mouse_enter(move |_: &MouseEvent| {
                if !disabled {
                    hovered.set(true);
                }
            })
            .on_mouse_leave(move |_: &MouseEvent| {
                hovered.set(false);
                pressed.set(false);
            })
            .on_press_down(move |_: &PressEvent| {
                if !disabled {
                    pressed.set(true);
                }
            })
            .on_press_up(move |_: &PressEvent| pressed.set(false))
            .on_focus(move || {
                focused_idx.set(Some(idx));
                last_focused_idx.set(Some(idx));
            })
            .on_blur(move || {
                if focused_idx.get_untracked() == Some(idx) {
                    focused_idx.set(None);
                }
            })
            .on_press(move || {
                if !disabled {
                    focused_idx.set(Some(idx));
                    last_focused_idx.set(Some(idx));
                    item_ref.focus();
                    activate_press(val_for_press.clone());
                }
            })
            .child(backplate);

        list = list.child(row);
    }

    list
}

/// Official WinUI 3 single-selection `ListView` (`ListViewItem_themeresources.xaml`) with a
/// `3×16px` left accent `SelectionIndicator` pill and full keyboard navigation.
pub fn list_view<T: Clone + PartialEq + 'static>(
    items: Vec<ListViewItemSpec<T>>,
    selected: impl Fn() -> Option<T> + 'static,
    on_select: impl Fn(T) + 'static,
) -> impl IntoElement {
    let selected_fn: Rc<dyn Fn() -> Option<T>> = Rc::new(selected);
    let is_selected: Rc<dyn Fn(&T) -> bool> =
        Rc::new(move |val: &T| selected_fn().as_ref() == Some(val));
    let on_activate: Rc<dyn Fn(T)> = Rc::new(on_select);
    list_view_inner(items, SelectionMode::Single, is_selected, on_activate)
}

/// Official WinUI 3 multi-selection `ListView` (`ListViewItemCheckMode="Inline"`) with a
/// `20×20px` inline check box (`SegoeGlyph::CheckMark`), `accent_default` /
/// `control_strong_stroke_default`, and full keyboard navigation.
pub fn list_view_multi<T: Clone + PartialEq + 'static>(
    items: Vec<ListViewItemSpec<T>>,
    is_selected: impl Fn(&T) -> bool + 'static,
    on_toggle: impl Fn(T, bool) + 'static,
) -> impl IntoElement {
    let is_selected_fn: Rc<dyn Fn(&T) -> bool> = Rc::new(is_selected);
    let is_selected_for_toggle = Rc::clone(&is_selected_fn);
    let on_toggle_fn: Rc<dyn Fn(T, bool)> = Rc::new(on_toggle);
    let on_activate: Rc<dyn Fn(T)> = Rc::new(move |val: T| {
        let next = !untracked(|| is_selected_for_toggle(&val));
        on_toggle_fn(val, next);
    });
    list_view_inner(items, SelectionMode::Multi, is_selected_fn, on_activate)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn list_view_geometry_matches_winui3_xaml() {
        assert_eq!(LIST_ITEM_HEIGHT, 40.0);
        assert_eq!(LIST_ITEM_GAP, 0.0);
        assert_eq!(LIST_ITEM_BACKPLATE_MARGIN_X, 4.0);
        assert_eq!(LIST_ITEM_BACKPLATE_MARGIN_Y, 2.0);
        assert_eq!(LIST_ITEM_BACKPLATE_MIN_HEIGHT, 36.0);
        assert_eq!(
            LIST_ITEM_BACKPLATE_MARGIN_X + LIST_ITEM_SINGLE_PAD_LEFT,
            16.0
        );
        assert_eq!(
            LIST_ITEM_BACKPLATE_MARGIN_X + LIST_ITEM_SINGLE_PAD_RIGHT,
            12.0
        );
        assert_eq!(
            LIST_ITEM_BACKPLATE_MARGIN_X + LIST_ITEM_MULTI_PAD_LEFT,
            14.0
        );
        assert_eq!(LIST_ITEM_MULTI_CONTENT_GAP, 10.0);
        assert_eq!(CONTROL_CORNER_RADIUS, 4.0);
        assert_eq!(LIST_ITEM_ICON_SIZE, 16.0);
        assert_eq!(NAV_INDICATOR_WIDTH, 3.0);
        assert_eq!(NAV_INDICATOR_HEIGHT, 16.0);
        assert_eq!(LIST_ITEM_INDICATOR_RADIUS, 1.5);
        assert_eq!(LIST_ITEM_INDICATOR_PRESS_SCALE_Y, 0.625);
        assert_eq!(CHECKBOX_SIZE, 20.0);
        assert_eq!(LIST_ITEM_CHECKBOX_RADIUS, 3.0);
        assert_eq!(LIST_ITEM_CHECK_GLYPH_SIZE, 16.0);
        assert_eq!(LIST_ITEM_DISABLED_OPACITY, 0.3);
        assert_eq!(CURVE_CHEVRON_FLIP, (0.167, 0.167, 0.0, 1.0));
        assert_eq!(SegoeGlyph::CheckMark.codepoint(), '\u{E73E}');
        assert!(!SegoeGlyph::CheckMark.path().is_empty());
    }

    #[test]
    fn selection_indicator_scales_for_tall_rows() {
        assert_eq!(selection_indicator_height(40.0), 16.0);
        assert_eq!(selection_indicator_height(52.0), 16.0);
        assert_eq!(selection_indicator_height(56.0), 16.0);
        assert_eq!(selection_indicator_height(64.0), 24.0);
        assert_eq!(selection_indicator_height(80.0), 40.0);
    }

    #[test]
    fn roving_tab_stop_follows_winui3_once_navigation() {
        let flags = [false, true, true, false, true];
        assert_eq!(
            roving_stop_index(&flags, SelectionMode::Single, None, Some(2), Some(1)),
            Some(2)
        );
        assert_eq!(
            roving_stop_index(&flags, SelectionMode::Single, Some(4), Some(2), Some(1)),
            Some(4)
        );
        assert_eq!(
            roving_stop_index(&flags, SelectionMode::Single, None, Some(3), None),
            Some(1)
        );
        assert_eq!(
            roving_stop_index(&flags, SelectionMode::Multi, None, Some(2), Some(4)),
            Some(4)
        );
        assert_eq!(
            roving_stop_index(&flags, SelectionMode::Multi, None, Some(2), None),
            Some(2)
        );
        assert_eq!(
            roving_stop_index(&[false, false], SelectionMode::Single, None, None, None),
            None
        );
    }

    #[test]
    fn keyboard_navigation_skips_disabled_items() {
        let flags = [false, true, false, true, true, false];
        assert_eq!(first_enabled_index(&flags), Some(1));
        assert_eq!(last_enabled_index(&flags), Some(4));
        assert_eq!(next_enabled_index(&flags, 1), Some(3));
        assert_eq!(next_enabled_index(&flags, 3), Some(4));
        assert_eq!(next_enabled_index(&flags, 4), Some(4));
        assert_eq!(prev_enabled_index(&flags, 4), Some(3));
        assert_eq!(prev_enabled_index(&flags, 3), Some(1));
        assert_eq!(prev_enabled_index(&flags, 1), Some(1));

        let all_disabled = [false, false];
        assert_eq!(first_enabled_index(&all_disabled), None);
        assert_eq!(last_enabled_index(&all_disabled), None);
        assert_eq!(next_enabled_index(&all_disabled, 0), None);
        assert_eq!(prev_enabled_index(&all_disabled, 1), None);
    }

    #[test]
    fn list_view_item_spec_constructor_sets_defaults() {
        let spec = ListViewItemSpec::new(42u32, "Display 1");
        assert_eq!(spec.value, 42);
        assert_eq!(spec.title.as_ref(), "Display 1");
        assert!(spec.subtitle.is_none());
        assert!(spec.icon.is_none());
        assert!(spec.trailing.is_none());
        assert!(!spec.disabled);
    }
}
