//! Official Microsoft WinUI 3 `RatingControl` (`RatingControl.xaml` &
//! `RatingControl_themeresources.xaml`).
//!
//! Fidelity guarantees:
//! - Horizontal row of `max_rating` stars (`5` default when `0`, clamped to `1..=10`), `20×20px`
//!   hit boxes with `2px` gap (`22px` pitch, `32px` minimum container height matching
//!   `RatingControl.xaml`), rendering crisp `16px` cached `SegoeIcons.ttf` star vectors:
//!   - Unfilled star outline: [`SegoeGlyph::FavoriteStar`] (`U+E734`) in `TextFillColorSecondary`.
//!   - Filled star: [`SegoeGlyph::FavoriteStarFill`] (`U+E735`) in `AccentFillColorDefault`, or
//!     `AccentFillColorSecondary` hover preview across stars `1..=hovered` while pointing.
//! - Exact fractional / half-star Direct2D clipping: for any non-integer rating (e.g. `3.5` in
//!   [`rating_control_readonly`]), `FavoriteStarFill` is clipped strictly to `[0..16 * frac]`
//!   overlaid directly on top of the `FavoriteStar` outline for razor-sharp partial stars.
//! - Interactive clearable behavior: clicking the already-selected integer star resets the value
//!   to `0.0` when `clearable == true`.
//! - Full keyboard accessibility (`Left`/`Right`/`Up`/`Down`, `Home`/`End`, digit keys `0..=9`),
//!   WinUI 3 [`focus_ring`], UIA `Adjustable` (Slider) role, `accessibility_value`, and
//!   `increment`/`decrement` screen-reader actions.

use crate::{
    primitives::{segoe_glyphs::SegoeGlyph, surface::focus_ring},
    tokens::{CONTROL_CORNER_RADIUS, CONTROL_HEIGHT, FluentColors, SPACE_XXS},
};
use nsh_core::{
    AccessibilityActionDef, AccessibilityRole, AccessibilityState, AccessibilityValue, MouseEvent,
    canvas::FillRule,
    element::{Painter, canvas, color as resolve_color, layout_rtl},
    geometry::{Axis, Bounds, Point, Size, px},
    keymap::When,
    prelude::*,
};
use std::rc::Rc;

const DEFAULT_MAX_RATING: u32 = 5;
const MIN_MAX_RATING: u32 = 1;
const MAX_MAX_RATING: u32 = 10;
const STAR_HIT_SIZE: f32 = 20.0;
const STAR_GAP: f32 = SPACE_XXS; // 2px -> 22px pitch
const STAR_GLYPH_SIZE: f32 = 16.0;
const RATING_EPSILON: f64 = 1e-6;

/// Resolves `max_rating`: `0` defaults to `5`, otherwise clamped to `1..=10`.
#[inline]
pub(crate) fn resolve_max_rating(max_rating: u32) -> u32 {
    if max_rating == 0 {
        DEFAULT_MAX_RATING
    } else {
        max_rating.clamp(MIN_MAX_RATING, MAX_MAX_RATING)
    }
}

/// Clamps a rating value into `[0.0, max_rating]`; `NaN` or non-finite values become `0.0`.
#[inline]
pub(crate) fn clamp_rating(value: f64, max_rating: u32) -> f64 {
    let max = f64::from(resolve_max_rating(max_rating));
    if !value.is_finite() {
        0.0
    } else {
        value.clamp(0.0, max)
    }
}

/// Computes the fractional fill `[0.0, 1.0]` for 0-based star `star_idx` at `value`.
///
/// For example, `star_fill_fraction(3.5, 2) == 1.0`, `star_fill_fraction(3.5, 3) == 0.5`,
/// and `star_fill_fraction(3.5, 4) == 0.0`.
#[inline]
pub(crate) fn star_fill_fraction(value: f64, star_idx: usize) -> f32 {
    if !value.is_finite() {
        return 0.0;
    }
    (value - star_idx as f64).clamp(0.0, 1.0) as f32
}

/// Computes the next rating value when clicking 1-based star `clicked_star` (`1..=max_rating`).
///
/// When `clearable == true` and the current rating already matches `clicked_star` (integer),
/// clicking toggles the rating back to `0.0`.
#[inline]
pub(crate) fn next_rating_on_click(
    current: f64,
    clicked_star: u32,
    max_rating: u32,
    clearable: bool,
) -> f64 {
    let max = resolve_max_rating(max_rating);
    let cur = clamp_rating(current, max);
    let target = f64::from(clicked_star.clamp(1, max));
    if clearable && (cur - target).abs() <= RATING_EPSILON {
        0.0
    } else {
        target
    }
}

