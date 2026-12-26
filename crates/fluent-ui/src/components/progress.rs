//! Official Microsoft WinUI 3 `ProgressBar` and `ProgressRing`
//! (`ProgressBar_themeresources.xaml`, `ProgressBar.xaml`, `ProgressBar.cpp`,
//! `ProgressRing_themeresources.xaml`, `ProgressRing.xaml`,
//! `ProgressRingIndeterminate.cpp`, `ProgressRingDeterminate.cpp`).
//!
//! - [`progress_bar`]: Determinate `3px` active rounded pill over a vertically centered `1px`
//!   `ControlStrongStrokeColorDefault` rail, pixel-snapped via WinUI 3's `LayoutRound`
//!   (`ProgressBar.cpp:118`) so fill (`7px` @ 225% DPI) and track (`2px` @ 225% DPI) never suffer
//!   fractional-Y thickness drift across rows. Colored by [`ProgressState`] (`AccentFillColorDefault`,
//!   `SystemFillColorCaution`: `#9D5D00` Light / `#FCE100` Dark per `Common_themeresources_any.xaml:80,290`,
//!   `SystemFillColorCritical`: `#C42B1C` Light / `#FF99A4` Dark per `Common_themeresources_any.xaml:81,291`;
//!   note that WinUI 3's `ProgressBar.xaml` `ColorAnimation` caches Light colors if a `VisualState`
//!   runs before a runtime Light->Dark switch, whereas `FluentColors` always resolves the official
//!   Dark XAML tokens). Smoothly transitions width on `ControlFastOutSlowIn` (`167ms`, `0ms` when
//!   `reduce_motion()`) via GPU-thread [`AnimatedValue`] with zero layout churn and full UIA
//!   `Progressbar` value reporting.
//! - [`progress_bar_indeterminate`]: Official WinUI 3 dual-segment (`40%` + `60%`) `2000ms`
//!   phase-locked looping indeterminate indicator (`ProgressBar.xaml:96-107`, `ProgressBar.cpp:163-218`,
//!   no visible background rail per `ProgressBar.xaml:93`) driven by [`Animation::parallel`] wrapped
//!   in [`Animation::looped`], with identical `LayoutRound` pill height (`7px` @ 225% DPI), sliding
//!   a full-width status pill in (`750ms`) on [`ProgressState::Paused`]/[`ProgressState::Error`]
//!   and sliding it out (`333ms`) on resume, honoring `reduce_motion()`.
//! - [`progress_ring`]: Determinate Direct2D circular arc starting at `-90°` (`-π/2`) with
//!   `LineCap::Round`, `2.655px` scaled stroke (`32px` default when `size <= 0.0`), `0.5px`
//!   subpixel AA edge margin, and smooth `ControlFastOutSlowIn` sweep transitions.
//! - [`progress_ring_indeterminate`]: Exact WinUI 3 `ProgressRingIndeterminate.cpp` `2000ms`
//!   Lottie choreography (`RotationAngleInDegrees`: `0° -> 450° -> 900°`, `TrimEnd`: `1e-4 -> 0.5`
//!   on `[0, 0.5]`, `TrimStart`: `0 -> 0.5` with `TrimEnd = 0.5` on `[0.5, 1.0]`, total `1080°`
//!   angular travel, `180°` peak sweep, `CubicBezierEasingFunction(0.167, 0.167, 0.833, 0.833)`)
//!   phase-locked via `Animation::parallel(...).looped(None)` with `3.0px` scaled stroke and
//!   `0.5px` AA margin, settling to a clean static arc when `reduce_motion()` is enabled.

use crate::tokens::{
    DURATION_EXPAND_MS, DURATION_FAST_MS, FAST_OUT_SLOW_IN, FluentColors, PROGRESS_BAR_FILL_HEIGHT,
    PROGRESS_BAR_TRACK_HEIGHT, PROGRESS_RING_SIZE, SLOW_OUT_FAST_IN, bezier_easing,
};
use nsh_core::{
    AccessibilityState, AccessibilityValue,
    animation::{Easing, Keyframe, KeyframeTiming},
    canvas::LineCap,
    element::{AdaptiveColor, Animation, Painter, canvas, color as resolve_color, spawn},
    geometry::{Bounds, Points, px},
    prelude::*,
};
use std::{
    cell::Cell,
    f32::consts::{FRAC_PI_2, PI, TAU},
    rc::Rc,
};

/// WinUI 3 `ProgressBar.xaml` indeterminate cycle duration (`2.0s`).
const INDETERMINATE_BAR_CYCLE_MS: f32 = 2000.0;
/// WinUI 3 `ProgressBar.xaml:99,105` indeterminate spline (`0.4, 0.0, 0.6, 1.0`).
const INDETERMINATE_BAR_EASING: (f32, f32, f32, f32) = (0.4, 0.0, 0.6, 1.0);
/// WinUI 3 `ProgressBar.cpp:166,204` Segment 1 width ratio (`40%`).
const INDETERMINATE_SEG1_RATIO: f32 = 0.4;
/// WinUI 3 `ProgressBar.cpp:177,205` Segment 2 width ratio (`60%`).
const INDETERMINATE_SEG2_RATIO: f32 = 0.6;
/// Segment 1 keyframe end time (`1.5s / 2.0s = 0.75`, `ProgressBar.xaml:99`).
const INDETERMINATE_SEG1_END_T: f32 = 0.75;
/// Segment 2 keyframe start time (`0.75s / 2.0s = 0.375`, `ProgressBar.xaml:104`).
const INDETERMINATE_SEG2_START_T: f32 = 0.375;
/// Segment 1 travel range in normalized track widths (`-1.0 * 0.4` -> `3.0 * 0.4`, `ProgressBar.cpp:207-208`).
const INDETERMINATE_SEG1_START: f32 = -0.4;
const INDETERMINATE_SEG1_END: f32 = 1.2;
/// Segment 2 travel range in normalized track widths (`-1.5 * 0.6` -> `1.66 * 0.6`, `ProgressBar.cpp:210-211`).
const INDETERMINATE_SEG2_START: f32 = -0.9;
const INDETERMINATE_SEG2_END: f32 = 0.996;

/// WinUI 3 `ProgressBar.xaml:116-155` Paused/Error slide-in duration (`750ms`, `(0,0,0,1)`).
const INDETERMINATE_PAUSE_SLIDE_IN_MS: f32 = 750.0;
/// WinUI 3 `ProgressBar.xaml:48-65` resume slide-out duration (`333ms`, `(1,0,1,1)`).
const INDETERMINATE_RESUME_SLIDE_OUT_MS: f32 = DURATION_EXPAND_MS;

