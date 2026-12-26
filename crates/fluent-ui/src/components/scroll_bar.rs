//! Official Windows 11 Fluent Thin / Auto-Expanding `ScrollView` & `ScrollBar` wrapper
//! (`ScrollBar_themeresources.xaml`).
//!
//! Fidelity guarantees:
//! - Wraps `nsh_core::scroll()` (`ScrollbarSetting::Hidden` so the platform indicator never
//!   duplicates our Fluent chrome, with `smooth_wheel(true)` and `bounces(false)` for desktop
//!   Windows feel) and observes live `ScrollEvent` metrics through `watch_scroll` + `ElementRef`.
//! - Supports [`ScrollDirection::Vertical`], [`ScrollDirection::Horizontal`], and
//!   [`ScrollDirection::Both`] (nested 2D scroll axes with `12px` corner clearance so vertical and
//!   horizontal tracks never collide).
//! - Exact WinUI 3 `ScrollBar_themeresources.xaml` visual grammar:
//!   - Collapsed panning indicator: crisp `2px` rounded pill (`ControlStrongFillColorDefault`)
//!     hugging the viewport edge over a transparent track.
//!   - Expanded (pointer-over or dragging): smooth `167ms` (`ScrollBarExpandDuration`,
//!     `FAST_OUT_SLOW_IN`, `0ms` under `reduce_motion()`) expansion to a `6px` rounded pill
//!     (`ScrollBarThumbStrokeThickness = 6`, `ScrollBarCornerRadius = 3`) inside a `12px`
//!     (`ScrollBarSize = 12`) translucent Acrylic track pill (`FluentColors::acrylic_in_app_tint()`,
//!     `6px` radius) with subtle `8px` [`SegoeGlyph::CaretUpSolid8`]/[`SegoeGlyph::CaretDownSolid8`]
//!     (or `CaretLeftSolid8`/`CaretRightSolid8`) step buttons that fade in over `83ms`.
//!   - Auto-hides `2000ms` (`ScrollBarContractDelay`) after scroll/pointer activity ends, and stays
//!     hidden whenever content fits inside the viewport.
//!   - Full pointer interactivity: dragging the thumb scrolls smoothly via `NodeRef::scroll_to`,
//!     clicking the track jumps and drags, and clicking the subtle arrow buttons steps by `40px`.

use crate::{
    primitives::segoe_glyphs::{SegoeGlyph, paint_segoe_glyph},
    tokens::{
        DURATION_FAST_MS, DURATION_FASTER_MS, FAST_OUT_SLOW_IN, FluentColors, RADIUS_LARGE,
        SPACE_XXS,
    },
};
use nsh_core::{
    AccessibilityRole, MouseEvent, ScrollbarSetting,
    element::{
        AdaptiveColor, ClaimRequest, ElementRef, NodeRef, ResponderEvent, ScrollEvent, TouchClaim,
        canvas, color as resolve_color,
    },
    geometry::{Along, Axis, Bounds, DefiniteLength, Length, Point, Points, px},
    prelude::*,
    time::{Instant, now},
};
use std::time::Duration;

/// WinUI 3 `ScrollBarSize` (`12px` expanded bar thickness).
const SCROLLBAR_TRACK_SIZE: f32 = 12.0;
/// WinUI 3 `VerticalPanningThumb` / `HorizontalPanningThumb` collapsed thickness (`2px`).
const SCROLLBAR_COLLAPSED_THUMB: f32 = 2.0;
/// WinUI 3 `ScrollBarThumbStrokeThickness` expanded thumb thickness (`6px`).
const SCROLLBAR_EXPANDED_THUMB: f32 = 6.0;
/// WinUI 3 `ScrollBarVerticalThumbMinHeight` / `ScrollBarHorizontalThumbMinWidth` (`30px`).
const SCROLLBAR_MIN_THUMB_LEN: f32 = 30.0;
/// WinUI 3 `ScrollBarButtonArrowIconFontSize` (`8px`).
const SCROLLBAR_ARROW_GLYPH_SIZE: f32 = 8.0;
/// Subtle step button hit slot inside the `12px` expanded track.
const SCROLLBAR_ARROW_SLOT_LEN: f32 = 16.0;
/// Distance scrolled per arrow button click in DIPs.
const SCROLLBAR_ARROW_STEP_PX: f32 = 40.0;
/// WinUI 3 `ScrollBarContractDelay` (`2000ms` idle auto-hide timeout).
const SCROLLBAR_IDLE_HIDE_MS: u64 = 2000;
/// Minimum overflow before showing the scrollbar (avoids 1px rounding flicker).
const SCROLL_OVERFLOW_EPSILON: f32 = 1.0;

