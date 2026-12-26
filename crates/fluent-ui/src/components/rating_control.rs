//! Official Microsoft WinUI 3 `RatingControl` (`RatingControl.xaml`,
//! `RatingControl_themeresources.xaml`, and `RatingControl.cpp`).
//!
//! Fidelity guarantees:
//! - Horizontal row of `max_rating` stars (`5` default when `0`, clamped to `1..=10`), `16px`
//!   cached `SegoeIcons.ttf` star vectors with `8px` spacing (`RatingControlItemSpacing = 8.0`),
//!   `24px` pitch, star 1 flush at `x = 0` (`stars_row_width(5) = 5 * 16 + 4 * 8 = 112px`), and
//!   `32px` container height (`MinHeight = 32.0` matching `RatingControl.xaml`) giving generous
//!   vertical headroom for hover bloom with zero clipping:
//!   - Unfilled star outline: [`SegoeGlyph::FavoriteStar`] (`U+E734`) in `TextFillColorSecondary`.
//!   - Filled star (rest): [`SegoeGlyph::FavoriteStarFill`] (`U+E735`) in `AccentFillColorDefault`.
//!   - Hover preview while unset (`current == 0.0`, `PointerOverUnselected`): `FavoriteStar`
//!     outline in `TextFillColorSecondary` plus `FavoriteStarFill` in
//!     `ControlAltFillColorTertiary` (`RatingControl_themeresources.xaml:8-9`).
//!   - Hover preview while set (`current > 0.0`, `PointerOverSet`): `AccentFillColorDefault`
//!     across stars `1..=hovered`.
//!   - Clear-preview (`clearable == true`): hovering the already-selected integer star previews
//!     `0.0` (all stars unfilled outline, matching `RatingControl.cpp`).
//!   - Hover scale bloom (`RatingControl.cpp:19,379`): pointed star scales smoothly to `1.6×`
//!     (`25.6px` inside `32px` height) with subtle `1.15×` neighbor bloom on `±1` adjacent stars
//!     over `83ms` `ControlFastOutSlowIn` (`0ms` under `reduce_motion()`).
//!   - Pressed feedback: `AccentFillColorTertiary` (when set) or `ControlAltFillColorQuarternary`
//!     over outline (when unset) with subtle GPU press squish (`0.9375×`), cancelling cleanly if
//!     the pointer drags off the star or leaves the star strip.
//! - Exact fractional / half-star Direct2D clipping (LTR & RTL): for any non-integer rating (e.g.
//!   `3.5` in [`rating_control_readonly`]), `FavoriteStarFill` is clipped strictly to
//!   `[0..16 * frac]` (LTR) or `[16 * (1 - frac)..16]` (RTL) directly atop the `FavoriteStar`
//!   outline in the same `16×16` em-box with zero horizontal misalignment.
//! - Performance: each star reads a normalized per-star `Memo<StarRenderState>` and
//!   `Memo<StarScaleState>` so hover/value transitions only repaint stars whose rendered fill or
//!   tone actually changed, with zero per-hover Taffy relayout and zero leaked effects.
//! - Interactive clearable behavior: clicking the already-selected integer star resets the value
//!   to `0.0` (and clears hover preview immediately) when `clearable == true`.
//! - Full keyboard accessibility (`Left`/`Right`/`Up`/`Down`, `Home`/`End`, digit keys `0..=9`,
//!   plus `Delete`/`Backspace` clear when `clearable`), WinUI 3 `FocusVisualMargin` [`focus_ring`]
//!   adorner with horizontal/vertical breathing room, UIA `Adjustable` (Slider) role,
//!   `accessibility_value`, and `increment`/`decrement` screen-reader actions.

use crate::{
    primitives::{segoe_glyphs::SegoeGlyph, surface::focus_ring},
    tokens::{
        CONTROL_CORNER_RADIUS, CONTROL_HEIGHT, DURATION_FASTER_MS, FAST_OUT_SLOW_IN, FluentColors,
        SPACE_S, SPACE_S_NUDGE,
    },
};
use nsh_core::{
    AccessibilityActionDef, AccessibilityRole, AccessibilityState, AccessibilityValue, MouseEvent,
    canvas::FillRule,
    element::{AdaptiveColor, Painter, canvas, color as resolve_color, layout_rtl},
    geometry::{Axis, Bounds, Point, Points, Size, px},
    keymap::When,
    prelude::*,
};
use std::rc::Rc;