/// Base stroke thickness at `32px` for indeterminate `ProgressRing` (`3.0px`, `ProgressRingIndeterminate.cpp:192`).
const PROGRESS_RING_BASE_STROKE: f32 = 3.0;
/// Base arc radius at `32px` for indeterminate `ProgressRing` (`7.0 * 5.0 * (32/80) = 14.0px`, `ProgressRingIndeterminate.cpp:150,166,299`).
const PROGRESS_RING_INDETERMINATE_BASE_RADIUS: f32 = 14.0;
/// Base stroke thickness at `32px` for determinate `ProgressRing` (`1.5 * 1.77 = 2.655px`, `ProgressRingDeterminate.cpp:197`).
const PROGRESS_RING_DETERMINATE_BASE_STROKE: f32 = 2.655;
/// Base arc radius at `32px` for determinate `ProgressRing` (`8.0 * 1.77 = 14.16px`, `ProgressRingDeterminate.cpp:163,194`).
const PROGRESS_RING_DETERMINATE_BASE_RADIUS: f32 = 14.16;
/// Minimum stroke thickness for compact `ProgressRing` sizes.
const PROGRESS_RING_MIN_STROKE: f32 = 1.5;
/// Subpixel AA margin inset from canvas edges (`0.5px`) so cardinal arc points never clip.
const PROGRESS_RING_AA_MARGIN: f32 = 0.5;
/// Starting angle (`-90°` = 12 o'clock) for determinate & indeterminate rings.
const RING_START_ANGLE: f32 = -FRAC_PI_2;
/// WinUI 3 `ProgressRingIndeterminate.cpp:53` cycle duration (`2000ms` = `20_000_000` ticks).
const INDETERMINATE_RING_CYCLE_MS: f32 = 2000.0;
/// WinUI 3 `ProgressRingIndeterminate.cpp:236` cubic-bezier easing `(0.167, 0.167, 0.833, 0.833)`.
const INDETERMINATE_RING_EASING: (f32, f32, f32, f32) = (0.167, 0.167, 0.833, 0.833);
/// WinUI 3 `ProgressRingIndeterminate.cpp:277` initial `TrimEnd` (`1e-4_f32` = `9.99999975e-5` turns = `0.036°`).
const PROGRESS_RING_TRIM_EPSILON: f32 = 1e-4;
/// Minimum resting arc sweep (`1e-4 * TAU ≈ 0.0006283 rad` = `0.036°`) at `t = 0.0`.
const INDETERMINATE_RING_MIN_SWEEP: f32 = PROGRESS_RING_TRIM_EPSILON * TAU;
/// Crisp zero-sweep cull window (`[0.0012, 0.0013]` rad) matching WinUI 3
/// `ProgressRingIndeterminate.cpp`: `t = 0.0` (`0.000628 rad`) and `t = 1.0` (`0 rad`) cull cleanly
/// to `0` alpha, while every non-zero frame renders at full `1.0` foreground opacity with no
/// washed-out grey ghost dot at 12:00.
const INDETERMINATE_RING_CULL_LO: f32 = 0.0012;
const INDETERMINATE_RING_CULL_HI: f32 = 0.0013;
/// WinUI 3 `ProgressRingDeterminate.cpp:292` `ShapeVisibilityAnimation` step threshold
/// (`0.00833333377` turns ≈ `3.0°`): invisible at `0%`, crisp full `1.0` opacity once active.
const DETERMINATE_RING_VIS_LO: f32 = 0.0082 * TAU;
const DETERMINATE_RING_VIS_HI: f32 = 0.0084 * TAU;
/// Mid-cycle tail angle (`2.5π` = `450°`) at `t = 0.5` (`ProgressRingIndeterminate.cpp:267`).
const INDETERMINATE_RING_MID_TAIL: f32 = 2.5 * PI;
/// Mid-cycle head angle (`3.5π` = `630°`, yielding exact `180°` peak sweep) at `t = 0.5`.
const INDETERMINATE_RING_MID_HEAD: f32 = 3.5 * PI;
/// Full-cycle angular travel (`6π` = `1080°` = `3 × TAU`) per `2000ms` (`900°` rotation + `180°` trim).
const INDETERMINATE_RING_FULL_TRAVEL: f32 = 6.0 * PI;
/// Static arc sweep (`270°`) displayed for indeterminate ring when `reduce_motion()` is active.
const INDETERMINATE_RING_REDUCED_SWEEP: f32 = FRAC_PI_2 * 3.0;

/// Pixel-snapped vertical geometry for a `ProgressBar` matching WinUI 3's `UseLayoutRounding`
/// (`ProgressBar.cpp:118` `LayoutRound(v, scale) = round(v * scale) / scale`).
#[derive(Clone, Copy, Debug, PartialEq)]
struct SnappedBarMetrics {
    fill_top: f32,
    fill_height: f32,
    fill_radius: f32,
    track_top: f32,
    track_height: f32,
    track_radius: f32,
}

/// Computes physical-pixel-aligned fill and track metrics for a `ProgressBar` whose container
/// top lies at window-space `page_y_dip` on a display with DPI scale `scale`.
///
/// Guarantees identical integer physical-pixel heights across every row (e.g. `7px` fill and
/// `2px` centered track at 225% DPI, `3px` fill and `1px` centered track at 100% DPI) with zero
/// fractional-Y rounding drift.
#[inline]
fn snapped_bar_metrics(page_y_dip: Option<f32>, scale: f32) -> SnappedBarMetrics {
    let s = if scale.is_finite() && scale > 0.0 {
        scale
    } else {
        1.0
    };
    let fill_px = (PROGRESS_BAR_FILL_HEIGHT * s).round().max(1.0);
    let track_px = (PROGRESS_BAR_TRACK_HEIGHT * s).round().max(1.0);
    let fill_height = fill_px / s;
    let track_height = track_px / s;
    let track_offset_px = ((fill_px - track_px) * 0.5).round().max(0.0);

    let fill_top = match page_y_dip {
        Some(y) if y.is_finite() => {
            let origin_px = y * s;
            (origin_px.round() - origin_px) / s
        }
        _ => (PROGRESS_BAR_FILL_HEIGHT - fill_height) * 0.5,
    };
    let track_top = fill_top + track_offset_px / s;

    SnappedBarMetrics {
        fill_top,
        fill_height,
        fill_radius: fill_height * 0.5,
        track_top,
        track_height,
        track_radius: track_height * 0.5,
    }
}

/// Evaluates a standard CSS / WinUI 3 `KeySpline` / `CubicBezierEasingFunction` cubic Bézier
/// (`P0 = (0,0)`, `P1 = (x1,y1)`, `P2 = (x2,y2)`, `P3 = (1,1)`) at normalized progress `p in [0, 1]`.
#[cfg_attr(not(test), allow(dead_code))]
fn solve_cubic_bezier(x1: f32, y1: f32, x2: f32, y2: f32, p: f32) -> f32 {
    let p = p.clamp(0.0, 1.0);
    if p <= 0.0 {
        return 0.0;
    }
    if p >= 1.0 {
        return 1.0;
    }
    let (x1, x2) = (x1.clamp(0.0, 1.0), x2.clamp(0.0, 1.0));
    let bez = |a: f32, b: f32, u: f32| {
        let inv = 1.0 - u;
        3.0 * inv * inv * u * a + 3.0 * inv * u * u * b + u * u * u
    };
    let dx = |u: f32| {
        let inv = 1.0 - u;
        3.0 * inv * inv * x1 + 6.0 * inv * u * (x2 - x1) + 3.0 * u * u * (1.0 - x2)
    };
    let mut u = p;
    for _ in 0..8 {
        let err = bez(x1, x2, u) - p;
        if err.abs() < 1e-6 {
            return bez(y1, y2, u);
        }
        let d = dx(u);
        if d.abs() < 1e-6 {
            break;
        }
        u = (u - err / d).clamp(0.0, 1.0);
    }
    let (mut lo, mut hi) = (0.0_f32, 1.0_f32);
    u = p;
    for _ in 0..32 {
        let x = bez(x1, x2, u);
        if (x - p).abs() < 1e-6 {
            break;
        }
        if x < p {
            lo = u;
        } else {
            hi = u;
        }
        u = (lo + hi) * 0.5;
    }
    bez(y1, y2, u)
}

