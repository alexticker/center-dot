//! Official Microsoft WinUI 3 `PipsPager` (`PipsPager.xaml`, `PipsPager_themeresources.xaml`,
//! and `PipsPager.cpp`).
//!
//! Fidelity guarantees:
//! - Horizontal row (`items_center`, `0px` gap per `PipsPager.xaml:82`) with optional `24×24px`
//!   transparent previous (`◀` [`SegoeGlyph::CaretLeftSolid8`]) and next (`▶`
//!   [`SegoeGlyph::CaretRightSolid8`]) navigation buttons (`8px` glyph mirrored in RTL per
//!   `MirroredWhenRightToLeft="True"`, `ControlStrongFillColorDefault` resting /
//!   `TextFillColorSecondary` hover & press, `0.875` press scale per
//!   `PipsPagerNavigationButtonScalePressed`, hidden with `PointerEvents::None` at the first/last
//!   page while preserving centered horizontal alignment -> exact `108×24 DIP` with 5 visible pips
//!   and `18 DIP` last-pip-center to next-caret-center).
//! - Sliding viewport of at most `max_visible_pips` (`5` default when `0`) circular pip buttons
//!   (`12×24px` hit target per `PipsPagerHorizontalOrientationButtonWidth=12` /
//!   `Height=24`, `0px` gap -> `12px` pitch):
//!   - Smooth horizontal GPU `translate_x` window scroll (`DURATION_FAST_MS = 167ms`,
//!     `FAST_OUT_SLOW_IN`, `0ms` under `reduce_motion()`) inside an `overflow_hidden()` viewport
//!     matching `PipsPager.cpp:240-252` (`ScrollToCenterOfViewport` with `AnimationDesired(true)`).
//!   - Exact WinUI 3 `PipsPager_themeresources.xaml` (lines 15–18 & 45–48) brushes:
//!     - Resting normal & selected pip: `ControlStrongFillColorDefault`
//!       (`PipsPagerSelectionIndicatorForeground` / `PipsPagerSelectionIndicatorForegroundSelected`).
//!     - Hover & pressed pip: `TextFillColorSecondary`
//!       (`PipsPagerSelectionIndicatorForegroundPointerOver` / `Pressed`).
//!   - Smooth GPU pip diameter scaling (`4px` unselected / pressed <-> `6px` selected / hovered)
//!     over `167ms` (`DURATION_FAST_MS`, `ControlFastOutSlowIn` `(0, 0, 0, 1)`), snapping
//!     instantly (`0ms`) when `reduce_motion()` is active.
//! - Keyboard navigation (`Left`/`Right`/`Home`/`End`), WinUI 3 [`focus_ring`], and UIA
//!   `Navigation` role with live `Page X of Y` container value and per-pip accessible labels.

use crate::{
    primitives::{
        segoe_glyphs::{SegoeGlyph, paint_segoe_glyph},
        surface::focus_ring,
    },
    tokens::{
        CONTROL_CORNER_RADIUS, DURATION_FAST_MS, DURATION_FASTER_MS, FAST_OUT_SLOW_IN,
        FluentColors, SPACE_NONE, bezier_easing,
    },
};
use nsh_core::{
    AccessibilityActionDef, AccessibilityCurrent, AccessibilityRole, AccessibilityState,
    AccessibilityValue, MouseEvent, PressEvent,
    element::{AdaptiveColor, canvas, color as resolve_color, layout_rtl},
    geometry::{Axis, px},
    keymap::When,
    prelude::*,
};
use std::{ops::Range, rc::Rc};

