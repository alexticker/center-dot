//! Official Microsoft WinUI 3 `Expander` (`Expander.xaml` & `Expander_themeresources.xaml`) —
//! general-purpose collapsible container accepting arbitrary custom header and custom body
//! content (distinct from CommunityToolkit's `SettingsExpander`).
//!
//! Fidelity guarantees verified against `Expander.xaml` & `Expander_themeresources.xaml`:
//! - `MinHeight = EXPANDER_HEADER_MIN_HEIGHT (48px)` on both header (`1px` top + `46px` inner +
//!   `1px` bottom = `48px`, `0px` vertical padding around the `32×32` chevron) and body (`47px`
//!   inner + `1px` bottom = `48px`).
//! - `ControlCornerRadius = 4px`, `BackgroundSizing="InnerBorderEdge"` with
//!   `CardBackgroundFillColorDefault` header and `CardBackgroundFillColorSecondary` body separated
//!   by a `1px` `CardStrokeColorDefault` divider when expanded (`BorderThickness="1,0,1,1"` on
//!   `ExpanderContent`).
//! - `16px` horizontal header padding (`ExpanderHeaderPadding = 16,0,0,0`) and `16px` body padding
//!   (`ExpanderContentPadding = 16`).
//! - Right `32×32` `ExpandCollapseChevronBorder` with official `SubtleFillColorTransparent` ->
//!   `SubtleFillColorSecondary` hover -> `SubtleFillColorTertiary` press states per
//!   `ExpanderHeaderDownStyle`, hosting a symmetric `0° ↔ 180°` rotating chevron via
//!   [`animated_chevron_up_down`].
//! - Lockstep `333ms` (`FAST_OUT_SLOW_IN`) expand / `167ms` (`CURVE_EXPANDER_COLLAPSE`) collapse
//!   height+clip + slide animation (including first-ever expand from `initial_expanded = false`
//!   via deferred first-layout slide), with a `generation` counter preventing double-toggle
//!   unmount races and honoring `reduce_motion()`.
//! - Optional `header_trailing` placed as a sibling outside the toggle button so pointer clicks
//!   and nested keyboard events never bubble into the expander while keyboard `Space`/`Enter` on
//!   the header toggle button always works regardless of mouse hover position.

use crate::{
    primitives::{segoe_glyphs::animated_chevron_up_down, surface::focus_ring},
    tokens::{
        CONTROL_CORNER_RADIUS, CURVE_EXPANDER_COLLAPSE, DURATION_EXPAND_MS, DURATION_FAST_MS,
        DURATION_FASTER_MS, DURATION_NORMAL_MS, EXPANDER_HEADER_MIN_HEIGHT, FAST_OUT_SLOW_IN,
        FluentColors, SPACE_L, SPACE_M, SPACE_S, STROKE_THIN, bezier_easing,
    },
};
use nsh_base::button;
use nsh_core::{
    LayoutCurve, LayoutTransition, MouseEvent, PressEvent,
    animation::Easing,
    element::{AdaptiveColor, AnimatedValue},
    geometry::{Bounds, Points, px},
    prelude::*,
};
use std::time::Duration;

/// Official `Expander_themeresources.xaml` header/body/chevron metrics.
const EXPANDER_HEADER_PAD_X: f32 = SPACE_L; // 16px (`ExpanderHeaderPadding.Left = 16`)
const EXPANDER_HEADER_PAD_Y: f32 = 0.0; // 0px vertical padding on header button -> exact 48px height
const EXPANDER_HEADER_CONTENT_PAD_Y: f32 = 6.0; // subtle breathing room on inner header slot only
const EXPANDER_HEADER_INNER_MIN_HEIGHT: f32 = EXPANDER_HEADER_MIN_HEIGHT - 2.0 * STROKE_THIN; // 46px
const EXPANDER_BODY_INNER_MIN_HEIGHT: f32 = EXPANDER_HEADER_MIN_HEIGHT - STROKE_THIN; // 47px + 1px bottom = 48px
const EXPANDER_CONTENT_PAD: f32 = SPACE_L; // 16px (`ExpanderContentPadding = 16`)
const EXPANDER_CHEVRON_BOX_SIZE: f32 = 32.0; // `ExpanderChevronButtonSize = 32`
const EXPANDER_CHEVRON_MARGIN_LEFT: f32 = 20.0; // `ExpanderChevronMargin.Left = 20`
const EXPANDER_CHEVRON_MARGIN_RIGHT: f32 = SPACE_S; // `ExpanderChevronMargin.Right = 8`
const EXPANDER_TRAILING_GAP: f32 = SPACE_M; // 12px