/// Evaluates the exact official WinUI 3 `ProgressBar.xaml:96-107` + `ProgressBar.cpp:204-211`
/// normalized `TranslateX` positions `(seg1_tx, seg2_tx)` at cycle progress `t in [0.0, 1.0]`.
#[cfg_attr(not(test), allow(dead_code))]
fn indeterminate_bar_translate_x(t: f32) -> (f32, f32) {
    let t = t.clamp(0.0, 1.0);
    let (x1, y1, x2, y2) = INDETERMINATE_BAR_EASING;
    let seg1 = if t <= INDETERMINATE_SEG1_END_T {
        let p = solve_cubic_bezier(x1, y1, x2, y2, t / INDETERMINATE_SEG1_END_T);
        INDETERMINATE_SEG1_START + (INDETERMINATE_SEG1_END - INDETERMINATE_SEG1_START) * p
    } else {
        INDETERMINATE_SEG1_END
    };
    let seg2 = if t <= INDETERMINATE_SEG2_START_T {
        INDETERMINATE_SEG2_START
    } else {
        let local = (t - INDETERMINATE_SEG2_START_T) / (1.0 - INDETERMINATE_SEG2_START_T);
        let p = solve_cubic_bezier(x1, y1, x2, y2, local);
        INDETERMINATE_SEG2_START + (INDETERMINATE_SEG2_END - INDETERMINATE_SEG2_START) * p
    };
    (seg1, seg2)
}

/// Evaluates the clipped visible `[start, end]` spans (in `[0.0, 1.0]` track widths) of both
/// indeterminate `ProgressBar` indicators at normalized cycle time `t in [0.0, 1.0]`.
#[cfg_attr(not(test), allow(dead_code))]
fn evaluate_indeterminate_bar(t: f32) -> ((f32, f32), (f32, f32)) {
    let (tx1, tx2) = indeterminate_bar_translate_x(t);
    let clip = |tx: f32, ratio: f32| (tx.clamp(0.0, 1.0), (tx + ratio).clamp(0.0, 1.0));
    (
        clip(tx1, INDETERMINATE_SEG1_RATIO),
        clip(tx2, INDETERMINATE_SEG2_RATIO),
    )
}

/// Evaluates the exact official WinUI 3 `ProgressRingIndeterminate.cpp` Lottie keyframes
/// (`RotationAngleInDegrees`, `TrimStart`, `TrimEnd`, `CubicBezierEasingFunction_0`) at cycle
/// progress `t in [0.0, 1.0]`, returning `(start_angle_rad, end_angle_rad)` from 12 o'clock.
#[cfg_attr(not(test), allow(dead_code))]
fn evaluate_indeterminate_ring(t: f32) -> (f32, f32) {
    let t = t.clamp(0.0, 1.0);
    let (x1, y1, x2, y2) = INDETERMINATE_RING_EASING;
    if t <= 0.5 {
        let e = solve_cubic_bezier(x1, y1, x2, y2, t * 2.0);
        let rot_rad = (450.0 * e).to_radians();
        let trim_end = PROGRESS_RING_TRIM_EPSILON + (0.5 - PROGRESS_RING_TRIM_EPSILON) * e;
        (
            RING_START_ANGLE + rot_rad,
            RING_START_ANGLE + rot_rad + trim_end * TAU,
        )
    } else {
        let e = solve_cubic_bezier(x1, y1, x2, y2, (t - 0.5) * 2.0);
        let rot_rad = (450.0 + 450.0 * e).to_radians();
        let trim_start = 0.5 * e;
        let trim_end = 0.5;
        let tail = rot_rad + trim_start * TAU;
        let head = rot_rad + trim_end * TAU;
        (RING_START_ANGLE + tail, RING_START_ANGLE + head)
    }
}

/// Operational state of a WinUI 3 `ProgressBar` (`ProgressBar_themeresources.xaml`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProgressState {
    Running,
    Paused,
    Error,
}

/// Clamps a progress value into `[0.0, 1.0]`; `NaN` and `-inf` become `0.0`, `+inf` becomes `1.0`.
#[inline]
fn clamp_progress(value: f64) -> f64 {
    if value.is_nan() {
        0.0
    } else if value == f64::INFINITY {
        1.0
    } else if value == f64::NEG_INFINITY {
        0.0
    } else {
        value.clamp(0.0, 1.0)
    }
}

/// Resolves the semantic fill token for a given [`ProgressState`].
#[inline]
fn state_fill_color(state: ProgressState) -> AdaptiveColor {
    match state {
        ProgressState::Running => FluentColors::accent_default(),
        ProgressState::Paused => FluentColors::status_caution(),
        ProgressState::Error => FluentColors::status_critical(),
    }
}

/// Resolves the effective `ProgressRing` diameter in DIPs (`32px` default when `size <= 0.0` or non-finite).
#[inline]
fn resolve_ring_size(size: f32) -> f32 {
    if size.is_finite() && size > 0.0 {
        size
    } else {
        PROGRESS_RING_SIZE
    }
}

/// Computes `(center, radius, stroke)` for a `ProgressRing` of diameter `size`, scaling both
/// radius and stroke proportionally from the `32px` Lottie design space (`Stretch="fill"`) while
/// preserving at least a `0.5px` AA margin at compact sizes so cardinal extremities never clip.
#[inline]
fn ring_metrics_for_spec(size: f32, base_radius: f32, base_stroke: f32) -> (f32, f32, f32) {
    let eff = resolve_ring_size(size);
    let scale = eff / PROGRESS_RING_SIZE;
    let stroke = (base_stroke * scale)
        .max(PROGRESS_RING_MIN_STROKE)
        .min(eff * 0.45);
    let center = eff * 0.5;
    let max_safe_radius = ((eff - stroke) * 0.5 - PROGRESS_RING_AA_MARGIN).max(0.5);
    let radius = (base_radius * scale).min(max_safe_radius).max(0.5);
    (center, radius, stroke)
}

/// Computes the scaled stroke width (`3.0px` at `32px`) and arc radius (`14.0px` at `32px`)
/// for an indeterminate `ProgressRing` (`ProgressRingIndeterminate.cpp:150,166,192,299`).
#[inline]
fn ring_metrics(size: f32) -> (f32, f32, f32) {
    ring_metrics_for_spec(
        size,
        PROGRESS_RING_INDETERMINATE_BASE_RADIUS,
        PROGRESS_RING_BASE_STROKE,
    )
}

/// Computes the scaled stroke width (`2.655px` at `32px`) and arc radius (`14.16px` at `32px`)
/// for a determinate `ProgressRing` (`ProgressRingDeterminate.cpp:163,194,197`).
#[inline]
fn determinate_ring_metrics(size: f32) -> (f32, f32, f32) {
    ring_metrics_for_spec(
        size,
        PROGRESS_RING_DETERMINATE_BASE_RADIUS,
        PROGRESS_RING_DETERMINATE_BASE_STROKE,
    )
}

/// Evaluates the crisp zero-sweep cull alpha used by [`progress_ring_indeterminate`].
#[cfg_attr(not(test), allow(dead_code))]
#[inline]
fn indeterminate_ring_alpha(sweep_rad: f32) -> f32 {
    if sweep_rad <= INDETERMINATE_RING_CULL_LO {
        0.0
    } else if sweep_rad >= INDETERMINATE_RING_CULL_HI {
        1.0
    } else {
        (sweep_rad - INDETERMINATE_RING_CULL_LO)
            / (INDETERMINATE_RING_CULL_HI - INDETERMINATE_RING_CULL_LO)
    }
}

/// Evaluates the crisp `ShapeVisibilityAnimation` alpha used by [`progress_ring`].
#[cfg_attr(not(test), allow(dead_code))]
#[inline]
fn determinate_ring_alpha(sweep_rad: f32) -> f32 {
    if sweep_rad <= DETERMINATE_RING_VIS_LO {
        0.0
    } else if sweep_rad >= DETERMINATE_RING_VIS_HI {
        1.0
    } else {
        (sweep_rad - DETERMINATE_RING_VIS_LO) / (DETERMINATE_RING_VIS_HI - DETERMINATE_RING_VIS_LO)
    }
}

/// Computes `(start_rad, end_rad)` for a determinate `ProgressRing` starting at `-90°`.
#[inline]
fn determinate_ring_angles(value: f64) -> (f32, f32) {
    let clamped = clamp_progress(value) as f32;
    (RING_START_ANGLE, RING_START_ANGLE + clamped * TAU)
}