const DEFAULT_MAX_RATING: u32 = 5;
const MIN_MAX_RATING: u32 = 1;
const MAX_MAX_RATING: u32 = 10;
const STAR_GLYPH_SIZE: f32 = 16.0;
/// WinUI 3 `RatingControlItemSpacing = 8.0` (`RatingControl_themeresources.xaml:41`).
const STAR_GAP: f32 = SPACE_S;
/// Exact WinUI 3 center-to-center star pitch (`16.0 + 8.0 = 24.0 DIP`).
const STAR_PITCH: f32 = STAR_GLYPH_SIZE + STAR_GAP;
/// Full `32px` interactive hit-box height giving headroom for `1.6×` (`25.6px`) hover bloom.
const STAR_SLOT_HEIGHT: f32 = CONTROL_HEIGHT;
/// Horizontal `FocusVisualMargin` outset (`6px` breathing room outside flush-left/right stars).
const RATING_FOCUS_MARGIN_X: f32 = SPACE_S_NUDGE;
/// WinUI 3 hover bloom scale on the pointed star (`0.8 / 0.5 = 1.6×`, `16 * 1.6 = 25.6px <= 32px`).
const STAR_HOVER_SCALE: f32 = 1.6;
/// Subtle WinUI 3 neighbor bloom scale on `±1` adjacent stars (`16 * 1.15 = 18.4px`).
const STAR_NEIGHBOR_HOVER_SCALE: f32 = 1.15;
/// Subtle press scale on the pressed star (`16 * 0.9375 = 15px`).
const STAR_PRESS_SCALE: f32 = 0.9375;
const RATING_EPSILON: f64 = 1e-6;
/// Fixed-point basis points (`10_000 = 1.0`) for exact `Eq` star fill memoization.
const FULL_FILL_BPS: u16 = 10_000;

/// Resolves `max_rating`: `0` defaults to `5`, otherwise clamped to `1..=10`.
#[inline]
pub(crate) fn resolve_max_rating(max_rating: u32) -> u32 {
    if max_rating == 0 {
        DEFAULT_MAX_RATING
    } else {
        max_rating.clamp(MIN_MAX_RATING, MAX_MAX_RATING)
    }
}

/// Computes the exact horizontal visual span of the star strip
/// (`max * 16 + (max - 1) * 8` px = `112.0` for 5 stars, flush-left at `x = 0` with `24px` pitch).
#[inline]
pub(crate) fn stars_row_width(max_rating: u32) -> f32 {
    let max = resolve_max_rating(max_rating) as f32;
    max * STAR_GLYPH_SIZE + (max - 1.0) * STAR_GAP
}

/// Computes the gap-free Voronoi interactive slot width for 0-based star `idx` out of `max`
/// stars so star `0` sits flush at `x = 0`, every star center sits at exact `24px` pitch, and
/// moving/clicking inside the `8px` inter-star spacing never hits a dead zone.
#[inline]
fn star_slot_width(idx: usize, max: u32) -> f32 {
    let max = max as usize;
    if max <= 1 {
        STAR_GLYPH_SIZE
    } else if idx == 0 || idx + 1 == max {
        STAR_GLYPH_SIZE + STAR_GAP * 0.5
    } else {
        STAR_PITCH
    }
}