const DEFAULT_MAX_VISIBLE_PIPS: usize = 5;
/// Maximum `page_count` for mounting the full GPU-scrollable pip track (`PipsPager.cpp:240-252`);
/// larger counts fall back cleanly to fixed sliding slots without unbounded element allocation.
const MAX_ANIMATED_TRACK_PIPS: usize = 256;
/// WinUI 3 `PipsPager.xaml:82` (`StackPanel` spacing `0`).
const PIPS_ROW_GAP: f32 = SPACE_NONE;
const PIP_STRIP_GAP: f32 = 0.0; // 12px hit target + 0px gap = 12px pitch
/// WinUI 3 `PipsPagerNavigationButtonWidth = 24`, `Height = 24` (`PipsPager_themeresources.xaml`).
const NAV_BUTTON_SIZE: f32 = 24.0;
const NAV_GLYPH_SIZE: f32 = 8.0; // `PipsPagerNavigationButtonFontSize = 8`
const NAV_PRESS_SCALE: f32 = 0.875; // `PipsPagerNavigationButtonScalePressed = 0.875`
/// WinUI 3 `PipsPagerHorizontalOrientationButtonWidth = 12`, `Height = 24`.
const PIP_HIT_WIDTH: f32 = 12.0;
const PIP_HIT_HEIGHT: f32 = 24.0;
const PIP_SELECTED_SIZE: f32 = 6.0; // `PipsPagerSelectedGlyphFontSize = 6`
const PIP_NORMAL_SIZE: f32 = 4.0; // `PipsPagerNormalGlyphFontSize = 4`

/// Resolves `max_visible_pips`: `0` defaults to `5`.
#[inline]
pub(crate) fn resolve_max_visible_pips(max_visible_pips: usize) -> usize {
    if max_visible_pips == 0 {
        DEFAULT_MAX_VISIBLE_PIPS
    } else {
        max_visible_pips
    }
}

/// Clamps `selected_page` into the valid `0..page_count` range (returning `0` when empty).
#[inline]
pub(crate) fn clamp_page(page_count: usize, selected_page: usize) -> usize {
    if page_count == 0 {
        0
    } else {
        selected_page.min(page_count - 1)
    }
}

/// Computes the visible sliding window `start..end` of page indices centered around `selected_page`.
pub(crate) fn visible_pip_window(
    page_count: usize,
    selected_page: usize,
    max_visible_pips: usize,
) -> Range<usize> {
    if page_count == 0 {
        return 0..0;
    }
    let max_visible = resolve_max_visible_pips(max_visible_pips);
    let visible = max_visible.min(page_count);
    let selected = clamp_page(page_count, selected_page);
    let half = visible / 2;
    let start = selected.saturating_sub(half).min(page_count - visible);
    start..(start + visible)
}

/// Computes the rendered dot diameter (`6.0` or `4.0` px) matching WinUI 3 `PipsPager`.
///
/// - Selected or hovered pips expand to `6px`.
/// - All visible unselected pips render uniformly at `4px`.
#[inline]
pub(crate) fn pip_dot_diameter(is_selected: bool, is_hovered: bool) -> f32 {
    if is_selected || is_hovered {
        PIP_SELECTED_SIZE
    } else {
        PIP_NORMAL_SIZE
    }
}

/// Computes the rendered dot diameter across resting, hover, and pressed states matching
/// WinUI 3 `PipsPager_themeresources.xaml` (`Pressed` shrinks back to `4px`).
#[inline]
pub(crate) fn pip_dot_diameter_for_state(
    is_selected: bool,
    is_hovered: bool,
    is_pressed: bool,
) -> f32 {
    if is_pressed {
        PIP_NORMAL_SIZE
    } else {
        pip_dot_diameter(is_selected, is_hovered)
    }
}

/// Formats the accessible label for 0-based `page_idx` out of `page_count` pages.
#[inline]
pub(crate) fn format_page_label(page_idx: usize, page_count: usize) -> SharedString {
    if page_count == 0 {
        SharedString::new_static("Pages")
    } else {
        let page = clamp_page(page_count, page_idx) + 1;
        SharedString::from(format!("Page {page} of {page_count}"))
    }
}

/// Returns `true` when the previous-page navigation button should be collapsed/hidden.
#[inline]
pub(crate) fn prev_nav_hidden(page_count: usize, selected_page: usize) -> bool {
    page_count <= 1 || clamp_page(page_count, selected_page) == 0
}

