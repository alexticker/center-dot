//! Official Microsoft WinUI 3 `PipsPager` (`PipsPager.xaml` & `PipsPager_themeresources.xaml`).
//!
//! Fidelity guarantees:
//! - Horizontal row (`items_center`, `4px` gap) with optional `20×20px` subtle previous (`◀`
//!   [`SegoeGlyph::CaretLeftSolid8`]) and next (`▶` [`SegoeGlyph::CaretRightSolid8`]) navigation
//!   buttons (`8px` glyph, `0.875` press scale per `PipsPagerNavigationButtonScalePressed`,
//!   completely collapsed/hidden at the first/last page while preserving column alignment).
//! - Sliding viewport of at most `max_visible_pips` (`5` default when `0`) circular pip buttons
//!   (`12×12px` hit target, `0px` gap -> `12px` pitch):
//!   - Exact WinUI 3 `PipsPager_themeresources.xaml` (lines 15–18 & 45–48) brushes:
//!     - Resting normal & selected pip: `ControlStrongFillColorDefault`
//!       (`PipsPagerSelectionIndicatorForeground` / `PipsPagerSelectionIndicatorForegroundSelected`).
//!     - Hover & pressed pip: `TextFillColorSecondary`
//!       (`PipsPagerSelectionIndicatorForegroundPointerOver` / `Pressed`).
//!   - Smooth GPU pip diameter scaling (`4px` uniform unselected <-> `6px` selected/hovered) over
//!     `167ms` (`DURATION_FAST_MS`, `ControlFastOutSlowIn` `(0, 0, 0, 1)`), snapping instantly
//!     (`0ms`) when `reduce_motion()` is active.
//! - Keyboard navigation (`Left`/`Right`/`Home`/`End`), WinUI 3 [`focus_ring`], and UIA
//!   `Navigation` role with live `Page X of Y` value reporting.

use crate::{
    primitives::{
        segoe_glyphs::{SegoeGlyph, paint_segoe_glyph},
        surface::focus_ring,
    },
    tokens::{
        CONTROL_CORNER_RADIUS, DURATION_FAST_MS, DURATION_FASTER_MS, FAST_OUT_SLOW_IN,
        FluentColors, SPACE_XS,
    },
};
use nsh_core::{
    AccessibilityActionDef, AccessibilityRole, AccessibilityState, AccessibilityValue, MouseEvent,
    element::{AdaptiveColor, canvas, color as resolve_color, layout_rtl},
    geometry::{Axis, px},
    keymap::When,
    prelude::*,
};
use std::{ops::Range, rc::Rc};

const DEFAULT_MAX_VISIBLE_PIPS: usize = 5;
const PIPS_ROW_GAP: f32 = SPACE_XS; // 4px
const PIP_STRIP_GAP: f32 = 0.0; // 12px hit target + 0px gap = 12px pitch
const NAV_BUTTON_SIZE: f32 = 20.0;
const NAV_GLYPH_SIZE: f32 = 8.0; // `PipsPagerNavigationButtonFontSize = 8`
const NAV_PRESS_SCALE: f32 = 0.875; // `PipsPagerNavigationButtonScalePressed = 0.875`
const PIP_HIT_SIZE: f32 = 12.0;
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
fn pip_foreground(hovered: bool) -> AdaptiveColor {
    if hovered {
        FluentColors::text_secondary()
    } else {
        FluentColors::control_strong()
    }
}