/// Official WinUI 3 `Expander.xaml` (`ExpandDown` / `CollapseUp`) and chevron rotation timings & curves.
const EXPAND_DURATION_MS: f32 = DURATION_EXPAND_MS; // 333ms
const COLLAPSE_DURATION_MS: f32 = DURATION_FAST_MS; // 167ms
const COLLAPSE_UNMOUNT_DELAY_MS: u64 = COLLAPSE_DURATION_MS as u64 + 16;
const EXPAND_EASE: Easing = bezier_easing(FAST_OUT_SLOW_IN);
const COLLAPSE_EASE: Easing = bezier_easing(CURVE_EXPANDER_COLLAPSE);
const EXPAND_LAYOUT_CURVE: LayoutCurve = LayoutCurve::Bezier([
    FAST_OUT_SLOW_IN.0,
    FAST_OUT_SLOW_IN.1,
    FAST_OUT_SLOW_IN.2,
    FAST_OUT_SLOW_IN.3,
]);
const COLLAPSE_LAYOUT_CURVE: LayoutCurve = LayoutCurve::Bezier([
    CURVE_EXPANDER_COLLAPSE.0,
    CURVE_EXPANDER_COLLAPSE.1,
    CURVE_EXPANDER_COLLAPSE.2,
    CURVE_EXPANDER_COLLAPSE.3,
]);
const CHEVRON_ROTATE_EXPAND_MS: f32 = DURATION_NORMAL_MS; // 250ms
const CHEVRON_ROTATE_COLLAPSE_MS: f32 = DURATION_FAST_MS; // 167ms
const CHEVRON_ROTATE_EASE: Easing = bezier_easing(FAST_OUT_SLOW_IN);
const CHEVRON_EXPANDED_ANGLE: f32 = std::f32::consts::PI;