/// Clamps a rating value into `[0.0, max_rating]`; `NaN` or non-finite values become `0.0`,
/// and `-0.0` is normalized to `+0.0`.
#[inline]
pub(crate) fn clamp_rating(value: f64, max_rating: u32) -> f64 {
    let max = f64::from(resolve_max_rating(max_rating));
    if !value.is_finite() {
        0.0
    } else {
        let clamped = value.clamp(0.0, max);
        if clamped == 0.0 { 0.0 } else { clamped }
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
///
/// Matches WinUI 3 `RatingControl::ChangeRatingBy` / `SetRatingTo`: decrementing an already
/// unset (`0.0`) rating keeps it unset (`0.0`) rather than jumping up to `1.0` when
/// `clearable == false`.
#[inline]
pub(crate) fn step_rating(current: f64, delta: i32, max_rating: u32, clearable: bool) -> f64 {
    let max = resolve_max_rating(max_rating);
    let cur = clamp_rating(current, max);
    let min_val = if clearable { 0.0 } else { 1.0 };
    if delta > 0 {
        let base = if (cur - cur.round()).abs() <= RATING_EPSILON {
            cur.round()
        } else {
            cur.floor()
        };
        let next = base + f64::from(delta);
        next.clamp(min_val, f64::from(max))
    } else if delta < 0 {
        if cur <= RATING_EPSILON {
            return 0.0;
        }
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
    let max = resolve_max_rating(max_rating);
    let clamped = clamp_rating(value, max);
    let rounded = (clamped * 100.0).round() / 100.0;
    let formatted = format!("{rounded:.2}");
    let trimmed = formatted.trim_end_matches('0').trim_end_matches('.');
    let num = if trimmed.is_empty() || trimmed == "-0" {
        "0"
    } else {
        trimmed
    };
    format!("{num} out of {max}")
}

/// Visual fill tone of a filled/partial star.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum StarVisualTone {
    /// Committed rating (`AccentFillColorDefault`).
    Rest,
    /// Pointer hover preview while already set (`PointerOverSet` = `AccentFillColorDefault`).
    PreviewSet,
    /// Pointer hover preview while unset (`PointerOverUnselected` = `ControlAltFillColorTertiary`
    /// layered atop `FavoriteStar` outline).
    PreviewUnselected,
    /// Active pointer press feedback while set (`AccentFillColorTertiary`).
    Pressed,
    /// Active pointer press feedback while unset (`ControlAltFillColorQuarternary` layered atop
    /// `FavoriteStar` outline).
    PressedUnselected,
}

impl StarVisualTone {
    #[inline]
    fn fill_color(self) -> AdaptiveColor {
        match self {
            Self::Rest | Self::PreviewSet => FluentColors::accent_default(),
            Self::PreviewUnselected => FluentColors::control_alt_tertiary(),
            Self::Pressed => FluentColors::accent_tertiary(),
            Self::PressedUnselected => FluentColors::control_alt_quarternary(),
        }
    }

    /// Returns `true` when the translucent neutral hover/press fill must preserve the
    /// `FavoriteStar` outline underneath (matching WinUI 3's two-layer `RatingControl.xaml`).
    #[inline]
    const fn keeps_outline(self) -> bool {
        matches!(self, Self::PreviewUnselected | Self::PressedUnselected)
    }
}

/// Normalized per-star canvas state stored in a `Memo` so hover/value changes only repaint
/// stars whose rendered fill or color tone actually changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct StarRenderState {
    /// Quantized fill fraction in `0..=10_000` (`0` = outline only, `10_000` = solid fill).
    fill_bps: u16,
    /// Fill color tone (normalized to [`StarVisualTone::Rest`] whenever `fill_bps == 0`).
    tone: StarVisualTone,
    /// Whether a partial clip aligns to the right edge (`true` only for RTL fractional stars).
    rtl_partial: bool,
}

/// Quantizes a `[0.0, 1.0]` fill fraction to `0..=10_000` basis points.
#[inline]
fn quantize_fill_bps(frac: f32) -> u16 {
    if !frac.is_finite() || frac <= 1e-4 {
        0
    } else if frac >= 1.0 - 1e-4 {
        FULL_FILL_BPS
    } else {
        (frac * f32::from(FULL_FILL_BPS))
            .round()
            .clamp(1.0, f32::from(FULL_FILL_BPS - 1)) as u16
    }
}

/// Returns `true` when hovering 0-based `hover_idx` previews clearing a `clearable` integer
/// rating back to `0.0` (matching WinUI 3 `RatingControl.cpp`).
#[inline]
fn is_clear_preview(current: f64, hover_idx: usize, clearable: bool) -> bool {
    clearable && (current - (hover_idx + 1) as f64).abs() <= RATING_EPSILON
}

/// Resolves the normalized [`StarRenderState`] for 0-based `star_idx`.
#[inline]
fn resolve_star_render_state(
    current: f64,
    star_idx: usize,
    hovered_star: Option<usize>,
    pressed_star: Option<usize>,
    clearable: bool,
    mirrored: bool,
) -> StarRenderState {
    let (frac, raw_tone) = if let Some(hover_idx) = hovered_star {
        if is_clear_preview(current, hover_idx, clearable) {
            (0.0, StarVisualTone::Rest)
        } else {
            let frac = if star_idx <= hover_idx { 1.0 } else { 0.0 };
            let is_unset = current <= RATING_EPSILON;
            let is_pressed = pressed_star == Some(hover_idx);
            let tone = match (is_unset, is_pressed) {
                (true, false) => StarVisualTone::PreviewUnselected,
                (true, true) => StarVisualTone::PressedUnselected,
                (false, false) => StarVisualTone::PreviewSet,
                (false, true) => StarVisualTone::Pressed,
            };
            (frac, tone)
        }
    } else {
        (star_fill_fraction(current, star_idx), StarVisualTone::Rest)
    };

    let fill_bps = quantize_fill_bps(frac);
    let tone = if fill_bps == 0 {
        StarVisualTone::Rest
    } else {
        raw_tone
    };
    let rtl_partial = mirrored && fill_bps > 0 && fill_bps < FULL_FILL_BPS;
    StarRenderState {
        fill_bps,
        tone,
        rtl_partial,
    }
}

/// Per-star GPU transform state for WinUI 3 hover bloom, subtle `±1` neighbor bloom, and press
/// squish.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum StarScaleState {
    Rest,
    NeighborHover,
    Hover,
    Pressed,
}