/// Computes the next rating value for keyboard stepping (`delta = +1` or `-1`).
#[inline]
pub(crate) fn step_rating(current: f64, delta: i32, max_rating: u32, clearable: bool) -> f64 {
    let max = resolve_max_rating(max_rating);
    let cur = clamp_rating(current, max);
    let min_val = if clearable { 0.0 } else { 1.0 };
    if delta > 0 {
        let next = cur.floor() + f64::from(delta);
        next.clamp(min_val, f64::from(max))
    } else if delta < 0 {
        let base = if (cur - cur.round()).abs() <= RATING_EPSILON {
            cur.round()
        } else {
            cur.ceil()
        };
        let next = base + f64::from(delta);
        next.clamp(min_val, f64::from(max))
    } else {
        cur
    }
}

/// Formats a rating value cleanly for UIA screen readers (e.g. `"3.5 out of 5"` or `"0 out of 5"`).
fn format_rating_text(value: f64, max_rating: u32) -> String {
    let clamped = clamp_rating(value, max_rating);
    let rounded = (clamped * 100.0).round() / 100.0;
    let formatted = format!("{rounded:.2}");
    let trimmed = formatted.trim_end_matches('0').trim_end_matches('.');
    let num = if trimmed.is_empty() || trimmed == "-0" {
        "0"
    } else {
        trimmed
    };
    format!("{num} out of {max_rating}")
}

/// Paints a single `16×16` WinUI 3 star with exact fractional Direct2D clipping.
fn paint_star(fill_fraction: f32, is_preview: bool) -> Painter {
    let frac = fill_fraction.clamp(0.0, 1.0);
    let outline_ink = resolve_color(FluentColors::text_secondary());
    let fill_ink = resolve_color(if is_preview {
        FluentColors::accent_secondary()
    } else {
        FluentColors::accent_default()
    });

    let mut p = Painter::new();

    // Paint the unfilled outline whenever the star is not 100% solid.
    if frac < 1.0 - 1e-4 {
        p = p
            .fill_color(outline_ink)
            .fill_path(SegoeGlyph::FavoriteStar.path(), FillRule::NonZero);
    }

    if frac >= 1.0 - 1e-4 {
        p = p
            .fill_color(fill_ink)
            .fill_path(SegoeGlyph::FavoriteStarFill.path(), FillRule::NonZero);
    } else if frac > 1e-4 {
        let clip_w = STAR_GLYPH_SIZE * frac;
        let clip_bounds = Bounds::new(
            Point::new(px(0.0), px(0.0)),
            Size::new(px(clip_w), px(STAR_GLYPH_SIZE)),
        );
        p = p
            .save()
            .begin_path()
            .rect(clip_bounds)
            .clip()
            .fill_color(fill_ink)
            .fill_path(SegoeGlyph::FavoriteStarFill.path(), FillRule::NonZero)
            .restore();
    }

    p
}