/// Official WinUI 3 `Expander` `32×32` `ExpandCollapseChevronBorder` with
/// `SubtleFillColorTransparent` -> `SubtleFillColorSecondary` hover -> `SubtleFillColorTertiary`
/// press states per `ExpanderHeaderDownStyle`.
fn expander_chevron_button(
    chevron_angle: AnimatedValue,
    is_hovered: impl Fn() -> bool + 'static,
    is_pressed: impl Fn() -> bool + 'static,
    margin_left: f32,
) -> impl IntoElement {
    let (x1, y1, x2, y2) = FAST_OUT_SLOW_IN;

    view()
        .w(px(EXPANDER_CHEVRON_BOX_SIZE))
        .h(px(EXPANDER_CHEVRON_BOX_SIZE))
        .ml(px(margin_left))
        .rounded(px(CONTROL_CORNER_RADIUS))
        .flex_shrink(0.0)
        .items_center()
        .justify_center()
        .pointer_events(PointerEvents::None)
        .bg(move || {
            if is_pressed() {
                FluentColors::subtle_tertiary()
            } else if is_hovered() {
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
        .child(animated_chevron_up_down(
            chevron_angle,
            FluentColors::text_primary(),
        ))
}

/// Official WinUI 3 `Expander` accepting arbitrary custom `header` and custom `body` content,
/// controlled by an external `expanded: Signal<bool>`.
pub fn expander(
    header: impl IntoElement,
    expanded: Signal<bool>,
    body: impl Fn() -> AnyElement + 'static,
) -> impl IntoElement {
    expander_with_header(header, None, expanded, body)
}

/// Official WinUI 3 `Expander` accepting arbitrary custom `header`, optional sibling
/// `header_trailing` content beside the `32×32` chevron button, and custom `body` content.
pub fn expander_with_header(
    header: impl IntoElement,
    header_trailing: Option<AnyElement>,
    expanded: Signal<bool>,
    body: impl Fn() -> AnyElement + 'static,
) -> impl IntoElement {
    let clip_ref = element_ref();
    let initial_expanded = expanded.get_untracked();
    let last_expanded = stored(initial_expanded);
    let panel_mounted = signal(initial_expanded);
    let left_hovered = signal(false);
    let left_pressed = signal(false);
    let chevron_hovered = signal(false);
    let chevron_pressed = signal(false);
    let content_height = stored(0.0_f32);
    let pending_first_expand = stored(false);
    let generation = stored(0_u64);
    let translate_y = animated_value(0.0_f32);
    let chevron_angle = animated_value(if initial_expanded {
        CHEVRON_EXPANDED_ANGLE
    } else {
        0.0_f32
    });

    // React to both header clicks and programmatic `expanded.set(...)` updates with lockstep
    // WinUI 3 `333ms`/`167ms` height+clip + slide + chevron rotation and generation guarding.
    effect(move || {
        let next = expanded.get();
        if next == last_expanded.get() {
            return;
        }
        last_expanded.replace(next);
        let cur_gen = generation.get().wrapping_add(1);
        generation.replace(cur_gen);

        if reduce_motion() {
            pending_first_expand.replace(false);
            chevron_angle.set(if next { CHEVRON_EXPANDED_ANGLE } else { 0.0 });
            translate_y.set(0.0);
            panel_mounted.set(next);
            return;
        }

        if next {
            let already_mounted = panel_mounted.get_untracked();
            let measured = content_height.get();
            clip_ref.animate_layout(LayoutTransition::new(
                EXPAND_LAYOUT_CURVE,
                EXPAND_DURATION_MS,
            ));
            let _ = chevron_angle.timing(
                CHEVRON_EXPANDED_ANGLE,
                CHEVRON_ROTATE_EXPAND_MS,
                CHEVRON_ROTATE_EASE,
            );
            if already_mounted {
                pending_first_expand.replace(false);
                let _ = translate_y.timing(0.0, EXPAND_DURATION_MS, EXPAND_EASE);
            } else if measured > 1.0 {
                pending_first_expand.replace(false);
                translate_y.set(-(measured + 1.0));
                let _ = translate_y.timing(0.0, EXPAND_DURATION_MS, EXPAND_EASE);
            } else {
                // First-ever expand from `initial_expanded = false`: defer slide start to the
                // very first `on_layout` measurement so the full `-(h + 1) → 0` slide plays.
                pending_first_expand.replace(true);
            }
            panel_mounted.set(true);
        } else {
            pending_first_expand.replace(false);
            let _ = chevron_angle.timing(0.0, CHEVRON_ROTATE_COLLAPSE_MS, CHEVRON_ROTATE_EASE);
            if !panel_mounted.get_untracked() {
                translate_y.set(0.0);
                return;
            }
            clip_ref.animate_layout(LayoutTransition::new(
                COLLAPSE_LAYOUT_CURVE,
                COLLAPSE_DURATION_MS,
            ));
            let _ = translate_y.timing(0.0, COLLAPSE_DURATION_MS, COLLAPSE_EASE);
            set_timeout(
                Duration::from_millis(COLLAPSE_UNMOUNT_DELAY_MS),
                move || {
                    if generation.get() == cur_gen && !expanded.get_untracked() {
                        panel_mounted.set(false);
                    }
                },
            );
        }
    });

    let header_slot = view()
        .flex_1()
        .min_w(px(0.0))
        .py(px(EXPANDER_HEADER_CONTENT_PAD_Y))
        .flex_row()
        .items_center()
        .child(header);

    let header_wrap = if let Some(trailing) = header_trailing {
        // Place `header_trailing` as a sibling outside `header_btn` so pointer clicks and
        // nested keyboard input inside `header_trailing` never toggle the expander, while
        // keyboard `Space`/`Enter` on `header_btn` always toggles regardless of mouse hover.
        let header_btn = button()
            .flex_1()
            .min_w(px(0.0))
            .min_h(px(EXPANDER_HEADER_INNER_MIN_HEIGHT))
            .pl(px(EXPANDER_HEADER_PAD_X))
            .py(px(EXPANDER_HEADER_PAD_Y))
            .flex_row()
            .items_center()
            .expanded(move || Some(expanded.get()))
            .bg(AdaptiveColor::TRANSPARENT)
            .focus_visible(focus_ring)
            .rounded_tl(px(CONTROL_CORNER_RADIUS - STROKE_THIN))
            .style_with(move |s| {
                let bottom_r = if panel_mounted.get() {
                    0.0
                } else {
                    CONTROL_CORNER_RADIUS - STROKE_THIN
                };
                s.rounded_bl(px(bottom_r))
            })
            .on_mouse_enter(move |_: &MouseEvent| left_hovered.set(true))
            .on_mouse_leave(move |_: &MouseEvent| {
                left_hovered.set(false);
                left_pressed.set(false);
            })
            .on_press_down(move || left_pressed.set(true))
            .on_press_up(move || left_pressed.set(false))
            .on_press(move || expanded.set(!expanded.get_untracked()))
            .child(header_slot);

        let trailing_slot = view()
            .flex_row()
            .items_center()
            .flex_shrink(0.0)
            .ml(px(EXPANDER_TRAILING_GAP))
            .child(trailing);

        let chevron_hit = view()
            .focusable(false)
            .flex_shrink(0.0)
            .min_h(px(EXPANDER_HEADER_INNER_MIN_HEIGHT))
            .pl(px(EXPANDER_TRAILING_GAP))
            .pr(px(EXPANDER_CHEVRON_MARGIN_RIGHT))
            .flex_row()
            .items_center()
            .on_mouse_enter(move |_: &MouseEvent| chevron_hovered.set(true))
            .on_mouse_leave(move |_: &MouseEvent| {
                chevron_hovered.set(false);
                chevron_pressed.set(false);
            })
            .on_press_down(move |_: &PressEvent| chevron_pressed.set(true))
            .on_press_up(move |_: &PressEvent| chevron_pressed.set(false))
            .on_press(move || expanded.set(!expanded.get_untracked()))
            .child(expander_chevron_button(
                chevron_angle,
                move || left_hovered.get() || chevron_hovered.get(),
                move || left_pressed.get() || chevron_pressed.get(),
                0.0,
            ));

        let header_bar = view()
            .w_full()
            .min_h(px(EXPANDER_HEADER_INNER_MIN_HEIGHT))
            .flex_row()
            .items_center()
            .bg(FluentColors::card_default())
            .outline(px(STROKE_THIN))
            .outline_color(FluentColors::card_stroke())
            .outline_offset(px(0.0))
            .rounded_tl(px(CONTROL_CORNER_RADIUS - STROKE_THIN))
            .rounded_tr(px(CONTROL_CORNER_RADIUS - STROKE_THIN))
            .style_with(move |s| {
                let bottom_r = if panel_mounted.get() {
                    0.0
                } else {
                    CONTROL_CORNER_RADIUS - STROKE_THIN
                };
                s.rounded_bl(px(bottom_r)).rounded_br(px(bottom_r))
            })
            .child(header_btn)
            .child(trailing_slot)
            .child(chevron_hit);

        view().w_full().p(px(STROKE_THIN)).child(header_bar)
    } else {
        let header_btn = button()
            .w_full()
            .min_h(px(EXPANDER_HEADER_INNER_MIN_HEIGHT))
            .pl(px(EXPANDER_HEADER_PAD_X))
            .pr(px(EXPANDER_CHEVRON_MARGIN_RIGHT))
            .py(px(EXPANDER_HEADER_PAD_Y))
            .flex_row()
            .items_center()
            .expanded(move || Some(expanded.get()))
            .bg(FluentColors::card_default())
            .outline(px(STROKE_THIN))
            .outline_color(FluentColors::card_stroke())
            .outline_offset(px(0.0))
            .focus_visible(focus_ring)
            .rounded_tl(px(CONTROL_CORNER_RADIUS - STROKE_THIN))
            .rounded_tr(px(CONTROL_CORNER_RADIUS - STROKE_THIN))
            .style_with(move |s| {
                let bottom_r = if panel_mounted.get() {
                    0.0
                } else {
                    CONTROL_CORNER_RADIUS - STROKE_THIN
                };
                s.rounded_bl(px(bottom_r)).rounded_br(px(bottom_r))
            })
            .on_mouse_enter(move |_: &MouseEvent| left_hovered.set(true))
            .on_mouse_leave(move |_: &MouseEvent| {
                left_hovered.set(false);
                left_pressed.set(false);
            })
            .on_press_down(move || left_pressed.set(true))
            .on_press_up(move || left_pressed.set(false))
            .on_press(move || expanded.set(!expanded.get_untracked()))
            .child(header_slot)
            .child(expander_chevron_button(
                chevron_angle,
                move || left_hovered.get(),
                move || left_pressed.get(),
                EXPANDER_CHEVRON_MARGIN_LEFT,
            ));

        view().w_full().p(px(STROKE_THIN)).child(header_btn)
    };

    // `ExpanderContentClip`: stays in the tree at `h(0)` while collapsed so `clip_ref.animate_layout`
    // transitions `0 ↔ content_height + 1px` in lockstep with `translate_y`. The `1px` `card_stroke`
    // outline along the header's bottom edge acts as the crisp `1px` divider when expanded, while
    // `px(1) + pb(1)` (no `pt(1)`) yields exact `BorderThickness="1,0,1,1"` on `ExpanderContent`.
    let content_clip = view()
        .element_ref(&clip_ref)
        .w_full()
        .flex_col()
        .justify_end()
        .px(px(STROKE_THIN))
        .overflow_hidden()
        .accessibility_elements_hidden(move || !expanded.get())
        .style_with(move |s| {
            if expanded.get() {
                s.pb(px(STROKE_THIN))
            } else {
                s.h(px(0.0)).pb(px(0.0)).pointer_events(PointerEvents::None)
            }
        })
        .child(when(
            move || panel_mounted.get(),
            move || {
                view()
                    .w_full()
                    .min_h(px(EXPANDER_BODY_INNER_MIN_HEIGHT))
                    .flex_col()
                    .flex_shrink(0.0)
                    .bind_translate_y(&translate_y)
                    .p(px(EXPANDER_CONTENT_PAD))
                    .bg(FluentColors::card_secondary())
                    .rounded_bl(px(CONTROL_CORNER_RADIUS - STROKE_THIN))
                    .rounded_br(px(CONTROL_CORNER_RADIUS - STROKE_THIN))
                    .outline(px(STROKE_THIN))
                    .outline_color(FluentColors::card_stroke())
                    .outline_offset(px(0.0))
                    .overflow_hidden()
                    .on_layout(move |b: &Bounds<Points>| {
                        let h = b.size.height.0;
                        if h > 1.0 {
                            content_height.replace(h);
                            if pending_first_expand.get() {
                                pending_first_expand.replace(false);
                                if expanded.get_untracked() && !reduce_motion() {
                                    translate_y.set(-(h + 1.0));
                                    let _ =
                                        translate_y.timing(0.0, EXPAND_DURATION_MS, EXPAND_EASE);
                                }
                            }
                        }
                    })
                    .child(body())
            },
        ));

    view()
        .w_full()
        .flex_col()
        .child(header_wrap)
        .child(content_clip)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expander_metrics_match_winui3_xaml() {
        assert_eq!(EXPANDER_HEADER_MIN_HEIGHT, 48.0);
        assert_eq!(EXPANDER_HEADER_PAD_Y, 0.0);
        assert_eq!(EXPANDER_HEADER_INNER_MIN_HEIGHT + 2.0 * STROKE_THIN, 48.0);
        assert_eq!(EXPANDER_BODY_INNER_MIN_HEIGHT + STROKE_THIN, 48.0);
        assert_eq!(CONTROL_CORNER_RADIUS, 4.0);
        assert_eq!(EXPANDER_HEADER_PAD_X, 16.0);
        assert_eq!(EXPANDER_CONTENT_PAD, 16.0);
        assert_eq!(EXPANDER_CHEVRON_BOX_SIZE, 32.0);
        assert_eq!(EXPANDER_CHEVRON_MARGIN_LEFT, 20.0);
        assert_eq!(EXPANDER_CHEVRON_MARGIN_RIGHT, 8.0);
        // Single-line header: 32px chevron fits inside 46px inner height with 7px vertical clearance.
        const {
            assert!(
                EXPANDER_CHEVRON_BOX_SIZE + 2.0 * EXPANDER_HEADER_PAD_Y
                    <= EXPANDER_HEADER_INNER_MIN_HEIGHT
            );
        }
    }

    #[test]
    fn expander_timings_and_curves_match_winui3_spec() {
        assert_eq!(EXPAND_DURATION_MS, 333.0);
        assert_eq!(COLLAPSE_DURATION_MS, 167.0);
        assert_eq!(CHEVRON_ROTATE_EXPAND_MS, 250.0);
        assert_eq!(CHEVRON_ROTATE_COLLAPSE_MS, 167.0);
        assert_eq!(CHEVRON_EXPANDED_ANGLE, std::f32::consts::PI);
        assert_eq!(
            EXPAND_LAYOUT_CURVE,
            LayoutCurve::Bezier([0.0, 0.0, 0.0, 1.0])
        );
        assert_eq!(
            COLLAPSE_LAYOUT_CURVE,
            LayoutCurve::Bezier([1.0, 1.0, 0.0, 1.0])
        );
        assert!(COLLAPSE_UNMOUNT_DELAY_MS >= COLLAPSE_DURATION_MS as u64);
    }
}