/// Scrollable axis configuration for [`fluent_scroll_view`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScrollDirection {
    Vertical,
    Horizontal,
    Both,
}

/// Returns the rendered Win11 thumb thickness (`2px` collapsed panning indicator -> `6px` expanded
/// rounded pill on hover/drag).
#[inline]
pub(crate) const fn thumb_thickness(expanded: bool) -> f32 {
    if expanded {
        SCROLLBAR_EXPANDED_THUMB
    } else {
        SCROLLBAR_COLLAPSED_THUMB
    }
}

/// Clamps `offset` into `[0.0, max_scroll]`, handling non-finite inputs safely.
#[inline]
pub(crate) fn clamp_scroll_offset(offset: f32, viewport: f32, content: f32) -> f32 {
    if !offset.is_finite() || !viewport.is_finite() || !content.is_finite() {
        return 0.0;
    }
    let max_scroll = (content - viewport).max(0.0);
    offset.clamp(0.0, max_scroll)
}

/// Computes `(thumb_pos, thumb_len)` along a rail of length `rail_len`, or `None` when the
/// content fits inside `viewport` (or geometry is degenerate).
pub(crate) fn compute_thumb_metrics(
    viewport: f32,
    content: f32,
    offset: f32,
    rail_len: f32,
    min_thumb: f32,
) -> Option<(f32, f32)> {
    if !viewport.is_finite()
        || !content.is_finite()
        || !offset.is_finite()
        || !rail_len.is_finite()
        || viewport <= 0.0
        || rail_len <= 0.0
    {
        return None;
    }
    let max_scroll = content - viewport;
    if max_scroll <= SCROLL_OVERFLOW_EPSILON {
        return None;
    }
    let clamped_min = min_thumb.max(0.0).min(rail_len);
    let thumb_len = (rail_len * (viewport / content)).clamp(clamped_min, rail_len);
    let travel = (rail_len - thumb_len).max(0.0);
    let t = (offset / max_scroll).clamp(0.0, 1.0);
    Some((travel * t, thumb_len))
}

/// Maps a thumb start position `thumb_pos` along `rail_len` back to a target scroll offset.
pub(crate) fn offset_from_thumb_pos(
    thumb_pos: f32,
    viewport: f32,
    content: f32,
    rail_len: f32,
    min_thumb: f32,
) -> f32 {
    let Some((_, thumb_len)) = compute_thumb_metrics(viewport, content, 0.0, rail_len, min_thumb)
    else {
        return 0.0;
    };
    let travel = (rail_len - thumb_len).max(0.0);
    if travel <= 0.0 {
        return 0.0;
    }
    let max_scroll = (content - viewport).max(0.0);
    let t = (thumb_pos / travel).clamp(0.0, 1.0);
    t * max_scroll
}