/// Formats a normalized `[0.0, 1.0]` value as a UIA [`AccessibilityValue`] (`0..=100%`).
fn progress_accessibility_value(value: f64) -> AccessibilityValue {
    let pct = (clamp_progress(value) * 100.0) as f32;
    AccessibilityValue {
        min: Some(0.0),
        max: Some(100.0),
        now: Some(pct),
        text: Some(format!("{}%", pct.round() as u32).into()),
        ..Default::default()
    }
}

/// Official WinUI 3 determinate `ProgressBar` (`3px` active rounded pill over a `1px` vertically
/// centered `ControlStrongStrokeColorDefault` rail, pixel-snapped via WinUI 3's `LayoutRound`,
/// smooth `FAST_OUT_SLOW_IN` width transition, and UIA `Progressbar` value reporting).
pub fn progress_bar(
    value: impl Fn() -> f64 + 'static,
    state: impl Fn() -> ProgressState + 'static,
) -> impl IntoElement {
    let (x1, y1, x2, y2) = FAST_OUT_SLOW_IN;
    let value_fn: Rc<dyn Fn() -> f64> = Rc::new(value);
    let state_sig = computed(state);
    let root_ref = element_ref();
    let page_y_sig = signal(None::<f32>);

    let initial_progress = clamp_progress(untracked(|| value_fn())) as f32;
    let progress_anim = animated_value(initial_progress);
    let track_w_anim = animated_value(0.0_f32);
    // Translate a full-width rounded pill by `(progress - 1.0) * track_w` inside the rounded
    // clipped track: zero Taffy layout passes, zero cap distortion, and zero stray dot at 0%.
    let pill_tx = progress_anim.sub(1.0).mul(&track_w_anim);

    {
        let value_fn = Rc::clone(&value_fn);
        let last_target = Cell::new(initial_progress);
        effect(move || {
            let target = clamp_progress(value_fn()) as f32;
            if (target - last_target.get()).abs() > 1e-4 {
                last_target.set(target);
                if reduce_motion() {
                    progress_anim.set(target);
                } else {
                    progress_anim.timing(target, DURATION_FAST_MS, bezier_easing(FAST_OUT_SLOW_IN));
                }
            }
        });
    }

    let rail = view()
        .absolute()
        .left(px(0.0))
        .right(px(0.0))
        .bg(FluentColors::control_strong_stroke_default())
        .pointer_events(PointerEvents::None)
        .style_with(move |s| {
            let m = snapped_bar_metrics(page_y_sig.get(), pixel_ratio());
            s.top(px(m.track_top))
                .h(px(m.track_height))
                .rounded(px(m.track_radius))
        });

    let active_pill = view()
        .size_full()
        .pointer_events(PointerEvents::None)
        .bg(move || state_fill_color(state_sig.get()))
        .style_with(move |s| {
            let m = snapped_bar_metrics(page_y_sig.get(), pixel_ratio());
            s.rounded(px(m.fill_radius))
        })
        .transition_colors()
        .duration(move || {
            if reduce_motion() {
                0.0
            } else {
                DURATION_FAST_MS
            }
        })
        .ease_bezier(x1, y1, x2, y2)
        .bind_translate_x(&pill_tx);

    let pill_clip = view()
        .absolute()
        .left(px(0.0))
        .right(px(0.0))
        .overflow_hidden()
        .pointer_events(PointerEvents::None)
        .style_with(move |s| {
            let m = snapped_bar_metrics(page_y_sig.get(), pixel_ratio());
            s.top(px(m.fill_top))
                .h(px(m.fill_height))
                .rounded(px(m.fill_radius))
        })
        .child(active_pill);

    view()
        .element_ref(&root_ref)
        .relative()
        .w_full()
        .h(px(PROGRESS_BAR_FILL_HEIGHT))
        .accessible(true)
        .role(AccessibilityRole::Progressbar)
        .accessibility_value(move || progress_accessibility_value(value_fn()))
        .on_layout(move |b: &Bounds<Points>| {
            track_w_anim.set(b.size.width.0.max(0.0));
            spawn(async move {
                if let Some(m) = root_ref.measure().await {
                    let y = m.page.y.0;
                    if page_y_sig
                        .get_untracked()
                        .is_none_or(|prev| (prev - y).abs() > 1e-3)
                    {
                        page_y_sig.set(Some(y));
                    }
                }
            });
        })
        .child(rail)
        .child(pill_clip)
}