/// Renders a subtle `20×20` WinUI 3 `PipsPager` previous/next caret button inside its reserved
/// `20×20` column slot, collapsing/hiding completely when `hidden_memo` is `true`.
fn nav_button(
    glyph: SegoeGlyph,
    a11y_label: &'static str,
    hidden_memo: Memo<bool>,
    on_press: Rc<dyn Fn()>,
) -> impl IntoElement {
    let (x1, y1, x2, y2) = FAST_OUT_SLOW_IN;
    let hovered = signal(false);

    let glyph_view = view()
        .size(px(NAV_GLYPH_SIZE))
        .origin_center()
        .pointer_events(PointerEvents::None)
        .transition()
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
                let ink = if !hidden_memo.get() && hovered.get() {
                    FluentColors::text_secondary()
                } else {
                    FluentColors::control_strong()
                };
                paint_segoe_glyph(glyph, NAV_GLYPH_SIZE, resolve_color(ink))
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
        .bg(FluentColors::subtle_transparent())
        .hover(move |s| {
            s.bg(move || {
                if hidden_memo.get() {
                    FluentColors::subtle_transparent()
                } else {
                    FluentColors::subtle_secondary()
                }
            })
        })
        .active(move |s| {
            s.bg(move || {
                if hidden_memo.get() {
                    FluentColors::subtle_transparent()
                } else {
                    FluentColors::subtle_tertiary()
                }
            })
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
        .cursor_pointer()
        .focusable(move || !hidden_memo.get())
        .focus_visible(focus_ring)
        .accessible(move || !hidden_memo.get())
        .role(AccessibilityRole::Button)
        .label(a11y_label)
        .accessibility_state(move || AccessibilityState {
            disabled: hidden_memo.get(),
            ..Default::default()
        })
        .style_when(move || hidden_memo.get(), |s| s.hidden())
        .on_mouse_enter(move |_: &MouseEvent| {
            if !hidden_memo.get_untracked() {
                hovered.set(true);
            }
        })
        .on_mouse_leave(move |_: &MouseEvent| hovered.set(false))
        .on_press(move || {
            if !hidden_memo.get_untracked() {
                on_press();
            }
        })
        .child(glyph_view);

    view().size(px(NAV_BUTTON_SIZE)).flex_shrink(0.0).child(btn)
}

/// Official WinUI 3 horizontal `PipsPager`.
///
/// Renders a sliding window of up to `max_visible_pips` (`5` default when `0`) circular pip
/// buttons (`12px` pitch) with smooth `4px <-> 6px` GPU scaling, optional `20×20` `◀`/`▶`
/// navigation buttons (hidden at boundary pages), `Left`/`Right`/`Home`/`End` keyboard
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
    {
        let prev = Rc::clone(&go_prev);
        let next = Rc::clone(&go_next);
        let go_to = Rc::clone(&go_to_page);
        effect(move || {
            if !strip_focused.get() || page_count == 0 {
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

    let mut pips_strip = view()
        .flex_row()
        .items_center()
        .gap(px(PIP_STRIP_GAP))
        .rounded(px(CONTROL_CORNER_RADIUS))
        .focusable(page_count > 0)
        .focus_visible(focus_ring)
        .accessible(true)
        .role(AccessibilityRole::Navigation)
        .accessibility_orientation(Some(Axis::Horizontal))
        .label(move || {
            if page_count == 0 {
                SharedString::new_static("Pages")
            } else {
                SharedString::from(format!("Page {} of {}", current.get() + 1, page_count))
            }
        })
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
        .accessibility_actions(vec![action("increment"), action("decrement")])
        .on_accessibility_action(move |name: &str| match name {
            "increment" => a11y_next(),
            "decrement" => a11y_prev(),
            _ => {}
        })
        .on_focus(move || strip_focused.set(true))
        .on_blur(move || strip_focused.set(false));

    // Fixed `slot_count` slots stay mounted across window slides so GPU dot scaling animates cleanly.
    for slot_idx in 0..slot_count {
        let hovered = signal(false);
        let go_to = Rc::clone(&go_to_page);

        let pip_dot = view()
            .size(px(PIP_SELECTED_SIZE))
            .rounded_full()
            .origin_center()
            .pointer_events(PointerEvents::None)
            .transition()
            .ease_bezier(x1, y1, x2, y2)
            .style_with(move |s| {
                let win = window.get();
                let page_idx = win.start + slot_idx;
                let is_selected = current.get() == page_idx;
                let is_hovered = hovered.get();
                let diameter = pip_dot_diameter(is_selected, is_hovered);
                let scale = diameter / PIP_SELECTED_SIZE;
                s.scale(scale)
                    .bg(pip_foreground(is_hovered))
                    .duration(if reduce_motion() {
                        0.0
                    } else {
                        DURATION_FAST_MS
                    })
            });

        let pip_button = view()
            .size(px(PIP_HIT_SIZE))
            .flex_shrink(0.0)
            .items_center()
            .justify_center()
            .cursor_pointer()
            .on_mouse_enter(move |_: &MouseEvent| hovered.set(true))
            .on_mouse_leave(move |_: &MouseEvent| hovered.set(false))
            .on_press(move || {
                let page_idx = window.get_untracked().start + slot_idx;
                go_to(page_idx);
            })
            .child(pip_dot);

        pips_strip = pips_strip.child(pip_button);
    }

    let mut root = view()
        .element_ref(&root_ref)
        .flex_row()
        .items_center()
        .gap(px(PIPS_ROW_GAP));

    if show_nav_buttons {
        let prev_hidden = computed(move || prev_nav_hidden(page_count, current.get()));
        root = root.child(nav_button(
            SegoeGlyph::CaretLeftSolid8,
            "Previous page",
            prev_hidden,
            go_prev,
        ));
    }

    root = root.child(pips_strip);

    if show_nav_buttons {
        let next_hidden = computed(move || next_nav_hidden(page_count, current.get()));
        root = root.child(nav_button(
            SegoeGlyph::CaretRightSolid8,
            "Next page",
            next_hidden,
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
        assert_eq!(visible_pip_window(0, 0, 5), 0..0);

        // Default max_visible when 0 is passed.
        assert_eq!(resolve_max_visible_pips(0), 5);
        assert_eq!(visible_pip_window(10, 0, 0), 0..5);
        assert_eq!(visible_pip_window(10, 1, 0), 0..5);
        assert_eq!(visible_pip_window(10, 2, 0), 0..5);
        assert_eq!(visible_pip_window(10, 3, 0), 1..6);
        assert_eq!(visible_pip_window(10, 5, 0), 3..8);
        assert_eq!(visible_pip_window(10, 8, 0), 5..10);
        assert_eq!(visible_pip_window(10, 9, 0), 5..10);
        // Out-of-bounds selected_page clamps to last page.
        assert_eq!(visible_pip_window(10, 99, 5), 5..10);
    }

    #[test]
    fn pips_keep_uniform_size_and_compact_pitch_and_hide_boundary_nav() {
        assert_eq!(PIP_HIT_SIZE + PIP_STRIP_GAP, 12.0);
        assert_eq!(pip_dot_diameter(true, false), 6.0);
        assert_eq!(pip_dot_diameter(false, true), 6.0);
        assert_eq!(pip_dot_diameter(false, false), 4.0);

        // Previous button hides at page 0; Next button hides on the last page.
        assert!(prev_nav_hidden(8, 0));
        assert!(!next_nav_hidden(8, 0));
        assert!(!prev_nav_hidden(8, 1));
        assert!(!next_nav_hidden(8, 1));
        assert!(!prev_nav_hidden(8, 7));
        assert!(next_nav_hidden(8, 7));
        // Single-page or empty pager hides both navigation buttons.
        assert!(prev_nav_hidden(1, 0));
        assert!(next_nav_hidden(1, 0));
        assert!(prev_nav_hidden(0, 0));
        assert!(next_nav_hidden(0, 0));
    }
}