impl StarScaleState {
    #[inline]
    const fn scale(self) -> f32 {
        match self {
            Self::Rest => 1.0,
            Self::NeighborHover => STAR_NEIGHBOR_HOVER_SCALE,
            Self::Hover => STAR_HOVER_SCALE,
            Self::Pressed => STAR_PRESS_SCALE,
        }
    }
}

#[inline]
fn resolve_star_scale_state(
    star_idx: usize,
    hovered_star: Option<usize>,
    pressed_star: Option<usize>,
) -> StarScaleState {
    if let Some(hover_idx) = hovered_star {
        if star_idx == hover_idx {
            if pressed_star == Some(star_idx) {
                StarScaleState::Pressed
            } else {
                StarScaleState::Hover
            }
        } else if star_idx.abs_diff(hover_idx) == 1 {
            StarScaleState::NeighborHover
        } else {
            StarScaleState::Rest
        }
    } else {
        StarScaleState::Rest
    }
}

/// Computes the exact Direct2D clip rectangle for a partial star (`0 < fill_bps < 10_000`)
/// in LTR (`[0..clip_w]`) or RTL (`[16 - clip_w..16]`).
#[inline]
fn star_clip_bounds(fill_bps: u16, rtl_partial: bool) -> Option<Bounds<Points>> {
    if fill_bps == 0 || fill_bps >= FULL_FILL_BPS {
        return None;
    }
    let frac = f32::from(fill_bps) / f32::from(FULL_FILL_BPS);
    let clip_w = STAR_GLYPH_SIZE * frac;
    let clip_x = if rtl_partial {
        STAR_GLYPH_SIZE - clip_w
    } else {
        0.0
    };
    Some(Bounds::new(
        Point::new(px(clip_x), px(0.0)),
        Size::new(px(clip_w), px(STAR_GLYPH_SIZE)),
    ))
}