/// Interactive Win11 Fluent thin/auto-expanding scrollbar overlay bound to a target `scroll()` ref.
fn fluent_overlay_scrollbar(
    target_ref: ElementRef,
    axis: Axis,
    reserve_corner: bool,
) -> impl IntoElement {
    let (x1, y1, x2, y2) = FAST_OUT_SLOW_IN;

    let metrics: Signal<Option<ScrollEvent>> = signal(None);
    let rail_len = signal(0.0_f32);
    let rail_origin = stored(Point::default());
    let hovered = signal(false);
    let active = signal(false);
    let drag_start: Signal<Option<f32>> = signal(None);
    let deadline: Stored<Option<Instant>> = stored(None);

    let scroll_to_axis = move |next_offset: f32| {
        let Some(node) = target_ref.node() else {
            return;
        };
        let Some(cur) = metrics.get_untracked() else {
            return;
        };
        let view_len = cur.size.along(axis).0;
        let content_len = cur.content_size.along(axis).0;
        let clamped = clamp_scroll_offset(next_offset, view_len, content_len);
        let mut to = cur.offset;
        match axis {
            Axis::Vertical => to.y = px(clamped),
            Axis::Horizontal => to.x = px(clamped),
        }
        NodeRef(node).scroll_to(to, false);
        metrics.set(Some(ScrollEvent { offset: to, ..cur }));
    };

    // Schedules/extends the 2000ms WinUI 3 `ScrollBarContractDelay` auto-hide timer.
    let schedule_idle_hide = {
        fn arm(delay: Duration, deadline: Stored<Option<Instant>>, active: Signal<bool>) {
            set_timeout(delay, move || {
                let Some(due) = deadline.get() else {
                    return;
                };
                let left = due.saturating_duration_since(now());
                if left.is_zero() {
                    deadline.replace(None);
                    active.set(false);
                } else {
                    arm(left, deadline, active);
                }
            });
        }

        move || {
            if !active.get_untracked() {
                active.set(true);
            }
            let delay = Duration::from_millis(SCROLLBAR_IDLE_HIDE_MS);
            if let Some(due) = now().checked_add(delay)
                && deadline.replace(Some(due)).is_none()
            {
                arm(delay, deadline, active);
            }
        }
    };

    watch_scroll(
        move || target_ref.node(),
        move |event: &ScrollEvent| {
            let prev = metrics.get_untracked();
            let mut next = *event;
            if let Some(prev_ev) = prev.filter(|_| drag_start.get_untracked().is_some()) {
                match axis {
                    Axis::Vertical => next.offset.y = prev_ev.offset.y,
                    Axis::Horizontal => next.offset.x = prev_ev.offset.x,
                }
            }
            metrics.set(Some(next));
            if prev.is_some_and(|p| p.offset != next.offset) {
                schedule_idle_hide();
            }
        },
    );

    let thumb_metrics = computed(move || {
        let ev = metrics.get()?;
        compute_thumb_metrics(
            ev.size.along(axis).0,
            ev.content_size.along(axis).0,
            ev.offset.along(axis).0,
            rail_len.get(),
            SCROLLBAR_MIN_THUMB_LEN,
        )
    });

    let overflows = computed(move || {
        metrics.get().is_some_and(|ev| {
            ev.content_size.along(axis).0 - ev.size.along(axis).0 > SCROLL_OVERFLOW_EPSILON
        })
    });
    let expanded =
        computed(move || overflows.get() && (hovered.get() || drag_start.get().is_some()));
    let visible = computed(move || overflows.get() && (expanded.get() || active.get()));

    // Step arrow helper (clicks step by 40px along the active axis).
    let step_by = move |delta: f32| {
        let Some(cur) = metrics.get_untracked() else {
            return;
        };
        scroll_to_axis(cur.offset.along(axis).0 + delta);
        schedule_idle_hide();
    };

    let (dec_glyph, inc_glyph) = match axis {
        Axis::Vertical => (SegoeGlyph::CaretUpSolid8, SegoeGlyph::CaretDownSolid8),
        Axis::Horizontal => (SegoeGlyph::CaretLeftSolid8, SegoeGlyph::CaretRightSolid8),
    };

    let make_arrow_button = move |glyph: SegoeGlyph, delta: f32| {
        let arrow_hovered = signal(false);
        view()
            .flex_shrink(0.0)
            .items_center()
            .justify_center()
            .map(|v| match axis {
                Axis::Vertical => v
                    .w(px(SCROLLBAR_TRACK_SIZE))
                    .h(px(SCROLLBAR_ARROW_SLOT_LEN)),
                Axis::Horizontal => v
                    .h(px(SCROLLBAR_TRACK_SIZE))
                    .w(px(SCROLLBAR_ARROW_SLOT_LEN)),
            })
            .opacity(move || if expanded.get() { 1.0_f32 } else { 0.0_f32 })
            .transition_opacity()
            .duration(move || {
                if reduce_motion() {
                    0.0
                } else {
                    DURATION_FASTER_MS
                }
            })
            .ease_bezier(x1, y1, x2, y2)
            .pointer_events(move || {
                if expanded.get() {
                    PointerEvents::Auto
                } else {
                    PointerEvents::None
                }
            })
            .on_mouse_enter(move |_: &MouseEvent| arrow_hovered.set(true))
            .on_mouse_leave(move |_: &MouseEvent| arrow_hovered.set(false))
            .on_press(move || step_by(delta))
            .child(
                canvas(move || {
                    let ink = if arrow_hovered.get() {
                        FluentColors::text_secondary()
                    } else {
                        FluentColors::control_strong()
                    };
                    paint_segoe_glyph(glyph, SCROLLBAR_ARROW_GLYPH_SIZE, resolve_color(ink))
                })
                .size(px(SCROLLBAR_ARROW_GLYPH_SIZE))
                .pointer_events(PointerEvents::None),
            )
    };

    // Animated thumb pill (2px collapsed -> 6px expanded over 167ms FAST_OUT_SLOW_IN).
    let thumb_pill = view()
        .rounded_full()
        .transition()
        .duration(move || {
            if reduce_motion() {
                0.0
            } else {
                DURATION_FAST_MS
            }
        })
        .ease_bezier(x1, y1, x2, y2)
        .bg(FluentColors::control_strong())
        .style_with(move |s| {
            let thick = thumb_thickness(expanded.get());
            match axis {
                Axis::Vertical => s.w(px(thick)).h_full(),
                Axis::Horizontal => s.h(px(thick)).w_full(),
            }
        })
        .pointer_events(PointerEvents::None);

    // Positioned thumb hit box (translates directly along rail without lagging transitions).
    let thumb_holder = view()
        .flex_shrink(0.0)
        .style_with(move |s| {
            let is_exp = expanded.get();
            match axis {
                Axis::Vertical => {
                    let s = s.flex_row().w_full();
                    if is_exp {
                        s.justify_center()
                    } else {
                        s.justify_end().pr(px(SPACE_XXS))
                    }
                }
                Axis::Horizontal => {
                    let s = s.flex_col().h_full();
                    if is_exp {
                        s.justify_center()
                    } else {
                        s.justify_end().pb(px(SPACE_XXS))
                    }
                }
            }
        })
        .map(|v| match axis {
            Axis::Vertical => v
                .h(move || Length::from(px(thumb_metrics.get().map_or(0.0, |(_, l)| l))))
                .translate_y(move || {
                    DefiniteLength::from(px(thumb_metrics.get().map_or(0.0, |(p, _)| p)))
                }),
            Axis::Horizontal => v
                .w(move || Length::from(px(thumb_metrics.get().map_or(0.0, |(_, l)| l))))
                .translate_x(move || {
                    DefiniteLength::from(px(thumb_metrics.get().map_or(0.0, |(p, _)| p)))
                }),
        })
        .claim_touches(TouchClaim::on_start().ask(|req: &ClaimRequest| req.claim()))
        .keep_touches(true)
        .on_responder_grant(move |_: &ResponderEvent| {
            let pos = thumb_metrics.get_untracked().map_or(0.0, |(p, _)| p);
            drag_start.set(Some(pos));
            schedule_idle_hide();
        })
        .on_responder_move(move |e: &ResponderEvent| {
            let Some(from_pos) = drag_start.get_untracked() else {
                return;
            };
            let Some(ev) = metrics.get_untracked() else {
                return;
            };
            let rail = rail_len.get_untracked();
            let next_pos = from_pos + e.gesture.delta.along(axis).0;
            let target_off = offset_from_thumb_pos(
                next_pos,
                ev.size.along(axis).0,
                ev.content_size.along(axis).0,
                rail,
                SCROLLBAR_MIN_THUMB_LEN,
            );
            scroll_to_axis(target_off);
        })
        .on_responder_release(move |_: &ResponderEvent| {
            drag_start.set(None);
            schedule_idle_hide();
        })
        .on_responder_terminate(move |_: &ResponderEvent| {
            drag_start.set(None);
            schedule_idle_hide();
        })
        .child(thumb_pill);

    // Rail area between the step arrow buttons: clicking jumps thumb center to pointer & drags.
    let rail = view()
        .flex_1()
        .map(|v| match axis {
            Axis::Vertical => v.flex_col(),
            Axis::Horizontal => v.flex_row(),
        })
        .on_layout(move |frame: &Bounds<Points>| {
            rail_origin.replace(frame.origin);
            rail_len.set(frame.size.along(axis).0);
        })
        .claim_touches(TouchClaim::on_start().ask(|req: &ClaimRequest| req.claim()))
        .keep_touches(true)
        .on_responder_grant(move |e: &ResponderEvent| {
            let Some(ev) = metrics.get_untracked() else {
                return;
            };
            let rail = rail_len.get_untracked();
            let Some((_, len)) = compute_thumb_metrics(
                ev.size.along(axis).0,
                ev.content_size.along(axis).0,
                ev.offset.along(axis).0,
                rail,
                SCROLLBAR_MIN_THUMB_LEN,
            ) else {
                return;
            };
            let along = e.location.along(axis).0 - rail_origin.get().along(axis).0;
            let travel = (rail - len).max(0.0);
            let pos = (along - len * 0.5).clamp(0.0, travel);
            drag_start.set(Some(pos));
            let target_off = offset_from_thumb_pos(
                pos,
                ev.size.along(axis).0,
                ev.content_size.along(axis).0,
                rail,
                SCROLLBAR_MIN_THUMB_LEN,
            );
            scroll_to_axis(target_off);
            schedule_idle_hide();
        })
        .on_responder_move(move |e: &ResponderEvent| {
            let Some(from_pos) = drag_start.get_untracked() else {
                return;
            };
            let Some(ev) = metrics.get_untracked() else {
                return;
            };
            let rail = rail_len.get_untracked();
            let next_pos = from_pos + e.gesture.delta.along(axis).0;
            let target_off = offset_from_thumb_pos(
                next_pos,
                ev.size.along(axis).0,
                ev.content_size.along(axis).0,
                rail,
                SCROLLBAR_MIN_THUMB_LEN,
            );
            scroll_to_axis(target_off);
        })
        .on_responder_release(move |_: &ResponderEvent| {
            drag_start.set(None);
            schedule_idle_hide();
        })
        .on_responder_terminate(move |_: &ResponderEvent| {
            drag_start.set(None);
            schedule_idle_hide();
        })
        .child(thumb_holder);

    let corner_inset = if reserve_corner {
        SCROLLBAR_TRACK_SIZE
    } else {
        0.0
    };

    view()
        .absolute()
        .map(|v| match axis {
            Axis::Vertical => v
                .top(px(0.0))
                .bottom(px(corner_inset))
                .right(px(0.0))
                .w(px(SCROLLBAR_TRACK_SIZE))
                .flex_col(),
            Axis::Horizontal => v
                .left(px(0.0))
                .right(px(corner_inset))
                .bottom(px(0.0))
                .h(px(SCROLLBAR_TRACK_SIZE))
                .flex_row(),
        })
        .rounded(px(RADIUS_LARGE))
        .bg(move || {
            if expanded.get() {
                FluentColors::acrylic_in_app_tint()
            } else {
                AdaptiveColor::TRANSPARENT
            }
        })
        .opacity(move || if visible.get() { 1.0_f32 } else { 0.0_f32 })
        .transition()
        .duration(move || {
            if reduce_motion() {
                0.0
            } else {
                DURATION_FASTER_MS
            }
        })
        .ease_bezier(x1, y1, x2, y2)
        .pointer_events(move || {
            if overflows.get() {
                PointerEvents::Auto
            } else {
                PointerEvents::None
            }
        })
        .accessible(true)
        .role(AccessibilityRole::Scrollbar)
        .accessibility_orientation(Some(axis))
        .on_mouse_enter(move |_: &MouseEvent| {
            hovered.set(true);
            schedule_idle_hide();
        })
        .on_mouse_leave(move |_: &MouseEvent| {
            hovered.set(false);
            schedule_idle_hide();
        })
        .child(make_arrow_button(dec_glyph, -SCROLLBAR_ARROW_STEP_PX))
        .child(rail)
        .child(make_arrow_button(inc_glyph, SCROLLBAR_ARROW_STEP_PX))
}