/// Official WinUI 3 indeterminate `ProgressBar` with dual-segment (`40%` + `60%`) `2000ms`
/// phase-locked looping animation (`ProgressBar.xaml` & `ProgressBar.cpp`), transparent track rail
/// (`ProgressBarTrack.Opacity = 0`), pixel-snapped `LayoutRound` fill height, and `750ms`/`333ms`
/// horizontal slide transitions for [`ProgressState::Paused`] and [`ProgressState::Error`].
pub fn progress_bar_indeterminate(state: impl Fn() -> ProgressState + 'static) -> impl IntoElement {
    let (x1, y1, x2, y2) = FAST_OUT_SLOW_IN;
    let state_sig = computed(state);
    let root_ref = element_ref();
    let page_y_sig = signal(None::<f32>);
    let track_w_sig = signal(0.0_f32);
    let track_w_anim = animated_value(0.0_f32);

    let seg1_norm = animated_value(INDETERMINATE_SEG1_START);
    let seg2_norm = animated_value(INDETERMINATE_SEG2_START);
    let seg1_tx = seg1_norm.mul(&track_w_anim);
    let seg2_tx = seg2_norm.mul(&track_w_anim);

    let initial_state = untracked(|| state_sig.get());
    let initial_static_visible = initial_state != ProgressState::Running || reduce_motion();
    let static_visible = signal(initial_static_visible);
    let static_norm = animated_value(if initial_static_visible {
        0.0_f32
    } else {
        -1.0_f32
    });
    let static_tx = static_norm.mul(&track_w_anim);
    let static_gen = stored(0u64);

    effect(move || {
        let cur_state = state_sig.get();
        let reduced = reduce_motion();
        if cur_state == ProgressState::Running && !reduced {
            let ease = bezier_easing(INDETERMINATE_BAR_EASING);
            let timing = KeyframeTiming::new(INDETERMINATE_BAR_CYCLE_MS).easing(Easing::Linear);
            let anim1 = Animation::keyframes(
                &seg1_norm,
                [
                    Keyframe::at(0.0, INDETERMINATE_SEG1_START).ease(ease),
                    Keyframe::at(INDETERMINATE_SEG1_END_T, INDETERMINATE_SEG1_END),
                    Keyframe::at(1.0, INDETERMINATE_SEG1_END),
                ],
                timing,
            );
            let anim2 = Animation::keyframes(
                &seg2_norm,
                [
                    Keyframe::at(0.0, INDETERMINATE_SEG2_START),
                    Keyframe::at(INDETERMINATE_SEG2_START_T, INDETERMINATE_SEG2_START).ease(ease),
                    Keyframe::at(1.0, INDETERMINATE_SEG2_END),
                ],
                timing,
            );
            let loop_anim = Animation::parallel([anim1, anim2]).looped(None);
            let _ = loop_anim.start();
            cleanup(move || loop_anim.stop());
        } else {
            seg1_norm.stop();
            seg2_norm.stop();
            seg1_norm.set(INDETERMINATE_SEG1_START);
            seg2_norm.set(INDETERMINATE_SEG2_START);
        }
    });

    {
        let prev_state = Cell::new(initial_state);
        effect(move || {
            let cur = state_sig.get();
            let reduced = reduce_motion();
            let prev = prev_state.replace(cur);

            if cur != ProgressState::Running {
                let g = static_gen.get().wrapping_add(1);
                static_gen.replace(g);
                static_visible.set(true);
                if prev == ProgressState::Running && !reduced {
                    static_norm.stop();
                    static_norm.set(-1.0);
                    let _ = static_norm.timing(
                        0.0,
                        INDETERMINATE_PAUSE_SLIDE_IN_MS,
                        bezier_easing(FAST_OUT_SLOW_IN),
                    );
                } else {
                    static_norm.stop();
                    static_norm.set(0.0);
                }
            } else if reduced {
                let g = static_gen.get().wrapping_add(1);
                static_gen.replace(g);
                static_norm.stop();
                static_norm.set(0.0);
                static_visible.set(true);
            } else if prev != ProgressState::Running {
                let g = static_gen.get().wrapping_add(1);
                static_gen.replace(g);
                static_visible.set(true);
                static_norm.stop();
                let slide_end = static_norm.timing(
                    1.0,
                    INDETERMINATE_RESUME_SLIDE_OUT_MS,
                    bezier_easing(SLOW_OUT_FAST_IN),
                );
                spawn(async move {
                    let _ = slide_end.await;
                    if static_gen.get() == g {
                        static_visible.set(false);
                        static_norm.set(-1.0);
                    }
                });
            } else {
                let g = static_gen.get().wrapping_add(1);
                static_gen.replace(g);
                static_norm.stop();
                static_norm.set(-1.0);
                static_visible.set(false);
            }
        });
    }

    let is_animating = move || state_sig.get() == ProgressState::Running && !reduce_motion();

    let seg1 = view()
        .absolute()
        .top(px(0.0))
        .left(px(0.0))
        .bg(FluentColors::accent_default)
        .pointer_events(PointerEvents::None)
        .style_with(move |s| {
            let m = snapped_bar_metrics(page_y_sig.get(), pixel_ratio());
            s.w(px(track_w_sig.get() * INDETERMINATE_SEG1_RATIO))
                .h(px(m.fill_height))
                .rounded(px(m.fill_radius))
                .opacity(if is_animating() { 1.0 } else { 0.0 })
        })
        .bind_translate_x(&seg1_tx);

    let seg2 = view()
        .absolute()
        .top(px(0.0))
        .left(px(0.0))
        .bg(FluentColors::accent_default)
        .pointer_events(PointerEvents::None)
        .style_with(move |s| {
            let m = snapped_bar_metrics(page_y_sig.get(), pixel_ratio());
            s.w(px(track_w_sig.get() * INDETERMINATE_SEG2_RATIO))
                .h(px(m.fill_height))
                .rounded(px(m.fill_radius))
                .opacity(if is_animating() { 1.0 } else { 0.0 })
        })
        .bind_translate_x(&seg2_tx);

    // Status pill sliding in (`750ms` `(0,0,0,1)`) on Paused/Error and sliding out (`333ms`
    // `(1,0,1,1)`) on resume, or centered 40% accent bar when `reduce_motion()` is active.
    let static_bar = view()
        .absolute()
        .top(px(0.0))
        .pointer_events(PointerEvents::None)
        .bg(move || state_fill_color(state_sig.get()))
        .transition_colors()
        .duration(move || {
            if reduce_motion() {
                0.0
            } else {
                DURATION_FAST_MS
            }
        })
        .ease_bezier(x1, y1, x2, y2)
        .style_with(move |s| {
            let cur = state_sig.get();
            let w = track_w_sig.get();
            let m = snapped_bar_metrics(page_y_sig.get(), pixel_ratio());
            let s = s.h(px(m.fill_height)).rounded(px(m.fill_radius));
            if cur == ProgressState::Running && reduce_motion() {
                s.left(px(w * 0.3))
                    .w(px(w * INDETERMINATE_SEG1_RATIO))
                    .opacity(1.0)
            } else if static_visible.get() {
                s.left(px(0.0)).w(px(w)).opacity(1.0)
            } else {
                s.left(px(0.0)).w(px(0.0)).opacity(0.0)
            }
        })
        .bind_translate_x(&static_tx);

    let clip_layer = view()
        .absolute()
        .left(px(0.0))
        .right(px(0.0))
        .overflow_hidden()
        .pointer_events(PointerEvents::None)
        .style_with(move |s| {
            let m = snapped_bar_metrics(page_y_sig.get(), pixel_ratio());
            s.top(px(m.fill_top))
                .h(px(m.fill_height))
                .rounded(px(m.fill_radius))
        })
        .child(seg1)
        .child(seg2)
        .child(static_bar);

    view()
        .element_ref(&root_ref)
        .relative()
        .w_full()
        .h(px(PROGRESS_BAR_FILL_HEIGHT))
        .accessible(true)
        .role(AccessibilityRole::Progressbar)
        .accessibility_state(move || AccessibilityState {
            busy: state_sig.get() == ProgressState::Running,
            ..Default::default()
        })
        .on_layout(move |b: &Bounds<Points>| {
            let w = b.size.width.0.max(0.0);
            track_w_anim.set(w);
            if (track_w_sig.get_untracked() - w).abs() > 0.01 {
                track_w_sig.set(w);
            }
            spawn(async move {
                if let Some(m) = root_ref.measure().await {
                    let y = m.page.y.0;
                    if page_y_sig
                        .get_untracked()
                        .is_none_or(|prev| (prev - y).abs() > 1e-3)
                    {
                        page_y_sig.set(Some(y));
                    }
                }
            });
        })
        .child(clip_layer)
}

/// Official WinUI 3 determinate `ProgressRing`: circular arc starting at `-90°` drawn via
/// Direct2D [`Painter::arc`] with [`LineCap::Round`], `2.655px` scaled stroke (`0.5px` AA margin),
/// and `32px` default diameter when `size <= 0.0`.
pub fn progress_ring(value: impl Fn() -> f64 + 'static, size: f32) -> impl IntoElement {
    let eff_size = resolve_ring_size(size);
    let (center, radius, stroke_w) = determinate_ring_metrics(eff_size);
    let value_fn: Rc<dyn Fn() -> f64> = Rc::new(value);

    let (initial_start, initial_end) = determinate_ring_angles(untracked(|| value_fn()));
    let initial_sweep = initial_end - initial_start;
    let sweep_anim = animated_value(initial_sweep);
    let end_angle = sweep_anim.add(RING_START_ANGLE);
    // Match WinUI 3 `ProgressRingDeterminate.cpp:292` `ShapeVisibilityAnimation` step at `0.833%`
    // so `0%` never paints a stray `LineCap::Round` dot and `>= 1%` is 100% solid opaque.
    let arc_alpha = sweep_anim.interpolate(
        &[0.0, DETERMINATE_RING_VIS_LO, DETERMINATE_RING_VIS_HI],
        &[0.0, 0.0, 1.0],
    );

    {
        let value_fn = Rc::clone(&value_fn);
        let last_target = Cell::new(initial_sweep);
        effect(move || {
            let (start, end) = determinate_ring_angles(value_fn());
            let target = end - start;
            if (target - last_target.get()).abs() > 1e-4 {
                last_target.set(target);
                if reduce_motion() {
                    sweep_anim.set(target);
                } else {
                    sweep_anim.timing(target, DURATION_FAST_MS, bezier_easing(FAST_OUT_SLOW_IN));
                }
            }
        });
    }

    let ring = canvas(move || {
        let ink = resolve_color(FluentColors::accent_default());
        Painter::new()
            .global_alpha(&arc_alpha)
            .stroke_color(ink)
            .line_width(stroke_w)
            .line_cap(LineCap::Round)
            .begin_path()
            .arc(center, center, radius, RING_START_ANGLE, &end_angle)
            .stroke()
    })
    .size(px(eff_size))
    .pointer_events(PointerEvents::None);

    view()
        .size(px(eff_size))
        .flex_shrink(0.0)
        .items_center()
        .justify_center()
        .accessible(true)
        .role(AccessibilityRole::Progressbar)
        .accessibility_value(move || progress_accessibility_value(value_fn()))
        .child(ring)
}