/// Paints a single `16×16` WinUI 3 star with exact fractional Direct2D clipping (LTR & RTL).
fn paint_star(state: StarRenderState) -> Painter {
    let mut p = Painter::new();

    if state.fill_bps >= FULL_FILL_BPS {
        if state.tone.keeps_outline() {
            let outline_ink = resolve_color(FluentColors::text_secondary());
            p = p
                .fill_color(outline_ink)
                .fill_path(SegoeGlyph::FavoriteStar.path(), FillRule::NonZero);
        }
        let fill_ink = resolve_color(state.tone.fill_color());
        return p
            .fill_color(fill_ink)
            .fill_path(SegoeGlyph::FavoriteStarFill.path(), FillRule::NonZero);
    }

    // Paint the unfilled outline whenever the star is empty or partially filled.
    let outline_ink = resolve_color(FluentColors::text_secondary());
    p = p
        .fill_color(outline_ink)
        .fill_path(SegoeGlyph::FavoriteStar.path(), FillRule::NonZero);

    if let Some(clip_bounds) = star_clip_bounds(state.fill_bps, state.rtl_partial) {
        let fill_ink = resolve_color(state.tone.fill_color());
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
/// Renders `max_rating` stars (`5` default if `0`, clamped `1..=10`) with exact `8px` spacing /
/// `24px` pitch flush at `x = 0`, supports WinUI 3 `PointerOverUnselected`
/// (`ControlAltFillColorTertiary` + outline) and `PointerOverSet` (`AccentFillColorDefault`)
/// hover preview, clear-preview when hovering the selected star with `clearable == true`, smooth
/// `1.6×` / `1.15×` GPU bloom honoring `reduce_motion()`, fractional display (LTR & RTL), full
/// keyboard navigation (`Left`/`Right`/`Up`/`Down`, `Home`/`End`, `0..=9`, plus
/// `Delete`/`Backspace` clear when `clearable`), WinUI 3 [`focus_ring`] adorner, and UIA
/// `Adjustable` (Slider) semantics.
pub fn rating_control(
    value: impl Fn() -> f64 + 'static,
    max_rating: u32,
    clearable: bool,
    on_change: impl Fn(f64) + 'static,
) -> impl IntoElement {
    let (x1, y1, x2, y2) = FAST_OUT_SLOW_IN;
    let max = resolve_max_rating(max_rating);
    let row_width = stars_row_width(max);
    let current = computed(move || clamp_rating(value(), max));
    let on_change: Rc<dyn Fn(f64)> = Rc::new(on_change);

    let hovered_star: Signal<Option<usize>> = signal(None);
    let pressed_star: Signal<Option<usize>> = signal(None);
    let focused = signal(false);
    let root_ref = element_ref();
    let rtl_sig = root_ref.layout_rtl();
    let mirrored = computed(move || rtl_sig.get().unwrap_or_else(layout_rtl));

    let faster_ms = move || {
        if reduce_motion() {
            0.0
        } else {
            DURATION_FASTER_MS
        }
    };

    let emit_if_changed: Rc<dyn Fn(f64)> = {
        let on_change = Rc::clone(&on_change);
        Rc::new(move |next: f64| {
            let clamped = clamp_rating(next, max);
            let cur = current.get_untracked();
            if (clamped - cur).abs() > 1e-9 {
                on_change(clamped);
            }
        })
    };

    // Keyboard navigation when the rating control holds focus. Every `on_key_with` registration
    // attaches an automatic cleanup hook to this effect's owner, so blur/unmount leaks nothing.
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

            if clearable {
                let emit_delete = Rc::clone(&emit);
                on_key_with("delete", single_opts, move |_| {
                    emit_delete(0.0);
                });

                let emit_backspace = Rc::clone(&emit);
                on_key_with("backspace", single_opts, move |_| {
                    emit_backspace(0.0);
                });
            }

            for digit in 0..=9_u32 {
                if (digit == 0 && !clearable) || digit > max {
                    continue;
                }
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
                    emit_digit(f64::from(digit));
                });
            }
        });
    }

    let action = |name: &str| AccessibilityActionDef {
        name: name.into(),
        label: None,
    };
    let a11y_emit = Rc::clone(&emit_if_changed);

    // Exact `row_width × 32px` star strip using gap-free Voronoi slots (`20/24/.../24/20`) so
    // star 0 sits flush at `x = 0`, every star center sits at exact `24px` pitch (`8px` gap
    // between `16px` glyphs), `1.6×` (`25.6px`) hover bloom has full vertical headroom inside
    // `32px`, and hovering across the `8px` inter-star gap never drops preview or clicks.
    let mut stars_row = view()
        .flex_row()
        .items_center()
        .w(px(row_width))
        .h(px(STAR_SLOT_HEIGHT))
        .on_mouse_leave(move |_: &MouseEvent| hovered_star.set(None));

    for idx in 0..(max as usize) {
        let star_num = (idx + 1) as u32;
        let emit_click = Rc::clone(&emit_if_changed);

        let star_state = computed(move || {
            resolve_star_render_state(
                current.get(),
                idx,
                hovered_star.get(),
                pressed_star.get(),
                clearable,
                mirrored.get(),
            )
        });
        let star_scale =
            computed(move || resolve_star_scale_state(idx, hovered_star.get(), pressed_star.get()));

        let star_glyph = canvas(move || paint_star(star_state.get()))
            .size(px(STAR_GLYPH_SIZE))
            .origin_center()
            .pointer_events(PointerEvents::None)
            .transition_transform()
            .duration(faster_ms)
            .ease_bezier(x1, y1, x2, y2)
            .scale(move || star_scale.get().scale());

        let slot_w = star_slot_width(idx, max);
        let mut star_slot = view()
            .flex_row()
            .w(px(slot_w))
            .h(px(STAR_SLOT_HEIGHT))
            .flex_shrink(0.0)
            .items_center()
            .cursor_pointer();
        star_slot = if max <= 1 {
            star_slot.justify_center()
        } else if idx == 0 {
            star_slot.justify_start()
        } else if idx + 1 == max as usize {
            star_slot.justify_end()
        } else {
            star_slot.justify_center()
        };
        let star_slot = star_slot
            .on_mouse_enter(move |_: &MouseEvent| hovered_star.set(Some(idx)))
            .on_press_down(move |_: &()| pressed_star.set(Some(idx)))
            .on_press_up(move |_: &()| {
                if pressed_star.get_untracked() == Some(idx) {
                    pressed_star.set(None);
                }
            })
            .on_press(move || {
                let prev = current.get_untracked();
                let next = next_rating_on_click(prev, star_num, max, clearable);
                if next == 0.0 && prev > 0.0 {
                    hovered_star.set(None);
                }
                emit_click(next);
            })
            .child(star_glyph);

        stars_row = stars_row.child(star_slot);
    }

    // WinUI 3 `FocusVisualMargin`-style outer keyboard focus ring adorner giving balanced
    // breathing room (`6px` horizontal, `8px` vertical from the `16px` star glyphs) without
    // shifting star alignment inside form columns.
    let focus_visual = view()
        .absolute()
        .left(px(-RATING_FOCUS_MARGIN_X))
        .right(px(-RATING_FOCUS_MARGIN_X))
        .top(px(0.0))
        .bottom(px(0.0))
        .rounded(px(CONTROL_CORNER_RADIUS))
        .pointer_events(PointerEvents::None)
        .group_focus_visible(focus_ring);

    view()
        .element_ref(&root_ref)
        .relative()
        .group()
        .flex_row()
        .items_center()
        .w(px(row_width))
        .min_h(px(CONTROL_HEIGHT))
        .flex_shrink(0.0)
        .rounded(px(CONTROL_CORNER_RADIUS))
        .focusable(true)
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
        .on_mouse_leave(move |_: &MouseEvent| hovered_star.set(None))
        .child(focus_visual)
        .child(stars_row)
}