/// Official WinUI 3 interactive `RatingControl`.
///
/// Renders `max_rating` stars (`5` default if `0`, clamped `1..=10`), supports hover preview in
/// `AccentFillColorSecondary`, fractional display, optional clear-on-reclick (`clearable`),
/// full keyboard navigation (`Left`/`Right`/`Up`/`Down`/`Home`/`End`/`0..=9`), WinUI 3
/// [`focus_ring`], and UIA `Adjustable` (Slider) semantics.
pub fn rating_control(
    value: impl Fn() -> f64 + 'static,
    max_rating: u32,
    clearable: bool,
    on_change: impl Fn(f64) + 'static,
) -> impl IntoElement {
    let max = resolve_max_rating(max_rating);
    let current = computed(move || clamp_rating(value(), max));
    let on_change: Rc<dyn Fn(f64)> = Rc::new(on_change);

    let hovered_star: Signal<Option<usize>> = signal(None);
    let focused = signal(false);
    let root_ref = element_ref();
    let rtl_sig = root_ref.layout_rtl();
    let mirrored = computed(move || rtl_sig.get().unwrap_or_else(layout_rtl));

    let emit_if_changed: Rc<dyn Fn(f64)> = {
        let on_change = Rc::clone(&on_change);
        Rc::new(move |next: f64| {
            let cur = current.get_untracked();
            if (next - cur).abs() > 1e-9 {
                on_change(next);
            }
        })
    };

    // Keyboard navigation when the rating control holds focus.
    {
        let emit = Rc::clone(&emit_if_changed);
        effect(move || {
            if !focused.get() {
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

            let emit_right = Rc::clone(&emit);
            on_key_with("right", repeat_opts, move |_| {
                let delta = if mirrored.get_untracked() { -1 } else { 1 };
                emit_right(step_rating(current.get_untracked(), delta, max, clearable));
            });

            let emit_left = Rc::clone(&emit);
            on_key_with("left", repeat_opts, move |_| {
                let delta = if mirrored.get_untracked() { 1 } else { -1 };
                emit_left(step_rating(current.get_untracked(), delta, max, clearable));
            });

            let emit_up = Rc::clone(&emit);
            on_key_with("up", repeat_opts, move |_| {
                emit_up(step_rating(current.get_untracked(), 1, max, clearable));
            });

            let emit_down = Rc::clone(&emit);
            on_key_with("down", repeat_opts, move |_| {
                emit_down(step_rating(current.get_untracked(), -1, max, clearable));
            });

            let emit_home = Rc::clone(&emit);
            on_key_with("home", single_opts, move |_| {
                emit_home(if clearable { 0.0 } else { 1.0 });
            });

            let emit_end = Rc::clone(&emit);
            on_key_with("end", single_opts, move |_| {
                emit_end(f64::from(max));
            });

            for digit in 0..=9_u32 {
                let key_name: &'static str = match digit {
                    0 => "0",
                    1 => "1",
                    2 => "2",
                    3 => "3",
                    4 => "4",
                    5 => "5",
                    6 => "6",
                    7 => "7",
                    8 => "8",
                    _ => "9",
                };
                let emit_digit = Rc::clone(&emit);
                on_key_with(key_name, single_opts, move |_| {
                    if digit == 0 {
                        if clearable {
                            emit_digit(0.0);
                        }
                    } else if digit <= max {
                        emit_digit(f64::from(digit));
                    }
                });
            }
        });
    }

    let action = |name: &str| AccessibilityActionDef {
        name: name.into(),
        label: None,
    };
    let a11y_emit = Rc::clone(&emit_if_changed);

    let mut row = view()
        .element_ref(&root_ref)
        .flex_row()
        .items_center()
        .min_h(px(CONTROL_HEIGHT))
        .gap(px(STAR_GAP))
        .rounded(px(CONTROL_CORNER_RADIUS))
        .focusable(true)
        .focus_visible(focus_ring)
        .accessible(true)
        .role(AccessibilityRole::Adjustable)
        .accessibility_orientation(Some(Axis::Horizontal))
        .label("Rating")
        .accessibility_value(move || {
            let val = current.get();
            AccessibilityValue {
                min: Some(if clearable { 0.0 } else { 1.0 }),
                max: Some(max as f32),
                now: Some(val as f32),
                text: Some(format_rating_text(val, max).into()),
                ..Default::default()
            }
        })
        .accessibility_actions(vec![action("increment"), action("decrement")])
        .on_accessibility_action(move |name: &str| match name {
            "increment" => a11y_emit(step_rating(current.get_untracked(), 1, max, clearable)),
            "decrement" => a11y_emit(step_rating(current.get_untracked(), -1, max, clearable)),
            _ => {}
        })
        .on_focus(move || focused.set(true))
        .on_blur(move || focused.set(false))
        .on_mouse_leave(move |_: &MouseEvent| hovered_star.set(None));

    for idx in 0..(max as usize) {
        let star_num = (idx + 1) as u32;
        let emit_click = Rc::clone(&emit_if_changed);
        let star_glyph = canvas(move || {
            if let Some(hover_idx) = hovered_star.get() {
                let frac = if idx <= hover_idx { 1.0 } else { 0.0 };
                paint_star(frac, true)
            } else {
                paint_star(star_fill_fraction(current.get(), idx), false)
            }
        })
        .size(px(STAR_GLYPH_SIZE))
        .pointer_events(PointerEvents::None);

        let star_slot = view()
            .size(px(STAR_HIT_SIZE))
            .flex_shrink(0.0)
            .items_center()
            .justify_center()
            .cursor_pointer()
            .on_mouse_enter(move |_: &MouseEvent| hovered_star.set(Some(idx)))
            .on_press(move || {
                let next = next_rating_on_click(current.get_untracked(), star_num, max, clearable);
                emit_click(next);
            })
            .child(star_glyph);

        row = row.child(star_slot);
    }

    row
}