/// Official Windows 11 Fluent thin / auto-expanding `ScrollView` wrapper.
///
/// Hosts `content` inside a smooth-scrolling `nsh_core::scroll()` container with WinUI 3
/// auto-expanding `2px <-> 6px` overlay scrollbars along [`ScrollDirection::Vertical`],
/// [`ScrollDirection::Horizontal`], or [`ScrollDirection::Both`].
pub fn fluent_scroll_view(
    direction: ScrollDirection,
    content: impl IntoElement,
) -> impl IntoElement {
    match direction {
        ScrollDirection::Vertical => {
            let v_ref = element_ref();
            let scroller = scroll()
                .element_ref(&v_ref)
                .flex_1()
                .w_full()
                .h_full()
                .min_h(px(0.0))
                .scrollbar(ScrollbarSetting::Hidden)
                .smooth_wheel(true)
                .bounces(false)
                .child(content);

            view()
                .relative()
                .flex_1()
                .w_full()
                .h_full()
                .min_w(px(0.0))
                .min_h(px(0.0))
                .child(scroller)
                .child(fluent_overlay_scrollbar(v_ref, Axis::Vertical, false))
        }
        ScrollDirection::Horizontal => {
            let h_ref = element_ref();
            let scroller = scroll()
                .element_ref(&h_ref)
                .horizontal()
                .flex_1()
                .w_full()
                .h_full()
                .min_w(px(0.0))
                .scrollbar(ScrollbarSetting::Hidden)
                .smooth_wheel(true)
                .bounces(false)
                .child(content);

            view()
                .relative()
                .flex_1()
                .w_full()
                .h_full()
                .min_w(px(0.0))
                .min_h(px(0.0))
                .child(scroller)
                .child(fluent_overlay_scrollbar(h_ref, Axis::Horizontal, false))
        }
        ScrollDirection::Both => {
            let v_ref = element_ref();
            let h_ref = element_ref();

            let inner_horizontal = scroll()
                .element_ref(&h_ref)
                .horizontal()
                .w_full()
                .min_w(px(0.0))
                .scrollbar(ScrollbarSetting::Hidden)
                .smooth_wheel(true)
                .bounces(false)
                .child(content);

            let outer_vertical = scroll()
                .element_ref(&v_ref)
                .flex_1()
                .w_full()
                .h_full()
                .min_h(px(0.0))
                .scrollbar(ScrollbarSetting::Hidden)
                .smooth_wheel(true)
                .bounces(false)
                .child(inner_horizontal);

            view()
                .relative()
                .flex_1()
                .w_full()
                .h_full()
                .min_w(px(0.0))
                .min_h(px(0.0))
                .child(outer_vertical)
                .child(fluent_overlay_scrollbar(v_ref, Axis::Vertical, true))
                .child(fluent_overlay_scrollbar(h_ref, Axis::Horizontal, true))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn win11_thumb_thickness_matches_xaml_tokens() {
        assert_eq!(thumb_thickness(false), 2.0);
        assert_eq!(thumb_thickness(true), 6.0);
        assert_eq!(SCROLLBAR_TRACK_SIZE, 12.0);
        assert_eq!(SCROLLBAR_MIN_THUMB_LEN, 30.0);
    }

    #[test]
    fn thumb_metrics_hide_when_content_fits_and_clamp_min_length() {
        // Content fits within viewport -> no scrollbar thumb.
        assert_eq!(compute_thumb_metrics(400.0, 400.0, 0.0, 360.0, 30.0), None);
        assert_eq!(compute_thumb_metrics(400.0, 320.0, 0.0, 360.0, 30.0), None);
        assert_eq!(compute_thumb_metrics(0.0, 1000.0, 0.0, 360.0, 30.0), None);
        assert_eq!(
            compute_thumb_metrics(400.0, f32::NAN, 0.0, 360.0, 30.0),
            None
        );

        // 400px viewport over 1000px content on a 300px rail -> thumb = 120px, travel = 180px.
        let (pos0, len0) = compute_thumb_metrics(400.0, 1000.0, 0.0, 300.0, 30.0).unwrap();
        assert!((len0 - 120.0).abs() < 1e-4);
        assert!((pos0 - 0.0).abs() < 1e-4);

        let (pos_mid, _) = compute_thumb_metrics(400.0, 1000.0, 300.0, 300.0, 30.0).unwrap();
        assert!((pos_mid - 90.0).abs() < 1e-4);

        let (pos_end, _) = compute_thumb_metrics(400.0, 1000.0, 600.0, 300.0, 30.0).unwrap();
        assert!((pos_end - 180.0).abs() < 1e-4);

        // Very long document clamps thumb to min_thumb (30px).
        let (_, min_len) = compute_thumb_metrics(200.0, 100_000.0, 0.0, 300.0, 30.0).unwrap();
        assert!((min_len - 30.0).abs() < 1e-4);
    }

    #[test]
    fn thumb_position_to_offset_round_trips_and_clamps() {
        let viewport = 400.0;
        let content = 1600.0;
        let rail = 360.0;
        let min_thumb = 30.0;

        for &offset in &[0.0_f32, 120.0, 600.0, 1200.0] {
            let (pos, _) =
                compute_thumb_metrics(viewport, content, offset, rail, min_thumb).unwrap();
            let recovered = offset_from_thumb_pos(pos, viewport, content, rail, min_thumb);
            assert!(
                (recovered - offset).abs() < 1e-3,
                "offset={offset}, pos={pos}, recovered={recovered}"
            );
        }

        // Clamping guards out-of-range offsets and NaN.
        assert_eq!(clamp_scroll_offset(-50.0, 400.0, 1000.0), 0.0);
        assert_eq!(clamp_scroll_offset(9999.0, 400.0, 1000.0), 600.0);
        assert_eq!(clamp_scroll_offset(f32::NAN, 400.0, 1000.0), 0.0);
    }
}