/// Official WinUI 3 read-only `RatingControl` with exact Direct2D fractional/half-star rendering
/// in both LTR and RTL (e.g. `3.5` renders 3 solid stars, 1 exact half-filled star over outline,
/// and 1 outline star).
pub fn rating_control_readonly(
    value: impl Fn() -> f64 + 'static,
    max_rating: u32,
) -> impl IntoElement {
    let max = resolve_max_rating(max_rating);
    let row_width = stars_row_width(max);
    let current = computed(move || clamp_rating(value(), max));
    let root_ref = element_ref();
    let rtl_sig = root_ref.layout_rtl();
    let mirrored = computed(move || rtl_sig.get().unwrap_or_else(layout_rtl));

    let mut row = view()
        .element_ref(&root_ref)
        .flex_row()
        .items_center()
        .w(px(row_width))
        .min_h(px(CONTROL_HEIGHT))
        .flex_shrink(0.0)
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
        let star_state = computed(move || {
            resolve_star_render_state(current.get(), idx, None, None, false, mirrored.get())
        });
        let star_glyph = canvas(move || paint_star(star_state.get()))
            .size(px(STAR_GLYPH_SIZE))
            .pointer_events(PointerEvents::None);

        let star_slot = view()
            .w(px(STAR_GLYPH_SIZE))
            .h(px(STAR_SLOT_HEIGHT))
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
    fn max_rating_geometry_and_value_clamping() {
        assert_eq!(STAR_GLYPH_SIZE, 16.0);
        assert_eq!(STAR_GAP, 8.0);
        assert_eq!(STAR_PITCH, 24.0);
        assert_eq!(STAR_SLOT_HEIGHT, 32.0);
        assert_eq!(RATING_FOCUS_MARGIN_X, 6.0);
        const {
            assert!(STAR_GLYPH_SIZE * STAR_HOVER_SCALE <= STAR_SLOT_HEIGHT);
            assert!(
                STAR_GLYPH_SIZE * (STAR_HOVER_SCALE + STAR_NEIGHBOR_HOVER_SCALE) * 0.5 < STAR_PITCH
            );
            assert!(STAR_PRESS_SCALE < 1.0 && STAR_HOVER_SCALE > STAR_NEIGHBOR_HOVER_SCALE);
            assert!(STAR_NEIGHBOR_HOVER_SCALE > 1.0);
        }

        assert_eq!(resolve_max_rating(0), 5);
        assert_eq!(resolve_max_rating(1), 1);
        assert_eq!(resolve_max_rating(5), 5);
        assert_eq!(resolve_max_rating(10), 10);
        assert_eq!(resolve_max_rating(99), 10);

        // Exact WinUI 3 `16px` glyph + `8px` spacing = `24px` pitch, flush left (`112.0` for 5).
        assert_eq!(stars_row_width(0), 112.0);
        assert_eq!(stars_row_width(1), 16.0);
        assert_eq!(stars_row_width(5), 112.0);
        assert_eq!(stars_row_width(10), 232.0);
        assert_eq!(stars_row_width(99), 232.0);

        // Gap-free Voronoi slot widths sum exactly to `stars_row_width(max)` for all valid maxes.
        for max in 1..=10 {
            let sum: f32 = (0..(max as usize))
                .map(|idx| star_slot_width(idx, max))
                .sum();
            assert_eq!(sum, stars_row_width(max));
        }

        assert_eq!(clamp_rating(-2.0, 5), 0.0);
        let neg_zero = clamp_rating(-0.0, 5);
        assert_eq!(neg_zero, 0.0);
        assert!(!neg_zero.is_sign_negative());
        assert_eq!(clamp_rating(3.5, 5), 3.5);
        assert_eq!(clamp_rating(7.0, 5), 5.0);
        assert_eq!(clamp_rating(f64::NAN, 5), 0.0);
        assert_eq!(clamp_rating(f64::INFINITY, 5), 0.0);
        assert_eq!(clamp_rating(f64::NEG_INFINITY, 5), 0.0);
    }

    #[test]
    fn half_star_and_fractional_clipping_ltr_and_rtl() {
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
        assert_eq!(star_fill_fraction(f64::NEG_INFINITY, 0), 0.0);

        // Exact Direct2D clip bounds (LTR & RTL):
        assert_eq!(star_clip_bounds(0, false), None);
        assert_eq!(star_clip_bounds(FULL_FILL_BPS, false), None);
        assert_eq!(star_clip_bounds(FULL_FILL_BPS, true), None);

        let ltr_half = star_clip_bounds(5_000, false).expect("half-star must clip");
        assert_eq!(ltr_half.origin.x.0, 0.0);
        assert_eq!(ltr_half.origin.y.0, 0.0);
        assert_eq!(ltr_half.size.width.0, 8.0);
        assert_eq!(ltr_half.size.height.0, 16.0);

        let rtl_half = star_clip_bounds(5_000, true).expect("RTL half-star must clip");
        assert_eq!(rtl_half.origin.x.0, 8.0);
        assert_eq!(rtl_half.origin.y.0, 0.0);
        assert_eq!(rtl_half.size.width.0, 8.0);
        assert_eq!(rtl_half.size.height.0, 16.0);

        let ltr_quarter = star_clip_bounds(2_500, false).expect("quarter-star must clip");
        assert_eq!(ltr_quarter.origin.x.0, 0.0);
        assert_eq!(ltr_quarter.size.width.0, 4.0);

        let rtl_quarter = star_clip_bounds(2_500, true).expect("RTL quarter-star must clip");
        assert_eq!(rtl_quarter.origin.x.0, 12.0);
        assert_eq!(rtl_quarter.size.width.0, 4.0);
    }

    #[test]
    fn hover_press_tones_scale_and_repaint_isolation() {
        assert_eq!(
            StarVisualTone::Rest.fill_color(),
            FluentColors::accent_default()
        );
        assert_eq!(
            StarVisualTone::PreviewSet.fill_color(),
            FluentColors::accent_default()
        );
        assert_eq!(
            StarVisualTone::PreviewUnselected.fill_color(),
            FluentColors::control_alt_tertiary()
        );
        assert!(StarVisualTone::PreviewUnselected.keeps_outline());
        assert!(!StarVisualTone::PreviewSet.keeps_outline());
        assert_eq!(
            StarVisualTone::Pressed.fill_color(),
            FluentColors::accent_tertiary()
        );
        assert_eq!(
            StarVisualTone::PressedUnselected.fill_color(),
            FluentColors::control_alt_quarternary()
        );
        assert!(StarVisualTone::PressedUnselected.keeps_outline());

        // Moving hover from star 2 to star 3 (while current == 3.0, non-clearable) changes ONLY
        // star 3's render state so stars 0, 1, 2, 4 skip canvas repaints.
        let at_2: Vec<_> = (0..5)
            .map(|i| resolve_star_render_state(3.0, i, Some(2), None, false, false))
            .collect();
        let at_3: Vec<_> = (0..5)
            .map(|i| resolve_star_render_state(3.0, i, Some(3), None, false, false))
            .collect();
        assert_eq!(at_2[0], at_3[0]);
        assert_eq!(at_2[1], at_3[1]);
        assert_eq!(at_2[2], at_3[2]);
        assert_ne!(at_2[3], at_3[3]);
        assert_eq!(at_2[4], at_3[4]);
        assert_eq!(at_3[3].tone, StarVisualTone::PreviewSet);

        // Hovering while unset (`current == 0.0`, `PointerOverUnselected`) uses neutral
        // `ControlAltFillColorTertiary` on stars `0..=hover` and leaves empty stars untouched.
        let rest_empty: Vec<_> = (0..5)
            .map(|i| resolve_star_render_state(0.0, i, None, None, true, false))
            .collect();
        let hover_0: Vec<_> = (0..5)
            .map(|i| resolve_star_render_state(0.0, i, Some(0), None, true, false))
            .collect();
        assert_eq!(hover_0[0].fill_bps, FULL_FILL_BPS);
        assert_eq!(hover_0[0].tone, StarVisualTone::PreviewUnselected);
        assert_eq!(rest_empty[1..], hover_0[1..]);

        // Clear-preview (`clearable == true`): hovering the already-selected integer star (star 4
        // when `current == 4.0`) previews `0.0` (all 5 stars unfilled outline).
        let clear_preview: Vec<_> = (0..5)
            .map(|i| resolve_star_render_state(4.0, i, Some(3), None, true, false))
            .collect();
        assert!(
            clear_preview
                .iter()
                .all(|s| s.fill_bps == 0 && s.tone == StarVisualTone::Rest)
        );
        // Hovering another star (star 3 when `current == 4.0`) previews `3.0` in `PreviewSet`.
        let other_star: Vec<_> = (0..5)
            .map(|i| resolve_star_render_state(4.0, i, Some(2), None, true, false))
            .collect();
        assert_eq!(other_star[2].fill_bps, FULL_FILL_BPS);
        assert_eq!(other_star[2].tone, StarVisualTone::PreviewSet);
        assert_eq!(other_star[3].fill_bps, 0);
        // When `clearable == false`, hovering the selected star keeps it filled in `PreviewSet`.
        let non_clearable = resolve_star_render_state(4.0, 3, Some(3), None, false, false);
        assert_eq!(non_clearable.fill_bps, FULL_FILL_BPS);
        assert_eq!(non_clearable.tone, StarVisualTone::PreviewSet);

        // Active press on hovered star 2 uses Pressed (`accent_tertiary`) when set, and
        // PressedUnselected (`control_alt_quarternary`) when unset.
        let pressed_2 = resolve_star_render_state(1.0, 2, Some(2), Some(2), true, false);
        assert_eq!(pressed_2.fill_bps, FULL_FILL_BPS);
        assert_eq!(pressed_2.tone, StarVisualTone::Pressed);
        let pressed_unset = resolve_star_render_state(0.0, 2, Some(2), Some(2), true, false);
        assert_eq!(pressed_unset.fill_bps, FULL_FILL_BPS);
        assert_eq!(pressed_unset.tone, StarVisualTone::PressedUnselected);
        let empty_3 = resolve_star_render_state(1.0, 3, Some(2), Some(2), true, false);
        assert_eq!(empty_3.fill_bps, 0);
        assert_eq!(empty_3.tone, StarVisualTone::Rest);

        // Dragging off pressed star 2 onto star 3 reverts to PreviewSet; leaving the strip reverts
        // cleanly to the resting committed rating (no stuck hover or press).
        let dragged_3 = resolve_star_render_state(1.0, 2, Some(3), Some(2), true, false);
        assert_eq!(dragged_3.tone, StarVisualTone::PreviewSet);
        let left_strip = resolve_star_render_state(1.0, 2, None, Some(2), true, false);
        assert_eq!(left_strip.fill_bps, 0);
        assert_eq!(left_strip.tone, StarVisualTone::Rest);

        // Pointed star blooms (`1.6×`), `±1` adjacent stars bloom subtly (`1.15×`), others rest.
        assert_eq!(
            resolve_star_scale_state(2, Some(2), None),
            StarScaleState::Hover
        );
        assert_eq!(
            resolve_star_scale_state(2, Some(2), Some(2)),
            StarScaleState::Pressed
        );
        assert_eq!(
            resolve_star_scale_state(1, Some(2), None),
            StarScaleState::NeighborHover
        );
        assert_eq!(
            resolve_star_scale_state(3, Some(2), Some(2)),
            StarScaleState::NeighborHover
        );
        assert_eq!(
            resolve_star_scale_state(0, Some(2), None),
            StarScaleState::Rest
        );
        assert_eq!(
            resolve_star_scale_state(4, Some(2), None),
            StarScaleState::Rest
        );
        assert_eq!(
            resolve_star_scale_state(2, None, Some(2)),
            StarScaleState::Rest
        );
        assert_eq!(StarScaleState::Rest.scale(), 1.0);
        assert_eq!(
            StarScaleState::NeighborHover.scale(),
            STAR_NEIGHBOR_HOVER_SCALE
        );
        assert_eq!(StarScaleState::Hover.scale(), STAR_HOVER_SCALE);
        assert_eq!(StarScaleState::Pressed.scale(), STAR_PRESS_SCALE);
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
        assert_eq!(step_rating(0.0, 1, 5, false), 1.0);
        assert_eq!(step_rating(0.0, -1, 5, true), 0.0);
        assert_eq!(step_rating(0.0, -1, 5, false), 0.0);
        assert_eq!(step_rating(3.5, 1, 5, true), 4.0);
        assert_eq!(step_rating(3.5, -1, 5, true), 3.0);
        assert_eq!(step_rating(3.0 - 1e-8, 1, 5, true), 4.0);
        assert_eq!(step_rating(3.0 + 1e-8, -1, 5, true), 2.0);
        assert_eq!(step_rating(5.0, 1, 5, true), 5.0);
        assert_eq!(step_rating(1.0, -1, 5, true), 0.0);
        assert_eq!(step_rating(1.0, -1, 5, false), 1.0);
        assert_eq!(step_rating(f64::NAN, 1, 5, true), 1.0);
        assert_eq!(step_rating(f64::NEG_INFINITY, -1, 5, false), 0.0);

        assert_eq!(format_rating_text(3.5, 5), "3.5 out of 5");
        assert_eq!(format_rating_text(4.0, 5), "4 out of 5");
        assert_eq!(format_rating_text(0.0, 5), "0 out of 5");
        assert_eq!(format_rating_text(3.0, 0), "3 out of 5");
        assert_eq!(format_rating_text(99.0, 99), "10 out of 10");
    }
}