/// Returns `true` when the next-page navigation button should be collapsed/hidden.
#[inline]
pub(crate) fn next_nav_hidden(page_count: usize, selected_page: usize) -> bool {
    page_count <= 1 || clamp_page(page_count, selected_page) + 1 >= page_count
}

/// Resolves WinUI 3 `PipsPagerSelectionIndicatorForeground*` (`PipsPager_themeresources.xaml`).
#[inline]
pub(crate) fn pip_foreground(hovered: bool, pressed: bool) -> AdaptiveColor {
    if hovered || pressed {
        FluentColors::text_secondary()
    } else {
        FluentColors::control_strong()
    }
}

/// Computes the horizontal GPU `translate_x` offset (in DIPs) that aligns `window_start` to the
/// leading edge of the pip viewport (negative in LTR, positive in RTL, `+0.0` at start `0`).
#[inline]
pub(crate) fn pip_track_translate_x(window_start: usize, mirrored: bool) -> f32 {
    if window_start == 0 {
        return 0.0;
    }
    let offset = window_start as f32 * PIP_HIT_WIDTH;
    if mirrored { offset } else { -offset }
}

/// Computes the exact horizontal viewport width (`visible_slots * 12.0` DIP) of the pip strip.
#[inline]
pub(crate) fn pip_viewport_width(page_count: usize, max_visible_pips: usize) -> f32 {
    let visible = resolve_max_visible_pips(max_visible_pips).min(page_count);
    visible as f32 * PIP_HIT_WIDTH
}

/// Computes the total width of the `PipsPager` (`24 + visible * 12 + 24 = 108` DIP with nav
/// buttons and 5 visible pips).
#[cfg(test)]
#[inline]
fn pips_pager_total_width(
    page_count: usize,
    max_visible_pips: usize,
    show_nav_buttons: bool,
) -> f32 {
    let nav_w = if show_nav_buttons {
        NAV_BUTTON_SIZE * 2.0 + PIPS_ROW_GAP * 2.0
    } else {
        0.0
    };
    nav_w + pip_viewport_width(page_count, max_visible_pips)
}

/// Renders a transparent `24×24` WinUI 3 `PipsPager` previous/next caret button inside its
/// reserved `24×24` column slot, collapsing/hiding completely with `PointerEvents::None` when
/// `hidden_memo` is `true`.
fn nav_button(
    glyph: SegoeGlyph,
    mirrored_glyph: SegoeGlyph,
    a11y_label: &'static str,
    hidden_memo: Memo<bool>,
    mirrored: Memo<bool>,
    on_press: Rc<dyn Fn()>,
) -> impl IntoElement {
    let (x1, y1, x2, y2) = FAST_OUT_SLOW_IN;
    let hovered = signal(false);
    let pressed = signal(false);

    // Clear pointer states if the button hides underneath the cursor at a boundary page.
    effect(move || {
        if hidden_memo.get() {
            hovered.set(false);
            pressed.set(false);
        }
    });

    let glyph_view = view()
        .size(px(NAV_GLYPH_SIZE))
        .origin_center()
        .scale(1.0_f32)
        .pointer_events(PointerEvents::None)
        .transition_transform()
        .duration(move || {
            if reduce_motion() {
                0.0
            } else {
                DURATION_FASTER_MS
            }
        })
        .ease_bezier(x1, y1, x2, y2)
        .group_active(move |s| {
            s.scale(move || {
                if hidden_memo.get() {
                    1.0_f32
                } else {
                    NAV_PRESS_SCALE
                }
            })
        })
        .child(
            canvas(move || {
                let active_glyph = if mirrored.get() {
                    mirrored_glyph
                } else {
                    glyph
                };
                let ink = if !hidden_memo.get() && (hovered.get() || pressed.get()) {
                    FluentColors::text_secondary()
                } else {
                    FluentColors::control_strong()
                };
                paint_segoe_glyph(active_glyph, NAV_GLYPH_SIZE, resolve_color(ink))
            })
            .size(px(NAV_GLYPH_SIZE))
            .pointer_events(PointerEvents::None),
        );

    let btn = view()
        .group()
        .size(px(NAV_BUTTON_SIZE))
        .flex_shrink(0.0)
        .rounded(px(CONTROL_CORNER_RADIUS))
        .items_center()
        .justify_center()
        .bg(AdaptiveColor::TRANSPARENT)
        .pointer_events(move || {
            if hidden_memo.get() {
                PointerEvents::None
            } else {
                PointerEvents::Auto
            }
        })
        .cursor(move || {
            if hidden_memo.get() {
                Cursor::Default
            } else {
                Cursor::Pointer
            }
        })
        .disabled(move || hidden_memo.get())
        .focusable(move || !hidden_memo.get())
        .focus_visible(focus_ring)
        .accessible(move || !hidden_memo.get())
        .role(AccessibilityRole::Button)
        .label(a11y_label)
        .style_when(move || hidden_memo.get(), |s| s.hidden())
        .on_mouse_enter(move |_: &MouseEvent| {
            if !hidden_memo.get_untracked() {
                hovered.set(true);
            }
        })
        .on_mouse_leave(move |_: &MouseEvent| {
            hovered.set(false);
            pressed.set(false);
        })
        .on_press_down(move |_: &PressEvent| {
            if !hidden_memo.get_untracked() {
                pressed.set(true);
            }
        })
        .on_press_up(move |_: &PressEvent| pressed.set(false))
        .on_press(move || {
            if !hidden_memo.get_untracked() {
                on_press();
            }
        })
        .child(glyph_view);

    view()
        .size(px(NAV_BUTTON_SIZE))
        .flex_shrink(0.0)
        .pointer_events(move || {
            if hidden_memo.get() {
                PointerEvents::None
            } else {
                PointerEvents::Auto
            }
        })
        .child(btn)
}