/// Official WinUI 3 read-only `RatingControl` with exact Direct2D fractional/half-star rendering
/// (e.g. `3.5` renders 3 solid stars, 1 exact half-filled star over outline, and 1 outline star).
pub fn rating_control_readonly(
    value: impl Fn() -> f64 + 'static,
    max_rating: u32,
) -> impl IntoElement {
    let max = resolve_max_rating(max_rating);
    let current = computed(move || clamp_rating(value(), max));

    let mut row = view()
        .flex_row()
        .items_center()
        .min_h(px(CONTROL_HEIGHT))
        .gap(px(STAR_GAP))
        .focusable(false)
        .accessible(true)
        .role(AccessibilityRole::Adjustable)
        .accessibility_orientation(Some(Axis::Horizontal))
        .accessibility_state(AccessibilityState {
            disabled: true,
            ..Default::default()
        })
        .label("Rating")
        .accessibility_value(move || {
            let val = current.get();
            AccessibilityValue {
                min: Some(0.0),
                max: Some(max as f32),
                now: Some(val as f32),
                text: Some(format_rating_text(val, max).into()),
                ..Default::default()
            }
        });

    for idx in 0..(max as usize) {
        let star_glyph = canvas(move || paint_star(star_fill_fraction(current.get(), idx), false))
            .size(px(STAR_GLYPH_SIZE))
            .pointer_events(PointerEvents::None);

        let star_slot = view()
            .size(px(STAR_HIT_SIZE))
            .flex_shrink(0.0)
            .items_center()
            .justify_center()
            .pointer_events(PointerEvents::None)
            .child(star_glyph);

        row = row.child(star_slot);
    }

    row
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn max_rating_and_value_clamping() {
        assert_eq!(STAR_HIT_SIZE, 20.0);
        assert_eq!(STAR_GAP, 2.0);
        assert_eq!(STAR_HIT_SIZE + STAR_GAP, 22.0);
        assert_eq!(resolve_max_rating(0), 5);
        assert_eq!(resolve_max_rating(1), 1);
        assert_eq!(resolve_max_rating(5), 5);
        assert_eq!(resolve_max_rating(10), 10);
        assert_eq!(resolve_max_rating(99), 10);

        assert_eq!(clamp_rating(-2.0, 5), 0.0);
        assert_eq!(clamp_rating(3.5, 5), 3.5);
        assert_eq!(clamp_rating(7.0, 5), 5.0);
        assert_eq!(clamp_rating(f64::NAN, 5), 0.0);
        assert_eq!(clamp_rating(f64::INFINITY, 5), 0.0);
    }

    #[test]
    fn half_star_and_fractional_fill_calculations() {
        // 3.5 out of 5 stars:
        assert_eq!(star_fill_fraction(3.5, 0), 1.0);
        assert_eq!(star_fill_fraction(3.5, 1), 1.0);
        assert_eq!(star_fill_fraction(3.5, 2), 1.0);
        assert!((star_fill_fraction(3.5, 3) - 0.5).abs() < 1e-6);
        assert_eq!(star_fill_fraction(3.5, 4), 0.0);

        // Quarter and three-quarter fractions:
        assert!((star_fill_fraction(1.25, 1) - 0.25).abs() < 1e-6);
        assert!((star_fill_fraction(0.75, 0) - 0.75).abs() < 1e-6);
        assert_eq!(star_fill_fraction(f64::NAN, 0), 0.0);
    }

    #[test]
    fn clearable_toggle_and_keyboard_stepping_math() {
        // Clearable: clicking already selected star clears to 0.0.
        assert_eq!(next_rating_on_click(3.0, 3, 5, true), 0.0);
        assert_eq!(next_rating_on_click(3.0, 4, 5, true), 4.0);
        // Fractional 3.5 clicking star 3 selects integer 3.0 rather than clearing.
        assert_eq!(next_rating_on_click(3.5, 3, 5, true), 3.0);
        // Non-clearable: clicking selected star keeps it selected.
        assert_eq!(next_rating_on_click(3.0, 3, 5, false), 3.0);

        // Keyboard stepping:
        assert_eq!(step_rating(0.0, 1, 5, true), 1.0);
        assert_eq!(step_rating(3.5, 1, 5, true), 4.0);
        assert_eq!(step_rating(5.0, 1, 5, true), 5.0);
        assert_eq!(step_rating(3.5, -1, 5, true), 3.0);
        assert_eq!(step_rating(1.0, -1, 5, true), 0.0);
        assert_eq!(step_rating(1.0, -1, 5, false), 1.0);
        assert_eq!(format_rating_text(3.5, 5), "3.5 out of 5");
        assert_eq!(format_rating_text(4.0, 5), "4 out of 5");
    }
}