/// Official WinUI 3 indeterminate `ProgressRing`: smoothly rotating and breathing Direct2D arc
/// with [`LineCap::Round`] and `3px` scaled stroke (`32px` default when `size <= 0.0`). Settles
/// to a clean static arc when `reduce_motion()` is active.
pub fn progress_ring_indeterminate(size: f32) -> impl IntoElement {
    let eff_size = resolve_ring_size(size);
    let (center, radius, stroke_w) = ring_metrics(eff_size);

    let initial_head = if reduce_motion() {
        INDETERMINATE_RING_REDUCED_SWEEP
    } else {
        INDETERMINATE_RING_MIN_SWEEP
    };
    let tail_anim = animated_value(0.0_f32);
    let head_anim = animated_value(initial_head);
    let start_angle = tail_anim.add(RING_START_ANGLE);
    let end_angle = head_anim.add(RING_START_ANGLE);
    // Match WinUI 3 `ProgressRingIndeterminate.cpp` (`SpriteShape_1` `TrimStart=TrimEnd=0.5`
    // -> exact `0` sweep at `t = 1.0`, full `1.0` foreground opacity on every non-zero frame)
    // with a crisp zero-sweep cull so `LineCap::Round` cleanly winks out at 12:00 without
    // fading into a pale grey ghost dot.
    let sweep_anim = head_anim.sub(&tail_anim);
    let arc_alpha = sweep_anim.interpolate(
        &[0.0, INDETERMINATE_RING_CULL_LO, INDETERMINATE_RING_CULL_HI],
        &[0.0, 0.0, 1.0],
    );

    effect(move || {
        if reduce_motion() {
            tail_anim.stop();
            head_anim.stop();
            tail_anim.set(0.0);
            head_anim.set(INDETERMINATE_RING_REDUCED_SWEEP);
            return;
        }
        let curve = bezier_easing(INDETERMINATE_RING_EASING);
        let timing = KeyframeTiming::new(INDETERMINATE_RING_CYCLE_MS).easing(curve);
        let tail_once = Animation::keyframes(
            &tail_anim,
            [
                Keyframe::at(0.0, 0.0).ease(curve),
                Keyframe::at(0.5, INDETERMINATE_RING_MID_TAIL).ease(curve),
                Keyframe::at(1.0, INDETERMINATE_RING_FULL_TRAVEL),
            ],
            timing,
        );
        let head_once = Animation::keyframes(
            &head_anim,
            [
                Keyframe::at(0.0, INDETERMINATE_RING_MIN_SWEEP).ease(curve),
                Keyframe::at(0.5, INDETERMINATE_RING_MID_HEAD).ease(curve),
                Keyframe::at(1.0, INDETERMINATE_RING_FULL_TRAVEL),
            ],
            timing,
        );
        let loop_anim = Animation::parallel([tail_once, head_once]).looped(None);
        let _ = loop_anim.start();
        cleanup(move || loop_anim.stop());
    });

    let ring = canvas(move || {
        let ink = resolve_color(FluentColors::accent_default());
        Painter::new()
            .global_alpha(&arc_alpha)
            .stroke_color(ink)
            .line_width(stroke_w)
            .line_cap(LineCap::Round)
            .begin_path()
            .arc(center, center, radius, &start_angle, &end_angle)
            .stroke()
    })
    .size(px(eff_size))
    .pointer_events(PointerEvents::None);

    view()
        .size(px(eff_size))
        .flex_shrink(0.0)
        .items_center()
        .justify_center()
        .accessible(true)
        .role(AccessibilityRole::Progressbar)
        .accessibility_state(AccessibilityState {
            busy: true,
            ..Default::default()
        })
        .child(ring)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clamps_progress_values_and_handles_nan_and_infinities() {
        assert_eq!(clamp_progress(-0.5), 0.0);
        assert_eq!(clamp_progress(0.0), 0.0);
        assert_eq!(clamp_progress(0.42), 0.42);
        assert_eq!(clamp_progress(1.0), 1.0);
        assert_eq!(clamp_progress(2.5), 1.0);
        assert_eq!(clamp_progress(f64::NAN), 0.0);
        assert_eq!(clamp_progress(f64::NEG_INFINITY), 0.0);
        assert_eq!(clamp_progress(f64::INFINITY), 1.0);
    }

    #[test]
    fn ring_angles_start_at_top_and_sweep_clockwise() {
        let (s0, e0) = determinate_ring_angles(0.0);
        assert!((s0 - (-FRAC_PI_2)).abs() < 1e-6);
        assert!((e0 - (-FRAC_PI_2)).abs() < 1e-6);

        let (s25, e25) = determinate_ring_angles(0.25);
        assert!((s25 - (-FRAC_PI_2)).abs() < 1e-6);
        assert!(e25.abs() < 1e-6);

        let (s50, e50) = determinate_ring_angles(0.5);
        assert!((s50 - (-FRAC_PI_2)).abs() < 1e-6);
        assert!((e50 - FRAC_PI_2).abs() < 1e-6);

        let (s100, e100) = determinate_ring_angles(1.0);
        assert!((e100 - s100 - TAU).abs() < 1e-5);

        // NaN and out-of-range inputs clamp safely.
        assert_eq!(determinate_ring_angles(f64::NAN), (s0, e0));
        assert_eq!(determinate_ring_angles(9.0), (s100, e100));
    }

    #[test]
    fn ring_metrics_default_to_32px_and_preserve_aa_margin() {
        assert_eq!(resolve_ring_size(0.0), PROGRESS_RING_SIZE);
        assert_eq!(resolve_ring_size(-12.0), PROGRESS_RING_SIZE);
        assert_eq!(resolve_ring_size(f32::NAN), PROGRESS_RING_SIZE);
        assert_eq!(resolve_ring_size(48.0), 48.0);

        // Indeterminate 32px: 3.0px stroke, 14.0px radius (0.5px AA margin).
        let (c32, r32, st32) = ring_metrics(0.0);
        assert!((c32 - 16.0).abs() < 1e-6);
        assert!((st32 - 3.0).abs() < 1e-6);
        assert!((r32 - 14.0).abs() < 1e-6);
        assert!((c32 + r32 + st32 * 0.5 - 31.5).abs() < 1e-5);

        // Determinate 32px: exact ProgressRingDeterminate.cpp 2.655px stroke, 14.16px radius.
        let (dc32, dr32, dst32) = determinate_ring_metrics(0.0);
        assert!((dc32 - 16.0).abs() < 1e-6);
        assert!((dst32 - 2.655).abs() < 1e-5);
        assert!((dr32 - 14.16).abs() < 1e-4);
        assert!(dc32 + dr32 + dst32 * 0.5 <= 31.5);

        // 64px ring scales proportionally (Stretch="fill"): 6px stroke, 28px radius (indet);
        // 5.31px stroke, 28.32px radius (det).
        let (c64, r64, st64) = ring_metrics(64.0);
        assert!((c64 - 32.0).abs() < 1e-6);
        assert!((st64 - 6.0).abs() < 1e-6);
        assert!((r64 - 28.0).abs() < 1e-5);
        let (_, dr64, dst64) = determinate_ring_metrics(64.0);
        assert!((dst64 - 5.31).abs() < 1e-4);
        assert!((dr64 - 28.32).abs() < 1e-4);

        // Tiny 16px ring keeps >= 1.5px stroke & >= 0.5px AA margin.
        let (c16, r16, st16) = ring_metrics(16.0);
        assert!((st16 - 1.5).abs() < 1e-6);
        assert!(r16 > 0.0);
        assert!((c16 + r16 + st16 * 0.5 - 15.5).abs() < 1e-5);
    }

    #[test]
    fn indeterminate_bar_and_ring_boundary_invariants_hold() {
        // WinUI 3 ProgressBar.cpp exact segment offsets, proportions, and pause/resume timings.
        assert!((INDETERMINATE_SEG1_RATIO + INDETERMINATE_SEG2_RATIO - 1.0).abs() < 1e-6);
        assert_eq!(INDETERMINATE_PAUSE_SLIDE_IN_MS, 750.0);
        assert_eq!(INDETERMINATE_RESUME_SLIDE_OUT_MS, 333.0);
        const {
            assert!(INDETERMINATE_SEG1_START < 0.0 && INDETERMINATE_SEG1_END > 1.0);
            assert!(INDETERMINATE_SEG2_START < 0.0 && INDETERMINATE_SEG2_END > 0.99);
            assert!(INDETERMINATE_RING_MID_HEAD > INDETERMINATE_RING_MID_TAIL);
        }

        // Exact WinUI 3 ProgressRingIndeterminate.cpp choreography:
        // 2000ms cycle, (0.167, 0.167, 0.833, 0.833), 1080° (6π) travel, 180° (π) peak sweep.
        assert_eq!(INDETERMINATE_RING_CYCLE_MS, 2000.0);
        assert_eq!(INDETERMINATE_RING_EASING, (0.167, 0.167, 0.833, 0.833));
        assert!((INDETERMINATE_RING_MIN_SWEEP - PROGRESS_RING_TRIM_EPSILON * TAU).abs() < 1e-6);
        assert!((INDETERMINATE_RING_FULL_TRAVEL - 3.0 * TAU).abs() < 1e-5);
        let mid_sweep = INDETERMINATE_RING_MID_HEAD - INDETERMINATE_RING_MID_TAIL;
        assert!((mid_sweep - PI).abs() < 1e-5);
    }

    #[test]
    fn indeterminate_bar_keyframes_match_winui3_xaml() {
        // t = 0.0: seg1 at -0.4 (just off left edge), seg2 parked at -0.9.
        let (tx1_0, tx2_0) = indeterminate_bar_translate_x(0.0);
        assert!((tx1_0 - (-0.4)).abs() < 1e-5);
        assert!((tx2_0 - (-0.9)).abs() < 1e-5);
        let ((s1a, s1b), (s2a, s2b)) = evaluate_indeterminate_bar(0.0);
        assert_eq!((s1a, s1b), (0.0, 0.0));
        assert_eq!((s2a, s2b), (0.0, 0.0));

        // t = 0.25 (500ms): seg1 entering from left (local p = 1/3 on bezier(0.4, 0, 0.6, 1) ≈ 0.2386).
        let (tx1_25, tx2_25) = indeterminate_bar_translate_x(0.25);
        let expected_p1_25 = solve_cubic_bezier(0.4, 0.0, 0.6, 1.0, 0.25 / 0.75);
        assert!((tx1_25 - (-0.4 + 1.6 * expected_p1_25)).abs() < 1e-5);
        assert!((tx2_25 - (-0.9)).abs() < 1e-5);
        let ((s1a, s1b), (s2a, s2b)) = evaluate_indeterminate_bar(0.25);
        assert_eq!(s1a, 0.0);
        assert!(
            s1b > 0.35 && s1b < 0.40,
            "seg1 visible width at t=0.25: {s1b}"
        );
        assert_eq!((s2a, s2b), (0.0, 0.0));

        // t = 0.375 (750ms): seg1 at exact midpoint of its spline (bez(0.5) = 0.5 -> tx = 0.4, span [0.4, 0.8] = 40%);
        // seg2 still at start -0.9.
        let (tx1_375, tx2_375) = indeterminate_bar_translate_x(0.375);
        assert!((tx1_375 - 0.4).abs() < 1e-4);
        assert!((tx2_375 - (-0.9)).abs() < 1e-5);
        let ((s1a, s1b), _) = evaluate_indeterminate_bar(0.375);
        assert!(((s1b - s1a) - INDETERMINATE_SEG1_RATIO).abs() < 1e-4);

        // t = 0.5 (1000ms): seg1 exiting right (local p = 2/3 -> bez ≈ 0.7614 -> tx ≈ 0.818);
        // seg2 warming up (local p = 0.2 -> still offscreen left).
        let (tx1_50, tx2_50) = indeterminate_bar_translate_x(0.5);
        let expected_p1_50 = solve_cubic_bezier(0.4, 0.0, 0.6, 1.0, 0.5 / 0.75);
        let expected_p2_50 = solve_cubic_bezier(0.4, 0.0, 0.6, 1.0, (0.5 - 0.375) / 0.625);
        assert!((tx1_50 - (-0.4 + 1.6 * expected_p1_50)).abs() < 1e-5);
        assert!((tx2_50 - (-0.9 + 1.896 * expected_p2_50)).abs() < 1e-5);
        let ((s1a, s1b), _) = evaluate_indeterminate_bar(0.5);
        assert!(s1a > 0.8 && (s1b - 1.0).abs() < 1e-5);

        // t = 0.75 (1500ms): seg1 exited (1.2); seg2 fully inside track (width = 60%).
        let (tx1_75, tx2_75) = indeterminate_bar_translate_x(0.75);
        let expected_p2_75 = solve_cubic_bezier(0.4, 0.0, 0.6, 1.0, (0.75 - 0.375) / 0.625);
        assert!((tx1_75 - 1.2).abs() < 1e-5);
        assert!((tx2_75 - (-0.9 + 1.896 * expected_p2_75)).abs() < 1e-5);
        let ((s1a, s1b), (s2a, s2b)) = evaluate_indeterminate_bar(0.75);
        assert_eq!((s1a, s1b), (1.0, 1.0));
        assert!(((s2b - s2a) - INDETERMINATE_SEG2_RATIO).abs() < 1e-4);

        // t = 1.0 (2000ms): seg1 held at 1.2, seg2 reaches 0.996 (0.4% trailing tip).
        let (tx1_100, tx2_100) = indeterminate_bar_translate_x(1.0);
        assert!((tx1_100 - 1.2).abs() < 1e-5);
        assert!((tx2_100 - 0.996).abs() < 1e-5);
        let (_, (s2a, s2b)) = evaluate_indeterminate_bar(1.0);
        assert!((s2a - 0.996).abs() < 1e-5 && (s2b - 1.0).abs() < 1e-5);
    }

    #[test]
    fn indeterminate_ring_keyframes_match_winui3_lottie() {
        // Exact WinUI 3 ProgressRingIndeterminate.cpp checkpoints at t = 0.0, 0.25, 0.5, 0.75, 1.0.
        // Note: CubicBezier(0.167, 0.167, 0.833, 0.833) lies on y = x, so E(u) == u.
        let cases = [
            (0.00_f32, 0.0_f32, 0.036_f32),
            (0.25_f32, 225.0_f32, 315.018_f32),
            (0.50_f32, 450.0_f32, 630.0_f32),
            (0.75_f32, 765.0_f32, 855.0_f32),
            (1.00_f32, 1080.0_f32, 1080.0_f32),
        ];
        for (t, exp_tail_deg, exp_head_deg) in cases {
            let (s, e) = evaluate_indeterminate_ring(t);
            let tail_deg = (s - RING_START_ANGLE).to_degrees();
            let head_deg = (e - RING_START_ANGLE).to_degrees();
            assert!(
                (tail_deg - exp_tail_deg).abs() < 0.05,
                "t={t}: tail_deg={tail_deg}, expected={exp_tail_deg}"
            );
            assert!(
                (head_deg - exp_head_deg).abs() < 0.05,
                "t={t}: head_deg={head_deg}, expected={exp_head_deg}"
            );

            // Verify our keyframe animation track matches the Lottie evaluator to < 0.05°.
            let (kf_tail, kf_head) = if t <= 0.5 {
                let u = solve_cubic_bezier(0.167, 0.167, 0.833, 0.833, t * 2.0);
                (
                    INDETERMINATE_RING_MID_TAIL * u,
                    INDETERMINATE_RING_MIN_SWEEP
                        + (INDETERMINATE_RING_MID_HEAD - INDETERMINATE_RING_MIN_SWEEP) * u,
                )
            } else {
                let u = solve_cubic_bezier(0.167, 0.167, 0.833, 0.833, (t - 0.5) * 2.0);
                (
                    INDETERMINATE_RING_MID_TAIL
                        + (INDETERMINATE_RING_FULL_TRAVEL - INDETERMINATE_RING_MID_TAIL) * u,
                    INDETERMINATE_RING_MID_HEAD
                        + (INDETERMINATE_RING_FULL_TRAVEL - INDETERMINATE_RING_MID_HEAD) * u,
                )
            };
            assert!(
                (kf_tail.to_degrees() - tail_deg).abs() < 0.05,
                "t={t}: keyframe tail mismatch"
            );
            assert!(
                (kf_head.to_degrees() - head_deg).abs() < 0.05,
                "t={t}: keyframe head mismatch"
            );
        }

        // Exact 0 sweep at t = 1.0 (12:00 wink-out), crisp cull at t = 0.0/1.0, and full 1.0
        // solid foreground opacity on every non-zero frame (no pale grey ghost dot!).
        let (s0, e0) = evaluate_indeterminate_ring(0.0);
        let (s1, e1) = evaluate_indeterminate_ring(1.0);
        assert!((e1 - s1).abs() < 1e-6);
        assert_eq!(indeterminate_ring_alpha(e0 - s0), 0.0);
        assert_eq!(indeterminate_ring_alpha(e1 - s1), 0.0);
        for t in [0.002_f32, 0.01, 0.125, 0.25, 0.5, 0.75, 0.99, 0.998] {
            let (s, e) = evaluate_indeterminate_ring(t);
            let sweep = e - s;
            assert!(
                sweep > 0.0 && sweep <= PI + 1e-5,
                "t={t}: sweep {sweep} out of (0, π]"
            );
            assert_eq!(
                indeterminate_ring_alpha(sweep),
                1.0,
                "t={t}: non-zero frame must be 100% opaque (no grey ghost fade)"
            );
        }
        // Turnaround angle continuity: 1080° (6π) wraps cleanly back to 0° (12:00).
        assert!(((s1 - s0) - 3.0 * TAU).abs() < 1e-4);
        assert_eq!(determinate_ring_alpha(0.0), 0.0);
        assert_eq!(determinate_ring_alpha(0.01 * TAU), 1.0);
        const {
            assert!(INDETERMINATE_RING_MIN_SWEEP < INDETERMINATE_RING_CULL_LO);
            assert!(INDETERMINATE_RING_CULL_LO < INDETERMINATE_RING_CULL_HI);
            assert!(INDETERMINATE_RING_REDUCED_SWEEP > INDETERMINATE_RING_CULL_HI);
        }
    }

    #[test]
    fn cubic_bezier_solver_is_monotonic_and_matches_winui3_curves() {
        for &(x1, y1, x2, y2) in &[INDETERMINATE_BAR_EASING, INDETERMINATE_RING_EASING] {
            assert_eq!(solve_cubic_bezier(x1, y1, x2, y2, 0.0), 0.0);
            assert_eq!(solve_cubic_bezier(x1, y1, x2, y2, 1.0), 1.0);
            let mut prev = -1.0_f32;
            for i in 0..=100 {
                let p = i as f32 / 100.0;
                let y = solve_cubic_bezier(x1, y1, x2, y2, p);
                assert!(y >= prev - 1e-5, "non-monotonic at p={p}: {y} < {prev}");
                prev = y;
            }
        }
        // Symmetric ProgressBar spline (0.4, 0.0, 0.6, 1.0): f(0.5) = 0.5, f(1-p) = 1 - f(p).
        let (bx1, by1, bx2, by2) = INDETERMINATE_BAR_EASING;
        assert!((solve_cubic_bezier(bx1, by1, bx2, by2, 0.5) - 0.5).abs() < 1e-4);
        for p in [0.1_f32, 0.25, 0.375] {
            let a = solve_cubic_bezier(bx1, by1, bx2, by2, p);
            let b = solve_cubic_bezier(bx1, by1, bx2, by2, 1.0 - p);
            assert!((a + b - 1.0).abs() < 1e-4);
        }
        // ProgressRing Lottie spline (0.167, 0.167, 0.833, 0.833) lies on y = x.
        let (rx1, ry1, rx2, ry2) = INDETERMINATE_RING_EASING;
        for p in [0.1_f32, 0.25, 0.5, 0.75, 0.9] {
            assert!((solve_cubic_bezier(rx1, ry1, rx2, ry2, p) - p).abs() < 1e-4);
        }
    }

    #[test]
    fn snapped_bar_metrics_align_to_exact_physical_pixels() {
        // 225% DPI: WinUI 3 LayoutRound produces 7px fill, 2px centered track at every page_y.
        for page_y in [172.0_f32, 172.25, 172.5, 253.0, 253.33, 325.75] {
            let m = snapped_bar_metrics(Some(page_y), 2.25);
            let fill_top_px = (page_y + m.fill_top) * 2.25;
            let fill_h_px = m.fill_height * 2.25;
            let track_top_px = (page_y + m.track_top) * 2.25;
            let track_h_px = m.track_height * 2.25;
            assert!((fill_top_px - fill_top_px.round()).abs() < 1e-3);
            assert!((fill_h_px - 7.0).abs() < 1e-3);
            assert!((track_top_px - track_top_px.round()).abs() < 1e-3);
            assert!((track_h_px - 2.0).abs() < 1e-3);
            assert!((track_top_px - fill_top_px - 3.0).abs() < 1e-3);
        }

        // 100% DPI: exact 3px fill, 1px centered track (+1px offset).
        let m1 = snapped_bar_metrics(Some(100.4), 1.0);
        assert!((m1.fill_height - 3.0).abs() < 1e-5);
        assert!((m1.track_height - 1.0).abs() < 1e-5);
        assert!(((100.4 + m1.fill_top) - 100.0).abs() < 1e-4);
        assert!(((100.4 + m1.track_top) - 101.0).abs() < 1e-4);

        // 200% DPI: exact 6px fill, 2px centered track (+2px offset).
        let m2 = snapped_bar_metrics(Some(50.25), 2.0);
        assert!((m2.fill_height * 2.0 - 6.0).abs() < 1e-4);
        assert!((m2.track_height * 2.0 - 2.0).abs() < 1e-4);
        assert!(((m2.track_top - m2.fill_top) * 2.0 - 2.0).abs() < 1e-4);
    }

    #[test]
    fn progress_states_map_to_winui3_semantic_tokens() {
        assert_eq!(
            state_fill_color(ProgressState::Running),
            FluentColors::accent_default()
        );
        assert_eq!(
            state_fill_color(ProgressState::Paused),
            FluentColors::status_caution()
        );
        assert_eq!(
            state_fill_color(ProgressState::Error),
            FluentColors::status_critical()
        );

        let a11y = progress_accessibility_value(0.754);
        assert_eq!(a11y.min, Some(0.0));
        assert_eq!(a11y.max, Some(100.0));
        assert_eq!(a11y.text.as_deref(), Some("75%"));
    }
}