/// Official WinUI 3 horizontal `PipsPager`.
///
/// Renders a sliding window of up to `max_visible_pips` (`5` default when `0`) circular pip
/// buttons (`12×24` hit boxes, `12px` pitch) with smooth GPU horizontal window-scroll animation
/// and `4px <-> 6px` dot scaling, optional `24×24` `◀`/`▶` navigation buttons (`0px` gap, hidden
/// with `PointerEvents::None` at boundary pages), `Left`/`Right`/`Home`/`End` keyboard
/// navigation, WinUI 3 [`focus_ring`], and UIA `Navigation` accessibility.
pub fn pips_pager(
    page_count: usize,
    selected_page: impl Fn() -> usize + 'static,
    max_visible_pips: usize,
    show_nav_buttons: bool,
    on_change: impl Fn(usize) + 'static,
) -> impl IntoElement {
    let (x1, y1, x2, y2) = FAST_OUT_SLOW_IN;
    let max_visible = resolve_max_visible_pips(max_visible_pips);
    let slot_count = max_visible.min(page_count);
    let viewport_width = pip_viewport_width(page_count, max_visible);
    let current = computed(move || clamp_page(page_count, selected_page()));
    let window = computed(move || visible_pip_window(page_count, current.get(), max_visible));
    let on_change: Rc<dyn Fn(usize)> = Rc::new(on_change);

    let strip_focused = signal(false);
    let root_ref = element_ref();
    let rtl_sig = root_ref.layout_rtl();
    let mirrored = computed(move || rtl_sig.get().unwrap_or_else(layout_rtl));

    let go_to_page: Rc<dyn Fn(usize)> = {
        let on_change = Rc::clone(&on_change);
        Rc::new(move |target: usize| {
            if page_count == 0 {
                return;
            }
            let clamped = clamp_page(page_count, target);
            if clamped != current.get_untracked() {
                on_change(clamped);
            }
        })
    };

    let go_prev: Rc<dyn Fn()> = {
        let go_to = Rc::clone(&go_to_page);
        Rc::new(move || {
            let cur = current.get_untracked();
            if cur > 0 {
                go_to(cur - 1);
            }
        })
    };

    let go_next: Rc<dyn Fn()> = {
        let go_to = Rc::clone(&go_to_page);
        Rc::new(move || {
            let cur = current.get_untracked();
            if cur + 1 < page_count {
                go_to(cur + 1);
            }
        })
    };

    // Keyboard navigation while the pip strip holds focus.
    if page_count > 1 {
        let prev = Rc::clone(&go_prev);
        let next = Rc::clone(&go_next);
        let go_to = Rc::clone(&go_to_page);
        effect(move || {
            if !strip_focused.get() {
                return;
            }
            let repeat_opts = KeyOptions {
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

            let prev_l = Rc::clone(&prev);
            let next_l = Rc::clone(&next);
            on_key_with("left", repeat_opts, move |_| {
                if mirrored.get_untracked() {
                    next_l();
                } else {
                    prev_l();
                }
            });

            let prev_r = Rc::clone(&prev);
            let next_r = Rc::clone(&next);
            on_key_with("right", repeat_opts, move |_| {
                if mirrored.get_untracked() {
                    prev_r();
                } else {
                    next_r();
                }
            });

            let go_home = Rc::clone(&go_to);
            on_key_with("home", single_opts, move |_| go_home(0));

            let go_end = Rc::clone(&go_to);
            on_key_with("end", single_opts, move |_| {
                go_end(page_count.saturating_sub(1));
            });
        });
    }

    let action = |name: &str| AccessibilityActionDef {
        name: name.into(),
        label: None,
    };
    let a11y_prev = Rc::clone(&go_prev);
    let a11y_next = Rc::clone(&go_next);

    let pips_viewport = if page_count <= MAX_ANIMATED_TRACK_PIPS {
        let initial_tx =
            pip_track_translate_x(window.get_untracked().start, mirrored.get_untracked());
        let track_tx = animated_value(initial_tx);
        let track_ease = bezier_easing(FAST_OUT_SLOW_IN);
        let last_tx = signal(initial_tx);

        effect(move || {
            let target = pip_track_translate_x(window.get().start, mirrored.get());
            let prev = last_tx.get_untracked();
            if (target - prev).abs() > 0.01 {
                last_tx.set(target);
                if reduce_motion() {
                    track_tx.set(target);
                } else {
                    let _ = track_tx.timing(target, DURATION_FAST_MS, track_ease);
                }
            }
        });

        let mut track = view()
            .flex_row()
            .items_center()
            .gap(px(PIP_STRIP_GAP))
            .w(px(page_count as f32 * PIP_HIT_WIDTH))
            .h(px(PIP_HIT_HEIGHT))
            .flex_shrink(0.0)
            .bind_translate_x(&track_tx);

        for page_idx in 0..page_count {
            let hovered = signal(false);
            let pressed = signal(false);
            let go_to = Rc::clone(&go_to_page);

            // Clear stale pointer state if a pip scrolls outside the visible viewport.
            effect(move || {
                if !window.get().contains(&page_idx) {
                    hovered.set(false);
                    pressed.set(false);
                }
            });

            let pip_dot = view()
                .size(px(PIP_SELECTED_SIZE))
                .rounded_full()
                .origin_center()
                .pointer_events(PointerEvents::None)
                .transition()
                .duration(move || {
                    if reduce_motion() {
                        0.0
                    } else {
                        DURATION_FAST_MS
                    }
                })
                .ease_bezier(x1, y1, x2, y2)
                .scale(move || {
                    let is_selected = current.get() == page_idx;
                    let diameter =
                        pip_dot_diameter_for_state(is_selected, hovered.get(), pressed.get());
                    diameter / PIP_SELECTED_SIZE
                })
                .bg(move || pip_foreground(hovered.get(), pressed.get()));

            let pip_button = view()
                .w(px(PIP_HIT_WIDTH))
                .h(px(PIP_HIT_HEIGHT))
                .flex_shrink(0.0)
                .items_center()
                .justify_center()
                .cursor_pointer()
                .focusable(false)
                .accessible(move || window.get().contains(&page_idx))
                .role(AccessibilityRole::Button)
                .label(format_page_label(page_idx, page_count))
                .accessibility_state(move || {
                    let is_selected = current.get() == page_idx;
                    AccessibilityState {
                        selected: is_selected,
                        current: is_selected.then_some(AccessibilityCurrent::Page),
                        ..Default::default()
                    }
                })
                .on_mouse_enter(move |_: &MouseEvent| hovered.set(true))
                .on_mouse_leave(move |_: &MouseEvent| {
                    hovered.set(false);
                    pressed.set(false);
                })
                .on_press_down(move |_: &PressEvent| pressed.set(true))
                .on_press_up(move |_: &PressEvent| pressed.set(false))
                .on_press(move || go_to(page_idx))
                .child(pip_dot);

            track = track.child(pip_button);
        }

        view()
            .flex_row()
            .items_center()
            .justify_start()
            .w(px(viewport_width))
            .h(px(PIP_HIT_HEIGHT))
            .overflow_hidden()
            .child(track)
    } else {
        // Fallback for very large `page_count > MAX_ANIMATED_TRACK_PIPS`: mount only the visible
        // window slots so arbitrarily large page counts remain O(max_visible) in memory.
        let render_slots = slot_count.min(MAX_ANIMATED_TRACK_PIPS);
        let mut track = view()
            .flex_row()
            .items_center()
            .gap(px(PIP_STRIP_GAP))
            .w(px(render_slots as f32 * PIP_HIT_WIDTH))
            .h(px(PIP_HIT_HEIGHT))
            .flex_shrink(0.0);

        for slot_idx in 0..render_slots {
            let hovered = signal(false);
            let pressed = signal(false);
            let go_to = Rc::clone(&go_to_page);

            let pip_dot = view()
                .size(px(PIP_SELECTED_SIZE))
                .rounded_full()
                .origin_center()
                .pointer_events(PointerEvents::None)
                .transition()
                .duration(move || {
                    if reduce_motion() {
                        0.0
                    } else {
                        DURATION_FAST_MS
                    }
                })
                .ease_bezier(x1, y1, x2, y2)
                .scale(move || {
                    let page_idx = window.get().start + slot_idx;
                    let is_selected = current.get() == page_idx;
                    let diameter =
                        pip_dot_diameter_for_state(is_selected, hovered.get(), pressed.get());
                    diameter / PIP_SELECTED_SIZE
                })
                .bg(move || pip_foreground(hovered.get(), pressed.get()));

            let pip_button = view()
                .w(px(PIP_HIT_WIDTH))
                .h(px(PIP_HIT_HEIGHT))
                .flex_shrink(0.0)
                .items_center()
                .justify_center()
                .cursor_pointer()
                .focusable(false)
                .role(AccessibilityRole::Button)
                .label(move || format_page_label(window.get().start + slot_idx, page_count))
                .accessibility_state(move || {
                    let is_selected = current.get() == window.get().start + slot_idx;
                    AccessibilityState {
                        selected: is_selected,
                        current: is_selected.then_some(AccessibilityCurrent::Page),
                        ..Default::default()
                    }
                })
                .on_mouse_enter(move |_: &MouseEvent| hovered.set(true))
                .on_mouse_leave(move |_: &MouseEvent| {
                    hovered.set(false);
                    pressed.set(false);
                })
                .on_press_down(move |_: &PressEvent| pressed.set(true))
                .on_press_up(move |_: &PressEvent| pressed.set(false))
                .on_press(move || {
                    let page_idx = window.get_untracked().start + slot_idx;
                    go_to(page_idx);
                })
                .child(pip_dot);

            track = track.child(pip_button);
        }

        view()
            .flex_row()
            .items_center()
            .justify_start()
            .w(px(render_slots as f32 * PIP_HIT_WIDTH))
            .h(px(PIP_HIT_HEIGHT))
            .overflow_hidden()
            .child(track)
    };

    // Outer focusable strip (without `overflow_hidden()`) ensures the WinUI 3 keyboard focus ring
    // renders cleanly around the clipped pip viewport.
    let pips_strip = view()
        .flex_row()
        .items_center()
        .h(px(PIP_HIT_HEIGHT))
        .rounded(px(CONTROL_CORNER_RADIUS))
        .focusable(page_count > 0)
        .focus_visible(focus_ring)
        .accessible(true)
        .role(AccessibilityRole::Navigation)
        .accessibility_orientation(Some(Axis::Horizontal))
        .label(move || format_page_label(current.get(), page_count))
        .accessibility_value(move || {
            if page_count == 0 {
                return None;
            }
            let page = current.get() + 1;
            Some(AccessibilityValue {
                min: Some(1.0),
                max: Some(page_count as f32),
                now: Some(page as f32),
                text: Some(format!("Page {page} of {page_count}").into()),
                ..Default::default()
            })
        })
        .accessibility_actions(if page_count > 1 {
            vec![action("increment"), action("decrement")]
        } else {
            Vec::new()
        })
        .on_accessibility_action(move |name: &str| match name {
            "increment" => a11y_next(),
            "decrement" => a11y_prev(),
            _ => {}
        })
        .on_focus(move || strip_focused.set(true))
        .on_blur(move || strip_focused.set(false))
        .child(pips_viewport);

    let mut root = view()
        .element_ref(&root_ref)
        .flex_row()
        .items_center()
        .gap(px(PIPS_ROW_GAP));

    if show_nav_buttons {
        let prev_hidden = computed(move || prev_nav_hidden(page_count, current.get()));
        root = root.child(nav_button(
            SegoeGlyph::CaretLeftSolid8,
            SegoeGlyph::CaretRightSolid8,
            "Previous page",
            prev_hidden,
            mirrored,
            go_prev,
        ));
    }

    root = root.child(pips_strip);

    if show_nav_buttons {
        let next_hidden = computed(move || next_nav_hidden(page_count, current.get()));
        root = root.child(nav_button(
            SegoeGlyph::CaretRightSolid8,
            SegoeGlyph::CaretLeftSolid8,
            "Next page",
            next_hidden,
            mirrored,
            go_next,
        ));
    }

    root
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn visible_window_slides_and_clamps_cleanly() {
        // Fewer pages than max_visible: show all.
        assert_eq!(visible_pip_window(3, 0, 5), 0..3);
        assert_eq!(visible_pip_window(3, 2, 5), 0..3);
        assert_eq!(visible_pip_window(3, 1, 99), 0..3);
        assert_eq!(visible_pip_window(3, 1, usize::MAX), 0..3);
        assert_eq!(visible_pip_window(1, 0, 5), 0..1);
        assert_eq!(visible_pip_window(1, 5, 5), 0..1);
        assert_eq!(visible_pip_window(0, 0, 5), 0..0);
        assert_eq!(visible_pip_window(0, 99, 0), 0..0);

        // Default max_visible when 0 is passed.
        assert_eq!(resolve_max_visible_pips(0), 5);
        assert_eq!(visible_pip_window(10, 0, 0), 0..5);
        assert_eq!(visible_pip_window(10, 1, 0), 0..5);
        assert_eq!(visible_pip_window(10, 2, 0), 0..5);
        assert_eq!(visible_pip_window(10, 3, 0), 1..6);
        assert_eq!(visible_pip_window(10, 5, 0), 3..8);
        assert_eq!(visible_pip_window(10, 8, 0), 5..10);
        assert_eq!(visible_pip_window(10, 9, 0), 5..10);
        // Out-of-bounds selected_page clamps to last page without overflow.
        assert_eq!(visible_pip_window(10, 99, 5), 5..10);
        assert_eq!(visible_pip_window(10, usize::MAX, 5), 5..10);
    }

    #[test]
    fn pips_keep_uniform_size_and_compact_pitch_and_hide_boundary_nav() {
        assert_eq!(PIP_HIT_WIDTH + PIP_STRIP_GAP, 12.0);
        assert_eq!(PIP_HIT_HEIGHT, 24.0);
        assert_eq!(NAV_BUTTON_SIZE, 24.0);
        assert_eq!(PIPS_ROW_GAP, 0.0);
        assert_eq!(NAV_GLYPH_SIZE, 8.0);
        assert_eq!(NAV_PRESS_SCALE, 0.875);

        // Exact WinUI 3 `108×24 DIP` geometry (`24 + 5 * 12 + 24 = 108`) & `18 DIP` pip-to-caret.
        assert_eq!(pip_viewport_width(8, 5), 60.0);
        assert_eq!(pip_viewport_width(3, 5), 36.0);
        assert_eq!(pip_viewport_width(0, 5), 0.0);
        assert_eq!(pips_pager_total_width(8, 5, true), 108.0);
        assert_eq!(pips_pager_total_width(8, 5, false), 60.0);
        assert_eq!(
            PIP_HIT_WIDTH * 0.5 + PIPS_ROW_GAP + NAV_BUTTON_SIZE * 0.5,
            18.0
        );

        // Smooth GPU track translation offsets (LTR negative, RTL positive, `+0.0` at start 0).
        let zero_ltr = pip_track_translate_x(0, false);
        assert_eq!(zero_ltr, 0.0);
        assert!(!zero_ltr.is_sign_negative());
        assert_eq!(pip_track_translate_x(0, true), 0.0);
        assert_eq!(pip_track_translate_x(1, false), -12.0);
        assert_eq!(pip_track_translate_x(3, false), -36.0);
        assert_eq!(pip_track_translate_x(3, true), 36.0);

        assert_eq!(pip_dot_diameter(true, false), 6.0);
        assert_eq!(pip_dot_diameter(false, true), 6.0);
        assert_eq!(pip_dot_diameter(false, false), 4.0);
        assert_eq!(pip_dot_diameter_for_state(true, false, false), 6.0);
        assert_eq!(pip_dot_diameter_for_state(false, true, false), 6.0);
        assert_eq!(pip_dot_diameter_for_state(true, true, true), 4.0);
        assert_eq!(pip_dot_diameter_for_state(false, false, true), 4.0);

        // Light & Dark WinUI 3 foreground parity: ControlStrong resting, TextSecondary hover/press.
        assert_eq!(pip_foreground(false, false), FluentColors::control_strong());
        assert_eq!(pip_foreground(true, false), FluentColors::text_secondary());
        assert_eq!(pip_foreground(false, true), FluentColors::text_secondary());
        assert_eq!(pip_foreground(true, true), FluentColors::text_secondary());

        // Previous button hides at page 0; Next button hides on the last page (or out of bounds).
        assert!(prev_nav_hidden(8, 0));
        assert!(!next_nav_hidden(8, 0));
        assert!(!prev_nav_hidden(8, 1));
        assert!(!next_nav_hidden(8, 1));
        assert!(!prev_nav_hidden(8, 7));
        assert!(next_nav_hidden(8, 7));
        assert!(!prev_nav_hidden(8, 99));
        assert!(next_nav_hidden(8, 99));
        assert!(!prev_nav_hidden(8, usize::MAX));
        assert!(next_nav_hidden(8, usize::MAX));

        // Single-page or empty pager hides both navigation buttons.
        assert!(prev_nav_hidden(1, 0));
        assert!(next_nav_hidden(1, 0));
        assert!(prev_nav_hidden(1, 5));
        assert!(next_nav_hidden(1, 5));
        assert!(prev_nav_hidden(0, 0));
        assert!(next_nav_hidden(0, 0));
    }

    #[test]
    fn accessible_page_labels_clamp_and_handle_empty() {
        assert_eq!(format_page_label(0, 0).as_ref(), "Pages");
        assert_eq!(format_page_label(3, 0).as_ref(), "Pages");
        assert_eq!(format_page_label(0, 1).as_ref(), "Page 1 of 1");
        assert_eq!(format_page_label(2, 8).as_ref(), "Page 3 of 8");
        assert_eq!(format_page_label(99, 8).as_ref(), "Page 8 of 8");
    }
}
