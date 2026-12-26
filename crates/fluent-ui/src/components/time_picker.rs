//! Official Microsoft WinUI 3 `TimePicker` and anchored `TimePickerFlyout`
//! (`TimePicker_themeresources.xaml` & `DateTimePickerFlyout_themeresources.xaml`).
//!
//! Fidelity guarantees:
//! - Pure-Rust [`ClockTime`] (`hour: 0..=23`, `minute: 0..=59`) with 12h/24h conversion
//!   (`00:00` = `12:00 AM`, `12:00` = `12:00 PM`), display formatting, and `minute_increment`
//!   rounding & looping stepping.
//! - Trigger (`TimePicker`): `Height = 30px`, `MinWidth = 242px` (`TimePickerThemeMinWidth`),
//!   `TimePickerHostPadding = (0, 3, 0, 6)` optical vertical alignment, `ControlCornerRadius = 4px`,
//!   `BackgroundSizing="InnerBorderEdge"` with `83ms` `ControlFastOutSlowIn` fill transitions
//!   (`ControlFillColorDefault`/`Secondary`/`Tertiary`) + `ControlElevationBorderBrush`
//!   directional bevel, segmented horizontal cells separated by `28px` `1px`
//!   `ControlStrokeColorDefault` vertical dividers:
//!   - [`ClockFormat::Hour24`]: `[ h | MM ]` (2 equal cells, no leading zero on hours).
//!   - [`ClockFormat::Hour12`]: `[ 上午/下午 | h | MM ]` (3 equal cells, zh-CN period-first order).
//! - Popup (`TimePickerFlyout`): `ControlCornerRadius = 4px` (`TimePicker_themeresources.xaml:269`),
//!   `242×398px`, cross-HWND `WindowsBackdrop` In-App Acrylic (`acrylic_in_app_surface`) + `1px`
//!   `SurfaceStrokeColorFlyoutBrush` outline + `32dp` elevation shadow ([`THEME_SHADOW_32`]) placed
//!   directly on the inner acrylic surface (zero fractional-DPI shadow gap), opened centered
//!   directly over the trigger (`HighlightRect` aligned over trigger), `on_press_outside` & `Esc`
//!   cancel:
//!   - `356px` clipped column picker body (9 visible `40px` rows centered inside `356px`) driven by
//!     a continuous `request_animation_frame` virtual `scroll_pos` (`1 row = 40px`) with mandatory
//!     `40px` snap points, smooth multi-row click glides (`180 + 35*(|k|-1)ms` ease-out cubic),
//!     accumulating multi-notch wheel momentum & precision touchpad follow+snap, two-layer
//!     `MonochromaticOverlayPresenter` mask (13-slot dark base layer + fixed `40px`
//!     `AccentFillColorDefault` highlight band at `y = 158..198` clipping a synchronized 3-slot
//!     white-text clone), scroll-suppressed hover pills, and hover-only `34px` `RepeatButton`
//!     `CaretUpSolid8`/`CaretDownSolid8` step buttons (opaque flyout occlusion plate, transparent
//!     hover chrome, caret-ink darkening, `350ms` delay / `80ms` hold-to-repeat).
//!   - `1px` `DividerStrokeColorDefault` separator.
//!   - `39px` 50/50 bottom action bar (`1px` divider + `39px` bar + `2px` border = `398px` total):
//!     left `16px` `✓` ([`SegoeGlyph::Accept`]) commits `on_change(draft)` and right `16px` `×`
//!     ([`SegoeGlyph::ChromeClose`]) cancels and discards draft.

use crate::{
    primitives::{
        segoe_glyphs::{SegoeGlyph, paint_segoe_glyph},
        surface::{
            acrylic_in_app_surface, control_elevation_gradient, focus_ring,
            paint_inner_border_edge_chrome,
        },
    },
    tokens::{
        CONTROL_CORNER_RADIUS, DURATION_FAST_MS, DURATION_FASTER_MS, FAST_OUT_SLOW_IN,
        FluentColors, FluentElevation, LINE_HEIGHT_BODY, STROKE_THIN, TYPE_BODY, bezier_easing,
        elevation::THEME_SHADOW_32,
    },
};
use nsh_core::{
    AccessibilityRole, AccessibilityState, KeyCapture, KeyEvent, MouseEvent, PressEvent,
    WheelDelta, WheelEvent,
    animation::Easing,
    element::{AdaptiveColor, FontWeight, Painter, canvas, color as resolve_color, dark, spawn},
    geometry::{Bounds, Point, Points, px},
    keymap::Keystroke,
    prelude::*,
    time::Instant,
};
use std::{cell::Cell, rc::Rc, time::Duration};

const TIME_PICKER_MIN_WIDTH: f32 = 242.0;
/// Official WinUI 3 `TimePicker` trigger height (`TimePicker_themeresources.xaml:120,235`:
/// no `MinHeight="32"`; `TimePickerHostPadding="0,3,0,6"` + 14px body text + 1px border = 30 DIP).
const TIME_PICKER_TRIGGER_HEIGHT: f32 = 30.0;
const TIME_PICKER_CELL_PAD_TOP: f32 = 3.0;
const TIME_PICKER_CELL_PAD_BOTTOM: f32 = 6.0;
/// Official WinUI 3 `TimePickerFlyout` corner radius (`TimePicker_themeresources.xaml:269`:
/// `ControlCornerRadius = 4px`).
const FLYOUT_CORNER_RADIUS: f32 = CONTROL_CORNER_RADIUS;
/// Official WinUI 3 `TimePickerFlyout` (`TimePicker_themeresources.xaml:115,118,264`):
/// `MaxHeight = 398`, `ItemHeight = 40`, `356px` clipped body showing 9 rows (`-4..=+4`) with
/// `HighlightRect` centered at `y = 158..198`.
const VISIBLE_ROWS: usize = 9;
const CENTER_ROW_SLOT: usize = VISIBLE_ROWS / 2; // 4
/// 13 continuous slots (`-6..=+6`) keep all 9 visible rows (`-4..=+4`) plus top/bottom
/// overflow seamlessly covered across the full `frac_y ∈ (-40, 0]` range.
const RENDER_ROWS: usize = VISIBLE_ROWS + 4; // 13
const RENDER_CENTER_SLOT: usize = CENTER_ROW_SLOT + 2; // 6
/// 3 synchronized white-text slots (`-1, 0, +1`) inside the fixed `40px` `HighlightRect` band
/// implementing WinUI 3's `MonochromaticOverlayPresenter` mask.
const OVERLAY_ROWS: usize = 3;
const OVERLAY_CENTER_SLOT: usize = OVERLAY_ROWS / 2; // 1
const ROW_HEIGHT: f32 = 40.0;
const FLYOUT_BODY_HEIGHT: f32 = 356.0;
const HIGHLIGHT_BAND_HEIGHT: f32 = ROW_HEIGHT; // 40px
const HIGHLIGHT_BAND_TOP: f32 = (FLYOUT_BODY_HEIGHT - HIGHLIGHT_BAND_HEIGHT) * 0.5; // 158px
const ROW_STACK_HEIGHT: f32 = ROW_HEIGHT * RENDER_ROWS as f32; // 520px
const ROW_STACK_TOP: f32 = HIGHLIGHT_BAND_TOP - (RENDER_CENTER_SLOT as f32) * ROW_HEIGHT; // -82px
const OVERLAY_STACK_HEIGHT: f32 = ROW_HEIGHT * OVERLAY_ROWS as f32; // 120px
const OVERLAY_STACK_TOP: f32 = -(OVERLAY_CENTER_SLOT as f32) * ROW_HEIGHT; // -40px
/// Official WinUI 3 `LoopingSelectorUpDownButtonHeight = 34` (`DateTimePickerFlyout_themeresources.xaml`),
/// tall enough to completely occlude row 0 / row 8 text while leaving 7 inner rows unobstructed.
const STEP_BTN_HEIGHT: f32 = 34.0;
const STEP_BTN_PRESSED_SCALE: f32 = 0.875;
const STEP_CARET_SIZE: f32 = 8.0;
/// WinUI 3 `RepeatButton` hold-to-repeat timings for `LoopingSelectorUpDownButton`.
const STEP_REPEAT_INITIAL_DELAY_MS: u64 = 350;
const STEP_REPEAT_INTERVAL_MS: u64 = 80;
/// Bottom action bar height (`2px` outer border + `356px` body + `1px` divider + `39px` bar = `398px`).
const ACTION_BAR_HEIGHT: f32 = 39.0;
const FLYOUT_TOTAL_HEIGHT: f32 =
    2.0 * STROKE_THIN + FLYOUT_BODY_HEIGHT + STROKE_THIN + ACTION_BAR_HEIGHT; // 398px
/// Frame-0 vertical offset from the trigger bottom edge (`Placement::Bottom`) placing the
/// `HighlightRect` center (`STROKE_THIN + HIGHLIGHT_BAND_TOP + HIGHLIGHT_BAND_HEIGHT/2 = 179px`)
/// directly over the `30px` trigger center (`15px`): `30 + (-194) = -164`, `-164 + 179 = 15`.
const FLYOUT_CENTER_OFFSET_Y: f32 = -(TIME_PICKER_TRIGGER_HEIGHT * 0.5
    + STROKE_THIN
    + HIGHLIGHT_BAND_TOP
    + HIGHLIGHT_BAND_HEIGHT * 0.5);
const ACCEPT_GLYPH_SIZE: f32 = 16.0;
const CANCEL_GLYPH_SIZE: f32 = 16.0;
const POPUP_ENTER_OFFSET_Y: f32 = -6.0;
/// WinUI 3 `LoopingSelector` row-click glide duration (`LoopingSelector_Partial.cpp:896`):
/// `180 + 35 * (|k| - 1)` ms ease-out cubic across all `|k|` intermediate rows.
const CLICK_GLIDE_BASE_MS: f32 = 180.0;
const CLICK_GLIDE_PER_ROW_MS: f32 = 35.0;
/// Smooth deceleration glide duration range (`185..=240ms`) for wheel notches & step buttons.
const WHEEL_GLIDE_MIN_MS: f32 = 185.0;
const WHEEL_GLIDE_PER_EXTRA_ROW_MS: f32 = 18.0;
const WHEEL_GLIDE_MAX_MS: f32 = 240.0;
/// Precision touchpad idle delay before snapping smoothly to the nearest `k * ROW_HEIGHT` stop.
const TOUCHPAD_SNAP_IDLE_MS: u64 = 120;
/// Smooth snap-to-grid glide duration after a precision touchpad scroll goes idle.
const TOUCHPAD_SNAP_GLIDE_MS: f32 = 180.0;
/// Maximum discrete row steps emitted by a single wheel event to guard against spike deltas.
const MAX_WHEEL_STEPS_PER_EVENT: i32 = 4;

const PERIOD_AM_LABEL: &str = "上午";
const PERIOD_PM_LABEL: &str = "下午";

/// Clock display mode for [`time_picker`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClockFormat {
    Hour24,
    Hour12,
}

/// Pure-Rust 24-hour wall-clock time (`hour: 0..=23`, `minute: 0..=59`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ClockTime {
    pub hour: u8,
    pub minute: u8,
}

impl ClockTime {
    /// Creates a [`ClockTime`] clamping `hour` to `0..=23` and `minute` to `0..=59`.
    #[inline]
    pub const fn new(hour: u8, minute: u8) -> Self {
        let h = if hour > 23 { 23 } else { hour };
        let m = if minute > 59 { 59 } else { minute };
        Self { hour: h, minute: m }
    }

    /// Converts 24-hour time to `(hour_12, is_pm)` where `hour_12` is in `1..=12`
    /// (`00:xx -> (12, false)`, `12:xx -> (12, true)`).
    #[inline]
    pub const fn hour_12(self) -> (u8, bool) {
        let is_pm = self.hour >= 12;
        let h12 = match self.hour % 12 {
            0 => 12,
            h => h,
        };
        (h12, is_pm)
    }

    /// Constructs a [`ClockTime`] from 12-hour components (`hour12` clamped to `1..=12`,
    /// `is_pm`, and `minute` clamped to `0..=59`).
    #[inline]
    pub const fn from_12h(hour12: u8, is_pm: bool, minute: u8) -> Self {
        let h12 = if hour12 < 1 {
            1
        } else if hour12 > 12 {
            12
        } else {
            hour12
        };
        let hour = match (h12, is_pm) {
            (12, false) => 0,
            (12, true) => 12,
            (h, false) => h,
            (h, true) => h + 12,
        };
        Self::new(hour, minute)
    }

    /// Formats as `"HH:MM"` (24-hour zero-padded, e.g. `"09:05"`, `"23:45"`).
    pub fn format_24h(self) -> String {
        format!("{:02}:{:02}", self.hour, self.minute)
    }

    /// Formats as `"hh:MM AM"` / `"hh:MM PM"` (12-hour zero-padded, e.g. `"12:00 AM"`, `"01:30 PM"`).
    pub fn format_12h(self) -> String {
        let (h12, is_pm) = self.hour_12();
        let suffix = if is_pm { "PM" } else { "AM" };
        format!("{:02}:{:02} {}", h12, self.minute, suffix)
    }

    /// Normalizes a raw `minute_increment` into `1..=59` (`0` becomes `1`).
    #[inline]
    pub const fn normalize_increment(increment: u8) -> u8 {
        if increment == 0 {
            1
        } else if increment > 59 {
            59
        } else {
            increment
        }
    }

    /// Returns all valid minute stops `< 60` for `minute_increment` (`0, inc, 2*inc, ...`).
    pub fn minute_stops(increment: u8) -> Vec<u8> {
        let inc = Self::normalize_increment(increment);
        let mut stops = Vec::with_capacity((60 / inc as usize) + 1);
        let mut m = 0_u16;
        while m < 60 {
            stops.push(m as u8);
            m += inc as u16;
        }
        stops
    }

    /// Rounds `minute` (clamped to `0..=59`) to the nearest valid stop for `minute_increment`
    /// in O(1) time with zero heap allocations.
    #[inline]
    pub const fn snap_minute(minute: u8, increment: u8) -> u8 {
        let clamped = if minute > 59 { 59 } else { minute };
        let inc = Self::normalize_increment(increment);
        let max_k = 59 / inc;
        let lo_k = clamped / inc;
        let hi_k = if lo_k < max_k { lo_k + 1 } else { max_k };
        let lo = lo_k * inc;
        let hi = hi_k * inc;
        if clamped.abs_diff(hi) < clamped.abs_diff(lo) {
            hi
        } else {
            lo
        }
    }

    /// Returns a copy of `self` with `minute` snapped to the nearest `minute_increment` stop.
    #[inline]
    pub const fn snapped(self, increment: u8) -> Self {
        Self {
            hour: self.hour,
            minute: Self::snap_minute(self.minute, increment),
        }
    }

    /// Steps the hour field by `delta` (`+1` or `-1`), wrapping cleanly within `0..=23` for
    /// [`ClockFormat::Hour24`] or within the current AM/PM half (`12, 1..=11`) for
    /// [`ClockFormat::Hour12`].
    pub const fn step_hour(self, format: ClockFormat, delta: i32) -> Self {
        match format {
            ClockFormat::Hour24 => {
                let next_h = (self.hour as i64 + delta as i64).rem_euclid(24) as u8;
                Self {
                    hour: next_h,
                    minute: self.minute,
                }
            }
            ClockFormat::Hour12 => {
                let (h12, is_pm) = self.hour_12();
                // Map 1..=12 -> 0..=11, step modulo 12, map back to 1..=12.
                let idx = ((h12 as i64 - 1) + delta as i64).rem_euclid(12) as u8;
                Self::from_12h(idx + 1, is_pm, self.minute)
            }
        }
    }

    /// Steps the minute field by `delta` valid stops for `minute_increment` (wrapping around)
    /// in O(1) time with zero heap allocations.
    pub const fn step_minute(self, increment: u8, delta: i32) -> Self {
        let inc = Self::normalize_increment(increment);
        let count = ((59 / inc) + 1) as i64;
        let snapped = Self::snap_minute(self.minute, inc);
        let pos = (snapped / inc) as i64;
        let next_pos = (pos + delta as i64).rem_euclid(count) as u8;
        Self {
            hour: self.hour,
            minute: next_pos * inc,
        }
    }

    /// Toggles AM <-> PM (preserving 12-hour clock reading and minute).
    #[inline]
    pub const fn toggle_period(self) -> Self {
        let (h12, is_pm) = self.hour_12();
        Self::from_12h(h12, !is_pm, self.minute)
    }

    /// Sets the AM/PM period explicitly while keeping the 12-hour clock reading and minute.
    #[inline]
    pub const fn with_period(self, is_pm: bool) -> Self {
        let (h12, _) = self.hour_12();
        Self::from_12h(h12, is_pm, self.minute)
    }
}

fn elevation_shadows(elev: FluentElevation) -> [BoxShadow; 2] {
    let ambient = resolve_color(FluentColors::shadow_ambient()).into();
    let key = resolve_color(FluentColors::shadow_key()).into();
    [
        BoxShadow {
            offset_x: px(0.0),
            offset_y: px(0.0),
            blur: px(elev.ambient_blur),
            spread: px(0.0),
            color: ambient,
            inset: false,
        },
        BoxShadow {
            offset_x: px(0.0),
            offset_y: px(elev.key_offset_y),
            blur: px(elev.key_blur),
            spread: px(0.0),
            color: key,
            inset: false,
        },
    ]
}

fn column_key_capture() -> KeyCapture {
    KeyCapture::keys(
        ["up", "down", "left", "right", "home", "end", "enter"]
            .into_iter()
            .filter_map(|k| Keystroke::parse_with(k, false).ok()),
    )
}

fn surface_key_capture() -> KeyCapture {
    KeyCapture::keys(
        ["up", "down", "left", "right"]
            .into_iter()
            .filter_map(|k| Keystroke::parse_with(k, false).ok()),
    )
}

/// Formats an hour for WinUI 3 trigger/flyout display without a leading zero (`"9"`, `"2"`).
#[inline]
fn format_hour_display(hour: u8) -> SharedString {
    SharedString::from(hour.to_string())
}

/// Decomposes a continuous virtual scroll offset `scroll_pos` (in DIPs, `1 row = ROW_HEIGHT`)
/// into `(base_idx, frac_y)` where `base_idx = floor(scroll_pos / ROW_HEIGHT)` and
/// `frac_y = -(scroll_pos.rem_euclid(ROW_HEIGHT))` in `(-ROW_HEIGHT, 0.0]`.
///
/// Invariant: `(base_idx as f32) * ROW_HEIGHT - frac_y == scroll_pos` (within `f32` precision)
/// for all finite positive, zero, and negative offsets.
#[inline]
fn scroll_anchor_and_offset(scroll_pos: f32) -> (i64, f32) {
    if !scroll_pos.is_finite() {
        return (0, 0.0);
    }
    let mut base_idx = (scroll_pos / ROW_HEIGHT).floor() as i64;
    let mut rem = scroll_pos - (base_idx as f32) * ROW_HEIGHT;
    if rem >= ROW_HEIGHT {
        base_idx += 1;
        rem = 0.0;
    } else if rem < 0.0 {
        rem = 0.0;
    }
    let frac_y = if rem == 0.0 { 0.0 } else { -rem };
    (base_idx, frac_y)
}

/// Clamps `pos` to `[0.0, (len - 1) * ROW_HEIGHT]` for non-looping columns while keeping
/// looping columns unbounded during active motion.
#[inline]
fn clamp_scroll_pos(pos: f32, len: usize, looping: bool) -> f32 {
    if !pos.is_finite() || len <= 1 {
        return 0.0;
    }
    if looping {
        pos
    } else {
        pos.clamp(0.0, (len - 1) as f32 * ROW_HEIGHT)
    }
}

/// Snaps `pos` to the nearest integer multiple of `ROW_HEIGHT`, respecting non-looping bounds.
#[inline]
fn snap_scroll_pos(pos: f32, len: usize, looping: bool) -> f32 {
    if !pos.is_finite() || len <= 1 {
        return 0.0;
    }
    let snapped = (pos / ROW_HEIGHT).round() * ROW_HEIGHT;
    let snapped = if snapped == 0.0 { 0.0 } else { snapped };
    clamp_scroll_pos(snapped, len, looping)
}

/// Maps any continuous `scroll_pos` to its nearest logical item index in `0..len`.
#[inline]
fn scroll_pos_to_item_index(pos: f32, len: usize, looping: bool) -> usize {
    if len <= 1 || !pos.is_finite() {
        return 0;
    }
    let snapped_idx = (pos / ROW_HEIGHT).round() as i64;
    if looping {
        snapped_idx.rem_euclid(len as i64) as usize
    } else {
        snapped_idx.clamp(0, (len - 1) as i64) as usize
    }
}

/// Re-bases a settled snapped `scroll_pos` into `[0.0, len * ROW_HEIGHT)` so long looping
/// sessions never lose `f32` precision while preserving the exact visual items and `frac_y == 0.0`.
#[inline]
fn rebase_settled_scroll(pos: f32, len: usize, looping: bool) -> f32 {
    (scroll_pos_to_item_index(pos, len, looping) as f32) * ROW_HEIGHT
}

/// Resolves the logical item index for a slot at `base_idx + offset` (`looping == true` wraps
/// modulo `len` when `len > 1`; `looping == false` returns `None` out of bounds).
#[inline]
fn slot_item_index(base_idx: i64, offset: i64, len: usize, looping: bool) -> Option<usize> {
    if len == 0 {
        return None;
    }
    let candidate = base_idx + offset;
    if looping && len > 1 {
        Some(candidate.rem_euclid(len as i64) as usize)
    } else if candidate >= 0 && (candidate as usize) < len {
        Some(candidate as usize)
    } else {
        None
    }
}

/// Computes `N` continuous slots centered at `N / 2` around `base_idx`.
fn continuous_column_slots<const N: usize>(
    len: usize,
    base_idx: i64,
    looping: bool,
) -> [Option<usize>; N] {
    let half = (N / 2) as i64;
    let mut out = [None; N];
    for (slot, slot_out) in out.iter_mut().enumerate() {
        let offset = slot as i64 - half;
        *slot_out = slot_item_index(base_idx, offset, len, looping);
    }
    out
}

/// Computes the 9-slot `(offset -4..=+4)` visible item indices around `current_idx`.
#[cfg(test)]
fn visible_column_slots(
    len: usize,
    current_idx: usize,
    looping: bool,
) -> [Option<usize>; VISIBLE_ROWS] {
    let cur = if len == 0 {
        0
    } else {
        current_idx.min(len - 1) as i64
    };
    continuous_column_slots::<VISIBLE_ROWS>(len, cur, looping)
}

/// Cubic ease-out deceleration curve (`1 - (1 - t)^3`): snappy onset, silky zero-overshoot stop.
#[inline]
fn ease_out_cubic(t: f32) -> f32 {
    let clamped = t.clamp(0.0, 1.0);
    1.0 - (1.0 - clamped).powi(3)
}

/// Evaluates an active ease-out cubic glide at `elapsed_ms`, returning `(pos, finished)`.
#[inline]
fn sample_glide_position(
    start_pos: f32,
    end_pos: f32,
    elapsed_ms: f32,
    duration_ms: f32,
) -> (f32, bool) {
    if duration_ms <= 0.0 || elapsed_ms >= duration_ms || (end_pos - start_pos).abs() < 0.05 {
        return (end_pos, true);
    }
    let t = (elapsed_ms / duration_ms).clamp(0.0, 1.0);
    let pos = start_pos + (end_pos - start_pos) * ease_out_cubic(t);
    if (end_pos - pos).abs() < 0.05 {
        (end_pos, true)
    } else {
        (pos, false)
    }
}

/// WinUI 3 `LoopingSelector` row-click glide duration (`LoopingSelector_Partial.cpp:896`):
/// `180.0 + 35.0 * (|k| - 1)` ms ease-out cubic across all `|k|` intermediate rows.
#[inline]
fn click_glide_duration_ms(rows_away: usize) -> f32 {
    CLICK_GLIDE_BASE_MS + CLICK_GLIDE_PER_ROW_MS * (rows_away.saturating_sub(1) as f32)
}

/// Smooth deceleration glide duration (`185..=240ms`) for wheel notches and step buttons.
#[inline]
fn wheel_glide_duration_ms(distance_px: f32) -> f32 {
    let rows = (distance_px.abs() / ROW_HEIGHT).max(1.0);
    (WHEEL_GLIDE_MIN_MS + WHEEL_GLIDE_PER_EXTRA_ROW_MS * (rows - 1.0))
        .clamp(WHEEL_GLIDE_MIN_MS, WHEEL_GLIDE_MAX_MS)
}

/// Maps a discrete wheel `WheelDelta::Lines` vector to signed row steps (ignoring
/// horizontal-dominant swipes and clamping anomalous spikes to `±MAX_WHEEL_STEPS_PER_EVENT`).
#[inline]
fn wheel_line_steps(delta_x: f32, delta_y: f32) -> i32 {
    if !delta_y.is_finite() || delta_y == 0.0 || delta_x.abs() > delta_y.abs() {
        return 0;
    }
    let notches = (delta_y.abs() / 3.0).round().max(1.0) as i32;
    let signed = if delta_y < 0.0 { -notches } else { notches };
    signed.clamp(-MAX_WHEEL_STEPS_PER_EVENT, MAX_WHEEL_STEPS_PER_EVENT)
}

/// Advances a column's snapped `target_scroll` by `steps` rows from either `current_target`
/// (accumulating smooth multi-notch momentum in the same direction) or anchored to `live_pos`
/// when reversing direction mid-glide so the column immediately changes direction without drift.
#[inline]
fn next_target_after_step(
    live_pos: f32,
    current_target: f32,
    steps: i32,
    len: usize,
    looping: bool,
) -> f32 {
    if len <= 1 || steps == 0 {
        return snap_scroll_pos(current_target, len, looping);
    }
    let remaining = current_target - live_pos;
    let reversed = remaining.abs() > 0.5 && remaining.signum() != (steps as f32).signum();
    let base_row = if reversed {
        if steps < 0 {
            (live_pos / ROW_HEIGHT).ceil()
        } else {
            (live_pos / ROW_HEIGHT).floor()
        }
    } else {
        (current_target / ROW_HEIGHT).round()
    };
    let next = (base_row + steps as f32) * ROW_HEIGHT;
    let next = if next == 0.0 { 0.0 } else { next };
    clamp_scroll_pos(next, len, looping)
}

/// Shortest signed row distance from `from_idx` to `to_idx` (wrapping modulo `len` when
/// `looping == true`, direct signed difference when `looping == false`).
#[inline]
fn signed_step_distance(len: usize, from_idx: usize, to_idx: usize, looping: bool) -> i32 {
    if len <= 1 || from_idx == to_idx {
        return 0;
    }
    let from = from_idx.min(len - 1);
    let to = to_idx.min(len - 1);
    if looping {
        let fwd = (to + len - from) % len;
        let bwd = (from + len - to) % len;
        if fwd <= bwd {
            fwd as i32
        } else {
            -(bwd as i32)
        }
    } else {
        to as i32 - from as i32
    }
}

struct GlideContext {
    glide_id: u64,
    anim_id: Rc<Cell<u64>>,
    raf_task: Stored<Option<Spawned<()>>>,
    scroll_pos: Signal<f32>,
    is_scrolling: Signal<bool>,
    target_scroll: Rc<Cell<f32>>,
    start_pos: f32,
    end_pos: f32,
    start_time: Instant,
    duration_ms: f32,
    len: usize,
    looping: bool,
}

fn schedule_glide_frame(ctx: GlideContext) {
    let raf_slot = ctx.raf_task;
    let handle = request_animation_frame(move |now| {
        if ctx.anim_id.get() != ctx.glide_id {
            return;
        }
        let _ = ctx.raf_task.try_with(Option::take);
        let elapsed_ms = now.saturating_duration_since(ctx.start_time).as_secs_f32() * 1000.0;
        let (next_pos, finished) =
            sample_glide_position(ctx.start_pos, ctx.end_pos, elapsed_ms, ctx.duration_ms);
        if finished {
            let settled = rebase_settled_scroll(ctx.end_pos, ctx.len, ctx.looping);
            ctx.target_scroll.set(settled);
            batch(|| {
                ctx.scroll_pos.set(settled);
                ctx.is_scrolling.set(false);
            });
        } else {
            ctx.scroll_pos.set(next_pos);
            schedule_glide_frame(ctx);
        }
    });
    if let Some(prev) = raf_slot.try_with(|slot| slot.replace(handle)).flatten() {
        prev.cancel();
    }
}

/// Renders a single WinUI 3 `LoopingSelector` column as a synchronized `(base_col, overlay_col)`
/// pair sharing continuous virtual `scroll_pos`:
/// - `base_col`: `h(356px)` clipped interactive column with 13 continuous `40px` slots (`-6..=+6`)
///   rendered strictly in `FluentColors::text_primary()` (never white), scroll-suppressed hover
///   pills, multi-row click glides, accumulating wheel momentum / precision touchpad follow+snap,
///   keyboard navigation, and hover-only `34px` `RepeatButton` `▲`/`▼` overlays with opaque
///   flyout occlusion plate and transparent hover chrome (caret-ink darkening + hold-to-repeat).
/// - `overlay_col`: `h(40px)` clipped `pointer_events(None)` 3-slot (`-1, 0, +1`) white-text
///   (`FluentColors::text_on_accent_primary()`) clone translated by the exact same `frac_y` inside
///   the fixed `HighlightRect` band, reproducing WinUI 3's `MonochromaticOverlayPresenter`.
#[allow(clippy::too_many_arguments)]
fn picker_column(
    col_ref: ElementRef,
    items: Rc<Vec<SharedString>>,
    looping: bool,
    current_index: impl Fn() -> usize + 'static,
    on_select_index: impl Fn(usize) + 'static,
    on_focus_col: impl Fn() + 'static,
    on_move_col: impl Fn(i32) + 'static,
    on_commit: impl Fn() + 'static,
    col_label: &'static str,
    up_label: &'static str,
    down_label: &'static str,
) -> (View, View) {
    let (x1, y1, x2, y2) = FAST_OUT_SLOW_IN;
    let len = items.len();
    let always_populated = looping && len > 1;
    let cur_idx = computed(move || {
        if len == 0 {
            0
        } else {
            current_index().min(len - 1)
        }
    });
    let initial_idx = untracked(|| cur_idx.get());
    let initial_pos = (initial_idx as f32) * ROW_HEIGHT;

    let scroll_pos = signal(initial_pos);
    let is_scrolling = signal(false);
    let col_hovered = signal(false);
    let hovered_slot: Signal<Option<usize>> = signal(None);
    let pressed_slot: Signal<Option<usize>> = signal(None);

    let scroll_base_idx = computed(move || scroll_anchor_and_offset(scroll_pos.get()).0);
    let scroll_frac_y = computed(move || scroll_anchor_and_offset(scroll_pos.get()).1);
    let base_slots = computed(move || {
        continuous_column_slots::<RENDER_ROWS>(len, scroll_base_idx.get(), looping)
    });
    let overlay_slots = computed(move || {
        continuous_column_slots::<OVERLAY_ROWS>(len, scroll_base_idx.get(), looping)
    });

    let target_scroll = Rc::new(Cell::new(initial_pos));
    let committed_idx = Rc::new(Cell::new(initial_idx));
    let anim_id = Rc::new(Cell::new(0_u64));
    let raf_task: Stored<Option<Spawned<()>>> = stored(None);
    let touchpad_snap_task: Stored<Option<Spawned<()>>> = stored(None);

    let on_select_index: Rc<dyn Fn(usize)> = Rc::new(on_select_index);
    let on_focus_col: Rc<dyn Fn()> = Rc::new(on_focus_col);
    let on_move_col: Rc<dyn Fn(i32)> = Rc::new(on_move_col);
    let on_commit: Rc<dyn Fn()> = Rc::new(on_commit);

    {
        let anim_id_cleanup = Rc::clone(&anim_id);
        cleanup(move || {
            anim_id_cleanup.set(anim_id_cleanup.get().wrapping_add(1));
            if let Some(task) = raf_task.try_with(Option::take).flatten() {
                task.cancel();
            }
            if let Some(task) = touchpad_snap_task.try_with(Option::take).flatten() {
                task.cancel();
            }
        });
    }

    let launch_glide: Rc<dyn Fn(f32, f32, bool)> = {
        let anim_id = Rc::clone(&anim_id);
        let target_scroll = Rc::clone(&target_scroll);
        let committed_idx = Rc::clone(&committed_idx);
        let on_select_index = Rc::clone(&on_select_index);
        Rc::new(move |end_pos: f32, duration_ms: f32, notify_select: bool| {
            if len == 0 {
                return;
            }
            if let Some(task) = touchpad_snap_task.try_with(Option::take).flatten() {
                task.cancel();
            }
            if let Some(task) = raf_task.try_with(Option::take).flatten() {
                task.cancel();
            }
            let glide_id = anim_id.get().wrapping_add(1);
            anim_id.set(glide_id);

            let snapped_end = snap_scroll_pos(end_pos, len, looping);
            let next_idx = scroll_pos_to_item_index(snapped_end, len, looping);
            let prev_committed = committed_idx.replace(next_idx);
            if notify_select && next_idx != prev_committed {
                on_select_index(next_idx);
            }

            let start_pos = scroll_pos.get_untracked();
            if reduce_motion() || duration_ms <= 0.0 || (snapped_end - start_pos).abs() < 0.05 {
                let settled = rebase_settled_scroll(snapped_end, len, looping);
                target_scroll.set(settled);
                batch(|| {
                    hovered_slot.set(None);
                    pressed_slot.set(None);
                    scroll_pos.set(settled);
                    is_scrolling.set(false);
                });
                return;
            }

            target_scroll.set(snapped_end);
            batch(|| {
                hovered_slot.set(None);
                pressed_slot.set(None);
                is_scrolling.set(true);
            });
            schedule_glide_frame(GlideContext {
                glide_id,
                anim_id: Rc::clone(&anim_id),
                raf_task,
                scroll_pos,
                is_scrolling,
                target_scroll: Rc::clone(&target_scroll),
                start_pos,
                end_pos: snapped_end,
                start_time: nsh_core::time::now(),
                duration_ms,
                len,
                looping,
            });
        })
    };

    // Keep continuous `scroll_pos` synchronized when `draft` changes externally (e.g., surface
    // fallback arrow keys or re-opening the flyout mid-close fade).
    {
        let launch_ext = Rc::clone(&launch_glide);
        let committed_ext = Rc::clone(&committed_idx);
        let target_ext = Rc::clone(&target_scroll);
        effect(move || {
            let next = cur_idx.get();
            let prev = committed_ext.get();
            if next == prev {
                return;
            }
            let delta = signed_step_distance(len, prev, next, looping);
            let next_target =
                clamp_scroll_pos(target_ext.get() + (delta as f32) * ROW_HEIGHT, len, looping);
            let duration = if delta.unsigned_abs() <= 1 {
                WHEEL_GLIDE_MIN_MS
            } else {
                click_glide_duration_ms(delta.unsigned_abs() as usize)
            };
            launch_ext(next_target, duration, false);
        });
    }

    let step: Rc<dyn Fn(i32)> = {
        let launch = Rc::clone(&launch_glide);
        let target_scroll = Rc::clone(&target_scroll);
        Rc::new(move |delta: i32| {
            if len <= 1 || delta == 0 {
                return;
            }
            let live = scroll_pos.get_untracked();
            let next_target =
                next_target_after_step(live, target_scroll.get(), delta, len, looping);
            let dist = (next_target - live).abs();
            if dist < 0.05 && !is_scrolling.get_untracked() {
                return;
            }
            launch(next_target, wheel_glide_duration_ms(dist), true);
        })
    };

    let jump_to_index: Rc<dyn Fn(usize)> = {
        let launch = Rc::clone(&launch_glide);
        let target_scroll = Rc::clone(&target_scroll);
        Rc::new(move |dest_idx: usize| {
            if len <= 1 {
                return;
            }
            let clamped_dest = dest_idx.min(len - 1);
            let cur_target = target_scroll.get();
            let cur_target_idx = scroll_pos_to_item_index(cur_target, len, looping);
            let delta = signed_step_distance(len, cur_target_idx, clamped_dest, looping);
            if delta == 0 && !is_scrolling.get_untracked() {
                return;
            }
            let next_target =
                clamp_scroll_pos(cur_target + (delta as f32) * ROW_HEIGHT, len, looping);
            let rows_away = ((next_target - scroll_pos.get_untracked()).abs() / ROW_HEIGHT)
                .round()
                .max(1.0) as usize;
            launch(next_target, click_glide_duration_ms(rows_away), true);
        })
    };

    let make_step_btn = |glyph: SegoeGlyph, delta: i32, is_top: bool, a11y: &'static str| {
        let hovered = signal(false);
        let pressed = signal(false);
        let repeat_task: Stored<Option<Spawned<()>>> = stored(None);
        let step_btn = Rc::clone(&step);
        let on_focus_btn = Rc::clone(&on_focus_col);

        let can_step = move || {
            if len <= 1 {
                return false;
            }
            if looping {
                return true;
            }
            let cur = cur_idx.get().min(len - 1);
            if delta < 0 { cur > 0 } else { cur + 1 < len }
        };
        let can_step_untracked = move || {
            if len <= 1 {
                return false;
            }
            if looping {
                return true;
            }
            let cur = cur_idx.get_untracked().min(len - 1);
            if delta < 0 { cur > 0 } else { cur + 1 < len }
        };

        let stop_repeat = move || {
            if let Some(task) = repeat_task.try_with(Option::take).flatten() {
                task.cancel();
            }
        };
        cleanup(move || {
            stop_repeat();
        });

        let caret = canvas(move || {
            let active = (hovered.get() || pressed.get()) && col_hovered.get() && can_step();
            let color = if active {
                FluentColors::text_primary()
            } else {
                FluentColors::text_secondary()
            };
            paint_segoe_glyph(glyph, STEP_CARET_SIZE, resolve_color(color))
        })
        .size(px(STEP_CARET_SIZE))
        .transition_transform()
        .duration(move || {
            if reduce_motion() {
                0.0
            } else {
                DURATION_FASTER_MS
            }
        })
        .ease_bezier(x1, y1, x2, y2)
        .scale(move || {
            if pressed.get() && !reduce_motion() {
                STEP_BTN_PRESSED_SCALE
            } else {
                1.0_f32
            }
        })
        .pointer_events(PointerEvents::None);

        let mut btn = view()
            .absolute()
            .left(px(0.0))
            .right(px(0.0))
            .role(AccessibilityRole::Button)
            .label(a11y)
            .focusable(false)
            .h(px(STEP_BTN_HEIGHT))
            .px(px(4.0))
            .py(px(2.0))
            // Opaque flyout-matching mask plate occludes the top/bottom scrolled edge digit cleanly
            // while keeping hover/press chrome strictly transparent (caret ink darkens only),
            // matching WinUI 3 `DateTimePickerFlyout_themeresources.xaml:15-16,221-222`.
            .bg(FluentColors::acrylic_in_app_default())
            .items_center()
            .justify_center()
            .opacity(move || {
                if col_hovered.get() && can_step() {
                    1.0_f32
                } else {
                    0.0_f32
                }
            })
            .transition_opacity()
            .duration(move || {
                if reduce_motion() {
                    0.0
                } else {
                    DURATION_FASTER_MS
                }
            })
            .ease_bezier(x1, y1, x2, y2)
            .style_with(move |s| {
                if col_hovered.get() && can_step() {
                    s.pointer_events(PointerEvents::Auto)
                } else {
                    s.pointer_events(PointerEvents::None)
                }
            })
            .on_mouse_enter(move |_: &MouseEvent| {
                hovered.set(true);
                hovered_slot.set(None);
            })
            .on_mouse_leave(move |_: &MouseEvent| {
                hovered.set(false);
                pressed.set(false);
                stop_repeat();
            })
            .on_press_down(move |_: &PressEvent| {
                col_ref.focus();
                on_focus_btn();
                stop_repeat();
                if !can_step_untracked() {
                    hovered.set(false);
                    pressed.set(false);
                    return;
                }
                pressed.set(true);
                step_btn(delta);
                if !can_step_untracked() {
                    hovered.set(false);
                    pressed.set(false);
                    return;
                }
                let step_repeat = Rc::clone(&step_btn);
                let task = spawn(async move {
                    timer(Duration::from_millis(STEP_REPEAT_INITIAL_DELAY_MS)).await;
                    loop {
                        if !pressed.get_untracked()
                            || !col_hovered.get_untracked()
                            || !can_step_untracked()
                        {
                            break;
                        }
                        step_repeat(delta);
                        if !can_step_untracked() {
                            hovered.set(false);
                            pressed.set(false);
                            break;
                        }
                        timer(Duration::from_millis(STEP_REPEAT_INTERVAL_MS)).await;
                    }
                });
                if let Some(prev) = repeat_task.try_with(|slot| slot.replace(task)).flatten() {
                    prev.cancel();
                }
            })
            .on_press_up(move |_: &PressEvent| {
                pressed.set(false);
                stop_repeat();
            })
            .child(
                view()
                    .w_full()
                    .h_full()
                    .items_center()
                    .justify_center()
                    .pointer_events(PointerEvents::None)
                    .child(caret),
            );

        btn = if is_top {
            btn.top(px(0.0))
        } else {
            btn.bottom(px(0.0))
        };
        btn
    };

    let step_wheel = Rc::clone(&step);
    let step_key = Rc::clone(&step);
    let jump_key = Rc::clone(&jump_to_index);
    let on_focus_evt = Rc::clone(&on_focus_col);
    let move_col_key = Rc::clone(&on_move_col);
    let commit_key = Rc::clone(&on_commit);

    let anim_id_wheel = Rc::clone(&anim_id);
    let target_scroll_wheel = Rc::clone(&target_scroll);
    let committed_wheel = Rc::clone(&committed_idx);
    let on_select_wheel = Rc::clone(&on_select_index);
    let launch_wheel = Rc::clone(&launch_glide);

    let col = view()
        .element_ref(&col_ref)
        .group()
        .relative()
        .flex_1()
        .h(px(FLYOUT_BODY_HEIGHT))
        .overflow_hidden()
        .role(AccessibilityRole::Adjustable)
        .label(col_label)
        .focusable(true)
        .capture_keys(column_key_capture())
        .flex_col()
        .items_stretch()
        .on_focus(move || on_focus_evt())
        .on_mouse_enter(move |_: &MouseEvent| col_hovered.set(true))
        .on_mouse_leave(move |_: &MouseEvent| {
            col_hovered.set(false);
            hovered_slot.set(None);
            pressed_slot.set(None);
        })
        .on_wheel(move |ev: &WheelEvent| match ev.delta {
            WheelDelta::Lines(l) => {
                let steps = wheel_line_steps(l.x, l.y);
                if steps != 0 {
                    step_wheel(steps);
                }
            }
            WheelDelta::Points(p) => {
                let dx = p.x.0;
                let dy = p.y.0;
                if len <= 1 || !dy.is_finite() || dy == 0.0 || dx.abs() > dy.abs() {
                    return;
                }
                let live_pos = scroll_pos.get_untracked();
                let max_step_px = (MAX_WHEEL_STEPS_PER_EVENT as f32) * ROW_HEIGHT;
                let next_pos =
                    clamp_scroll_pos(live_pos + dy.clamp(-max_step_px, max_step_px), len, looping);
                let snapped = snap_scroll_pos(next_pos, len, looping);
                if (next_pos - live_pos).abs() < 1e-4
                    && (next_pos - snapped).abs() < 0.05
                    && !is_scrolling.get_untracked()
                {
                    return;
                }

                if let Some(task) = raf_task.try_with(Option::take).flatten() {
                    task.cancel();
                }
                if let Some(task) = touchpad_snap_task.try_with(Option::take).flatten() {
                    task.cancel();
                }
                let glide_id = anim_id_wheel.get().wrapping_add(1);
                anim_id_wheel.set(glide_id);

                target_scroll_wheel.set(snapped);
                let next_idx = scroll_pos_to_item_index(snapped, len, looping);
                if committed_wheel.replace(next_idx) != next_idx {
                    on_select_wheel(next_idx);
                }

                batch(|| {
                    hovered_slot.set(None);
                    pressed_slot.set(None);
                    scroll_pos.set(next_pos);
                    is_scrolling.set(true);
                });

                let anim_id_snap = Rc::clone(&anim_id_wheel);
                let launch_snap = Rc::clone(&launch_wheel);
                let snap_task =
                    set_timeout(Duration::from_millis(TOUCHPAD_SNAP_IDLE_MS), move || {
                        if anim_id_snap.get() != glide_id {
                            return;
                        }
                        let cur_live = scroll_pos.get_untracked();
                        let snap_target = snap_scroll_pos(cur_live, len, looping);
                        launch_snap(snap_target, TOUCHPAD_SNAP_GLIDE_MS, true);
                    });
                if let Some(prev) = touchpad_snap_task
                    .try_with(|slot| slot.replace(snap_task))
                    .flatten()
                {
                    prev.cancel();
                }
            }
        })
        .on_key_down(move |ev: &KeyEvent| {
            if ev.modifiers.ctrl || ev.modifiers.alt || ev.modifiers.cmd {
                return;
            }
            match ev.key.as_ref() {
                "ArrowUp" => step_key(-1),
                "ArrowDown" => step_key(1),
                "Home" if !ev.repeat && len > 0 => jump_key(0),
                "End" if !ev.repeat && len > 0 => jump_key(len - 1),
                "ArrowLeft" if !ev.repeat => move_col_key(-1),
                "ArrowRight" if !ev.repeat => move_col_key(1),
                "Enter" if !ev.repeat => commit_key(),
                _ => {}
            }
        });

    let mut rows_stack = view()
        .absolute()
        .left(px(0.0))
        .right(px(0.0))
        .top(px(ROW_STACK_TOP))
        .h(px(ROW_STACK_HEIGHT))
        .flex_col()
        .items_stretch()
        .translate_y(move || px(scroll_frac_y.get()));

    for slot in 0..RENDER_ROWS {
        let is_center = slot == RENDER_CENTER_SLOT;
        let slot_offset = slot as i64 - RENDER_CENTER_SLOT as i64;
        let items_label = Rc::clone(&items);
        let on_focus_row = Rc::clone(&on_focus_col);
        let launch_click = Rc::clone(&launch_glide);

        // Base column layer ALWAYS renders in `text_primary()` (or `text_secondary()` when
        // resting & pressed); white center text is rendered exclusively by the clipped
        // `HighlightRect` overlay band so glyphs never teleport white outside the blue band.
        let row_text =
            text(
                move || match base_slots.get()[slot].and_then(|idx| items_label.get(idx)) {
                    Some(s) => s.clone(),
                    None => SharedString::from(""),
                },
            )
            .text_size(px(TYPE_BODY))
            .line_height(px(LINE_HEIGHT_BODY))
            .font_weight(FontWeight::NORMAL)
            .text_color(move || {
                if !is_center && !is_scrolling.get() && pressed_slot.get() == Some(slot) {
                    FluentColors::text_secondary()
                } else {
                    FluentColors::text_primary()
                }
            })
            .pointer_events(PointerEvents::None);

        let row_inner = view()
            .focusable(false)
            .w_full()
            .h(px(ROW_HEIGHT))
            .px(px(4.0))
            .py(px(2.0))
            .items_center()
            .justify_center()
            .on_mouse_enter(move |_: &MouseEvent| {
                if !is_scrolling.get_untracked() && !is_center {
                    hovered_slot.set(Some(slot));
                }
            })
            .on_mouse_leave(move |_: &MouseEvent| {
                if hovered_slot.get_untracked() == Some(slot) {
                    hovered_slot.set(None);
                }
                if pressed_slot.get_untracked() == Some(slot) {
                    pressed_slot.set(None);
                }
            })
            .on_press_down(move |_: &PressEvent| {
                if !is_center
                    && !is_scrolling.get_untracked()
                    && base_slots.get_untracked()[slot].is_some()
                {
                    pressed_slot.set(Some(slot));
                }
            })
            .on_press_up(move |_: &PressEvent| {
                if pressed_slot.get_untracked() == Some(slot) {
                    pressed_slot.set(None);
                }
            })
            .on_press(move |_: &PressEvent| {
                col_ref.focus();
                on_focus_row();
                let live_pos = scroll_pos.get_untracked();
                let (base_idx, _) = scroll_anchor_and_offset(live_pos);
                if slot_item_index(base_idx, slot_offset, len, looping).is_none() {
                    return;
                }
                let clicked_virtual = base_idx + slot_offset;
                let desired = clamp_scroll_pos((clicked_virtual as f32) * ROW_HEIGHT, len, looping);
                if (desired - live_pos).abs() < 0.05 && !is_scrolling.get_untracked() {
                    return;
                }
                let rows_away = ((desired - live_pos).abs() / ROW_HEIGHT).round().max(1.0) as usize;
                launch_click(desired, click_glide_duration_ms(rows_away), true);
            })
            .child(
                view()
                    .w_full()
                    .h_full()
                    .rounded(px(CONTROL_CORNER_RADIUS))
                    .items_center()
                    .justify_center()
                    .bg(move || {
                        if is_center || is_scrolling.get() {
                            return AdaptiveColor::TRANSPARENT;
                        }
                        if !always_populated && base_slots.get()[slot].is_none() {
                            return AdaptiveColor::TRANSPARENT;
                        }
                        if pressed_slot.get() == Some(slot) {
                            FluentColors::subtle_tertiary()
                        } else if hovered_slot.get() == Some(slot) {
                            FluentColors::subtle_secondary()
                        } else {
                            AdaptiveColor::TRANSPARENT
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
                    .child(row_text),
            );

        rows_stack = rows_stack.child(row_inner);
    }

    let focus_overlay = view()
        .absolute()
        .inset(px(3.0))
        .rounded(px(CONTROL_CORNER_RADIUS))
        .pointer_events(PointerEvents::None)
        .group_focus_visible(focus_ring);

    let base_col = col
        .child(rows_stack)
        .child(focus_overlay)
        .child(make_step_btn(SegoeGlyph::CaretUpSolid8, -1, true, up_label))
        .child(make_step_btn(
            SegoeGlyph::CaretDownSolid8,
            1,
            false,
            down_label,
        ));

    // Synchronized 3-slot (`-1, 0, +1`) white-text overlay clipped strictly inside the `40px`
    // `HighlightRect` band, translated by the exact same `scroll_frac_y` (`0.00px` alignment).
    let mut overlay_rows_stack = view()
        .absolute()
        .left(px(0.0))
        .right(px(0.0))
        .top(px(OVERLAY_STACK_TOP))
        .h(px(OVERLAY_STACK_HEIGHT))
        .flex_col()
        .items_stretch()
        .pointer_events(PointerEvents::None)
        .translate_y(move || px(scroll_frac_y.get()));

    for slot in 0..OVERLAY_ROWS {
        let items_overlay = Rc::clone(&items);
        let overlay_text =
            text(
                move || match overlay_slots.get()[slot].and_then(|idx| items_overlay.get(idx)) {
                    Some(s) => s.clone(),
                    None => SharedString::from(""),
                },
            )
            .text_size(px(TYPE_BODY))
            .line_height(px(LINE_HEIGHT_BODY))
            .font_weight(FontWeight::NORMAL)
            .text_color(FluentColors::text_on_accent_primary())
            .pointer_events(PointerEvents::None);

        let overlay_row = view()
            .w_full()
            .h(px(ROW_HEIGHT))
            .px(px(4.0))
            .py(px(2.0))
            .items_center()
            .justify_center()
            .pointer_events(PointerEvents::None)
            .child(
                view()
                    .w_full()
                    .h_full()
                    .items_center()
                    .justify_center()
                    .pointer_events(PointerEvents::None)
                    .child(overlay_text),
            );

        overlay_rows_stack = overlay_rows_stack.child(overlay_row);
    }

    let overlay_col = view()
        .relative()
        .flex_1()
        .h(px(HIGHLIGHT_BAND_HEIGHT))
        .overflow_hidden()
        .pointer_events(PointerEvents::None)
        .child(overlay_rows_stack);

    (base_col, overlay_col)
}

/// Action button (`✓` accept or `×` cancel) in the `39px` 50/50 bottom bar of `TimePickerFlyout`.
fn flyout_action_button(
    glyph: SegoeGlyph,
    glyph_size: f32,
    a11y_label: &'static str,
    on_click: impl Fn() + 'static,
) -> impl IntoElement {
    let (x1, y1, x2, y2) = FAST_OUT_SLOW_IN;
    let hovered = signal(false);
    let pressed = signal(false);

    let icon = canvas(move || {
        let color = if pressed.get() {
            FluentColors::text_secondary()
        } else {
            FluentColors::text_primary()
        };
        paint_segoe_glyph(glyph, glyph_size, resolve_color(color))
    })
    .size(px(glyph_size))
    .pointer_events(PointerEvents::None);

    view()
        .group()
        .flex_1()
        .h_full()
        .p(px(4.0))
        .role(AccessibilityRole::Button)
        .label(a11y_label)
        .focusable(true)
        .items_center()
        .justify_center()
        .on_mouse_enter(move |_: &MouseEvent| hovered.set(true))
        .on_mouse_leave(move |_: &MouseEvent| {
            hovered.set(false);
            pressed.set(false);
        })
        .on_press_down(move |_: &PressEvent| pressed.set(true))
        .on_press_up(move |_: &PressEvent| pressed.set(false))
        // `nsh-core` natively activates focused `on_press` controls on Enter/Space (no duplicate `on_key_down`).
        .on_press(move |_: &PressEvent| on_click())
        .child(
            view()
                .w_full()
                .h_full()
                .rounded(px(CONTROL_CORNER_RADIUS))
                .items_center()
                .justify_center()
                .group_focus_visible(focus_ring)
                .bg(move || {
                    if pressed.get() {
                        FluentColors::subtle_tertiary()
                    } else if hovered.get() {
                        FluentColors::subtle_secondary()
                    } else {
                        AdaptiveColor::TRANSPARENT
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
                .child(icon),
        )
}

/// Official Microsoft WinUI 3 `TimePicker` with an anchored `TimePickerFlyout`.
pub fn time_picker(
    value: impl Fn() -> ClockTime + 'static,
    format: ClockFormat,
    minute_increment: u8,
    on_change: impl Fn(ClockTime) + 'static,
) -> impl IntoElement {
    let fast_out_slow_in = bezier_easing(FAST_OUT_SLOW_IN);
    let value_fn: Rc<dyn Fn() -> ClockTime> = Rc::new(value);
    let on_change: Rc<dyn Fn(ClockTime)> = Rc::new(on_change);
    let inc = ClockTime::normalize_increment(minute_increment);
    let stops_len = ((59 / inc) + 1) as usize;

    // Pre-allocate static column label tables once per `time_picker` instance so opening the
    // flyout performs zero string formatting or vector allocations.
    let hour_items: Rc<Vec<SharedString>> = Rc::new(match format {
        ClockFormat::Hour24 => (0..24).map(format_hour_display).collect(),
        ClockFormat::Hour12 => (1..=12).map(format_hour_display).collect(),
    });
    let minute_items: Rc<Vec<SharedString>> = Rc::new(
        ClockTime::minute_stops(inc)
            .into_iter()
            .map(|m| SharedString::from(format!("{m:02}")))
            .collect(),
    );
    let period_items: Rc<Vec<SharedString>> = Rc::new(vec![
        SharedString::from(PERIOD_AM_LABEL),
        SharedString::from(PERIOD_PM_LABEL),
    ]);

    let col_count: usize = if format == ClockFormat::Hour12 { 3 } else { 2 };
    let initial_col: usize = if format == ClockFormat::Hour12 { 1 } else { 0 };

    let open = signal(false);
    let mounted = signal(false);
    let closing = signal(false);
    let generation = stored(0_u64);
    let hovered = signal(false);
    let pressed = signal(false);
    let closed_by_outside = stored(false);
    let box_size = signal((TIME_PICKER_MIN_WIDTH, TIME_PICKER_TRIGGER_HEIGHT));
    let draft = signal(untracked(|| value_fn()).snapped(inc));
    let active_col = signal(initial_col);

    let trigger_ref = element_ref();
    let popup_ref = element_ref();
    let period_col_ref = element_ref();
    let hour_col_ref = element_ref();
    let minute_col_ref = element_ref();

    let popup_opacity = animated_value(0.0_f32);
    let popup_ty = animated_value(0.0_f32);

    let bg_anim = animated_value(0.0_f32);
    let bg_paint = bg_anim.interpolate_colors(
        &[0.0, 1.0, 2.0],
        &[
            FluentColors::control_default(),
            FluentColors::control_secondary(),
            FluentColors::control_tertiary(),
        ],
    );
    cleanup(move || {
        bg_anim.stop();
        popup_opacity.stop();
        popup_ty.stop();
    });

    let last_bg_target = Cell::new(0.0_f32);
    effect(move || {
        let target = if pressed.get() {
            2.0
        } else if hovered.get() {
            1.0
        } else {
            0.0
        };
        if (target - last_bg_target.get()).abs() > 1e-3 {
            last_bg_target.set(target);
            if reduce_motion() {
                bg_anim.set(target);
            } else {
                let _ = bg_anim.timing(target, DURATION_FASTER_MS, fast_out_slow_in);
            }
        }
    });

    // Manage flyout mount/open/close animation lifecycle, task cleanup, and focus restoration.
    effect(move || {
        if open.get() {
            let g = generation.get().wrapping_add(1);
            generation.replace(g);
            closed_by_outside.replace(false);
            let was_mounted = mounted.get_untracked();
            let was_closing = closing.get_untracked();
            let was_open = was_mounted && !was_closing;
            mounted.set(true);
            closing.set(false);
            if !was_open {
                popup_opacity.stop();
                popup_ty.stop();
                if reduce_motion() {
                    popup_opacity.set(1.0);
                    popup_ty.set(0.0);
                } else if was_mounted && was_closing {
                    // Re-opened mid-exit fade: smoothly recover from current opacity/offset.
                    let _ = popup_opacity.timing(1.0, DURATION_FASTER_MS, fast_out_slow_in);
                    let _ = popup_ty.timing(0.0, DURATION_FAST_MS, fast_out_slow_in);
                } else {
                    popup_opacity.set(0.0);
                    popup_ty.set(POPUP_ENTER_OFFSET_Y);
                    let _ = popup_opacity.timing(1.0, DURATION_FAST_MS, fast_out_slow_in);
                    let _ = popup_ty.timing(0.0, DURATION_FAST_MS, fast_out_slow_in);
                }
                active_col.set(initial_col);
                let raf = request_animation_frame(move |_| {
                    if open.get_untracked() {
                        hour_col_ref.focus();
                    }
                });
                cleanup(move || raf.cancel());
            }
        } else if mounted.get_untracked() && !closing.get_untracked() {
            if !closed_by_outside.replace(false) {
                trigger_ref.focus_back(popup_ref);
            }
            let g = generation.get().wrapping_add(1);
            generation.replace(g);
            if reduce_motion() {
                popup_opacity.stop();
                popup_ty.stop();
                mounted.set(false);
                closing.set(false);
            } else {
                closing.set(true);
                popup_opacity.stop();
                let fade_end = popup_opacity.timing(0.0, DURATION_FASTER_MS, Easing::Linear);
                let task = spawn(async move {
                    let _ = fade_end.await;
                    if generation.get() == g {
                        mounted.set(false);
                        closing.set(false);
                    }
                });
                cleanup(move || task.cancel());
            }
        }
    });

    let toggle_open: Rc<dyn Fn()> = {
        let value_fn = Rc::clone(&value_fn);
        Rc::new(move || {
            let next = !open.get_untracked();
            if next {
                draft.set(untracked(|| value_fn()).snapped(inc));
            }
            open.set(next);
        })
    };

    let trigger_chrome = canvas(move || {
        let (w, h) = box_size.get();
        if w <= 2.0 || h <= 2.0 {
            return Painter::new();
        }
        if pressed.get() {
            paint_inner_border_edge_chrome(
                Painter::new(),
                w,
                h,
                CONTROL_CORNER_RADIUS,
                &bg_paint,
                resolve_color(FluentColors::control_stroke_default()),
            )
        } else {
            paint_inner_border_edge_chrome(
                Painter::new(),
                w,
                h,
                CONTROL_CORNER_RADIUS,
                &bg_paint,
                control_elevation_gradient(h, dark()),
            )
        }
    })
    .absolute()
    .inset(px(0.0))
    .pointer_events(PointerEvents::None);

    let cell_text_color = move || {
        if pressed.get() {
            FluentColors::text_secondary()
        } else {
            FluentColors::text_primary()
        }
    };

    let val_hour = Rc::clone(&value_fn);
    let hour_cell = view()
        .flex_1()
        .h_full()
        .pt(px(TIME_PICKER_CELL_PAD_TOP))
        .pb(px(TIME_PICKER_CELL_PAD_BOTTOM))
        .items_center()
        .justify_center()
        .pointer_events(PointerEvents::None)
        .child(
            text(move || {
                let t = val_hour();
                let h = match format {
                    ClockFormat::Hour24 => t.hour,
                    ClockFormat::Hour12 => t.hour_12().0,
                };
                format_hour_display(h)
            })
            .text_size(px(TYPE_BODY))
            .line_height(px(LINE_HEIGHT_BODY))
            .font_weight(FontWeight::NORMAL)
            .text_color(cell_text_color),
        );

    let val_min = Rc::clone(&value_fn);
    let minute_cell = view()
        .flex_1()
        .h_full()
        .pt(px(TIME_PICKER_CELL_PAD_TOP))
        .pb(px(TIME_PICKER_CELL_PAD_BOTTOM))
        .items_center()
        .justify_center()
        .pointer_events(PointerEvents::None)
        .child(
            text(move || {
                let t = val_min();
                SharedString::from(format!("{:02}", t.minute))
            })
            .text_size(px(TYPE_BODY))
            .line_height(px(LINE_HEIGHT_BODY))
            .font_weight(FontWeight::NORMAL)
            .text_color(cell_text_color),
        );

    let trigger_divider = || {
        view()
            .w(px(STROKE_THIN))
            .h(px(TIME_PICKER_TRIGGER_HEIGHT - 2.0 * STROKE_THIN))
            .my(px(STROKE_THIN))
            .flex_shrink(0.0)
            .bg(FluentColors::control_stroke_default())
            .pointer_events(PointerEvents::None)
    };

    let toggle_press = Rc::clone(&toggle_open);
    let open_alt_down = Rc::clone(&toggle_open);
    let mut trigger = view()
        .element_ref(&trigger_ref)
        .relative()
        .role(AccessibilityRole::Button)
        .accessibility_state(move || AccessibilityState {
            has_popup: true,
            expanded: Some(open.get()),
            ..Default::default()
        })
        .focusable(true)
        .w(px(TIME_PICKER_MIN_WIDTH))
        .min_w(px(TIME_PICKER_MIN_WIDTH))
        .min_h(px(TIME_PICKER_TRIGGER_HEIGHT))
        .h(px(TIME_PICKER_TRIGGER_HEIGHT))
        .rounded(px(CONTROL_CORNER_RADIUS))
        .flex_row()
        .items_center()
        .focus_visible(focus_ring)
        .on_mouse_enter(move |_: &MouseEvent| hovered.set(true))
        .on_mouse_leave(move |_: &MouseEvent| {
            hovered.set(false);
            pressed.set(false);
        })
        .on_press_down(move |_: &PressEvent| pressed.set(true))
        .on_press_up(move |_: &PressEvent| pressed.set(false))
        // `nsh-core` natively fires `on_press` for Enter/Space on focused controls, and
        // `overlay().anchor(&trigger_ref)` excludes the trigger from `on_press_outside`, so
        // clicking or activating while open toggles cleanly closed without re-opening.
        .on_press(move |_: &PressEvent| toggle_press())
        .on_key_down(move |ev: &KeyEvent| {
            if !ev.repeat
                && ev.modifiers.alt
                && !ev.modifiers.ctrl
                && !ev.modifiers.cmd
                && (ev.key.as_ref() == "ArrowDown" || ev.code.as_ref() == "ArrowDown")
                && !open.get_untracked()
            {
                open_alt_down();
            }
        })
        .on_layout(move |b: &Bounds<Points>| {
            let w = b.size.width.0;
            let h = b.size.height.0;
            let (pw, ph) = box_size.get_untracked();
            if (pw - w).abs() > 0.01 || (ph - h).abs() > 0.01 {
                box_size.set((w, h));
            }
        })
        .child(trigger_chrome);

    if format == ClockFormat::Hour12 {
        let val_period = Rc::clone(&value_fn);
        let period_cell = view()
            .flex_1()
            .h_full()
            .pt(px(TIME_PICKER_CELL_PAD_TOP))
            .pb(px(TIME_PICKER_CELL_PAD_BOTTOM))
            .items_center()
            .justify_center()
            .pointer_events(PointerEvents::None)
            .child(
                text(move || {
                    let (_, is_pm) = val_period().hour_12();
                    SharedString::from(if is_pm {
                        PERIOD_PM_LABEL
                    } else {
                        PERIOD_AM_LABEL
                    })
                })
                .text_size(px(TYPE_BODY))
                .line_height(px(LINE_HEIGHT_BODY))
                .font_weight(FontWeight::NORMAL)
                .text_color(cell_text_color),
            );
        trigger = trigger.child(period_cell).child(trigger_divider());
    }

    trigger = trigger
        .child(hour_cell)
        .child(trigger_divider())
        .child(minute_cell);

    let on_change_for_flyout = Rc::clone(&on_change);
    let hour_items_flyout = Rc::clone(&hour_items);
    let minute_items_flyout = Rc::clone(&minute_items);
    let period_items_flyout = Rc::clone(&period_items);

    let flyout_overlay = when(
        move || mounted.get(),
        move || {
            let commit: Rc<dyn Fn()> = {
                let on_change = Rc::clone(&on_change_for_flyout);
                Rc::new(move || {
                    closed_by_outside.replace(false);
                    on_change(draft.get_untracked());
                    open.set(false);
                })
            };

            let focus_col = move |idx: usize| {
                let clamped = idx.min(col_count - 1);
                active_col.set(clamped);
                match (format, clamped) {
                    (ClockFormat::Hour12, 0) => period_col_ref.focus(),
                    (ClockFormat::Hour12, 1) | (ClockFormat::Hour24, 0) => hour_col_ref.focus(),
                    _ => minute_col_ref.focus(),
                }
            };
            let move_col = move |delta: i32| {
                let cur = active_col.get_untracked() as i32;
                let next = (cur + delta).clamp(0, (col_count - 1) as i32) as usize;
                focus_col(next);
            };
            let step_active_col = move |delta: i32| {
                let cur = draft.get_untracked();
                let next = match (format, active_col.get_untracked()) {
                    (ClockFormat::Hour12, 0) => {
                        let (_, is_pm) = cur.hour_12();
                        let next_pm = if delta < 0 {
                            false
                        } else if delta > 0 {
                            true
                        } else {
                            is_pm
                        };
                        cur.with_period(next_pm)
                    }
                    (ClockFormat::Hour12, 1) | (ClockFormat::Hour24, 0) => {
                        cur.step_hour(format, delta)
                    }
                    _ => cur.step_minute(inc, delta),
                };
                draft.set(next);
            };

            let hour_col_idx = initial_col;
            let minute_col_idx = col_count - 1;
            let commit_hour = Rc::clone(&commit);
            let (hour_col, hour_overlay) = picker_column(
                hour_col_ref,
                Rc::clone(&hour_items_flyout),
                true,
                move || {
                    let cur = draft.get();
                    match format {
                        ClockFormat::Hour24 => cur.hour as usize,
                        ClockFormat::Hour12 => (cur.hour_12().0 - 1) as usize,
                    }
                },
                move |idx| {
                    let cur = draft.get_untracked();
                    let updated = match format {
                        ClockFormat::Hour24 => ClockTime::new(idx as u8, cur.minute),
                        ClockFormat::Hour12 => {
                            let (_, is_pm) = cur.hour_12();
                            ClockTime::from_12h((idx + 1) as u8, is_pm, cur.minute)
                        }
                    };
                    draft.set(updated);
                },
                move || active_col.set(hour_col_idx),
                move_col,
                move || commit_hour(),
                "Hour",
                "Previous hour",
                "Next hour",
            );

            let minute_looping = stops_len > 1;
            let commit_minute = Rc::clone(&commit);
            let (minute_col, minute_overlay) = picker_column(
                minute_col_ref,
                Rc::clone(&minute_items_flyout),
                minute_looping,
                move || (ClockTime::snap_minute(draft.get().minute, inc) / inc) as usize,
                move |idx| {
                    if idx < stops_len {
                        let cur = draft.get_untracked();
                        draft.set(ClockTime::new(cur.hour, (idx as u8) * inc));
                    }
                },
                move || active_col.set(minute_col_idx),
                move_col,
                move || commit_minute(),
                "Minute",
                "Previous minute",
                "Next minute",
            );

            let col_divider = || {
                view()
                    .w(px(STROKE_THIN))
                    .h_full()
                    .flex_shrink(0.0)
                    .bg(FluentColors::divider_stroke())
                    .pointer_events(PointerEvents::None)
            };

            let overlay_spacer = || {
                view()
                    .w(px(STROKE_THIN))
                    .h_full()
                    .flex_shrink(0.0)
                    .pointer_events(PointerEvents::None)
            };

            let mut columns_row = view()
                .w_full()
                .h(px(FLYOUT_BODY_HEIGHT))
                .flex_row()
                .items_stretch();

            // `overlay_columns_row` expands `-4px` on each horizontal side inside the `left(4px)`/
            // `right(4px)` `HighlightRect` so each column's white-text clip shares 0.00px-identical
            // flex geometry with `columns_row`.
            let mut overlay_columns_row = view()
                .absolute()
                .left(px(-4.0))
                .right(px(-4.0))
                .top(px(0.0))
                .h(px(HIGHLIGHT_BAND_HEIGHT))
                .flex_row()
                .items_stretch()
                .pointer_events(PointerEvents::None);

            if format == ClockFormat::Hour12 {
                let commit_period = Rc::clone(&commit);
                let (period_col, period_overlay) = picker_column(
                    period_col_ref,
                    Rc::clone(&period_items_flyout),
                    false,
                    move || usize::from(draft.get().hour_12().1),
                    move |idx| {
                        let cur = draft.get_untracked();
                        draft.set(cur.with_period(idx == 1));
                    },
                    move || active_col.set(0),
                    move_col,
                    move || commit_period(),
                    "Period",
                    "AM",
                    "PM",
                );
                columns_row = columns_row.child(period_col).child(col_divider());
                overlay_columns_row = overlay_columns_row
                    .child(period_overlay)
                    .child(overlay_spacer());
            }

            columns_row = columns_row
                .child(hour_col)
                .child(col_divider())
                .child(minute_col);
            overlay_columns_row = overlay_columns_row
                .child(hour_overlay)
                .child(overlay_spacer())
                .child(minute_overlay);

            let highlight_ref = element_ref();
            let highlight_ready = signal(false);

            // Fixed centered 40px `HighlightRect` overlay band (`MonochromaticOverlayPresenter`):
            // sits above `columns_row` with `pointer_events(None)` and opaque `accent_default` fill
            // so dark base glyphs are cleanly masked and synchronized white glyphs clip pixel-exact
            // at `y = 158..198` with zero AA halo or white-text teleporting.
            let highlight_band = view()
                .element_ref(&highlight_ref)
                .absolute()
                .left(px(4.0))
                .right(px(4.0))
                .top(px(HIGHLIGHT_BAND_TOP))
                .h(px(HIGHLIGHT_BAND_HEIGHT))
                .rounded(px(CONTROL_CORNER_RADIUS))
                .bg(FluentColors::accent_default)
                .overflow_hidden()
                .pointer_events(PointerEvents::None)
                .on_layout(move |_: &Bounds<Points>| {
                    if !highlight_ready.get_untracked() {
                        highlight_ready.set(true);
                    }
                })
                .child(overlay_columns_row);

            let picker_body = view()
                .relative()
                .w_full()
                .h(px(FLYOUT_BODY_HEIGHT))
                .overflow_hidden()
                .child(columns_row)
                .child(highlight_band);

            let separator = view()
                .w_full()
                .h(px(STROKE_THIN))
                .bg(FluentColors::divider_stroke());

            let commit_btn = Rc::clone(&commit);
            let commit_surface = Rc::clone(&commit);

            let action_bar = view()
                .w_full()
                .h(px(ACTION_BAR_HEIGHT))
                .flex_row()
                .items_stretch()
                .child(flyout_action_button(
                    SegoeGlyph::Accept,
                    ACCEPT_GLYPH_SIZE,
                    "Accept",
                    move || commit_btn(),
                ))
                .child(flyout_action_button(
                    SegoeGlyph::ChromeClose,
                    CANCEL_GLYPH_SIZE,
                    "Cancel",
                    move || {
                        closed_by_outside.replace(false);
                        open.set(false);
                    },
                ));

            // Lock the popup's full `THEME_SHADOW_32` extent into `drawn_area` from Frame 0 so
            // `NshPopup` allocates its final HWND bounds once on open and never calls
            // `SetWindowPos` mid-animation.
            let shadow_reserve_outset =
                (THEME_SHADOW_32.key_offset_y.abs() + 1.5 * THEME_SHADOW_32.key_blur).ceil() + 2.0;
            let shadow_bounds_reserve = view()
                .absolute()
                .inset(px(-shadow_reserve_outset))
                .pointer_events(PointerEvents::None);

            // Drop shadow lives directly on `acrylic_in_app_surface` (NOT the outer `p(1px)`
            // wrapper) so the shadow cutout matches the inner surface + flush `outline(1px)` with
            // zero fractional-DPI white gap at 125%/150%/175%/225% scales.
            let surface = view()
                .element_ref(&popup_ref)
                .relative()
                .max_h(px(FLYOUT_TOTAL_HEIGHT))
                .focusable(true)
                .capture_keys(surface_key_capture())
                .p(px(STROKE_THIN))
                .on_key_down(move |ev: &KeyEvent| {
                    if ev.modifiers.ctrl || ev.modifiers.alt || ev.modifiers.cmd {
                        return;
                    }
                    match ev.key.as_ref() {
                        "ArrowUp" => step_active_col(-1),
                        "ArrowDown" => step_active_col(1),
                        "ArrowLeft" if !ev.repeat => move_col(-1),
                        "ArrowRight" if !ev.repeat => move_col(1),
                        "Enter" if !ev.repeat => commit_surface(),
                        _ => {}
                    }
                })
                .child(shadow_bounds_reserve)
                .child(
                    acrylic_in_app_surface(
                        FLYOUT_CORNER_RADIUS,
                        FluentColors::surface_stroke_flyout(),
                    )
                    .style_with(|s| s.shadow(elevation_shadows(THEME_SHADOW_32)))
                    .role(AccessibilityRole::Dialog)
                    .w(px(TIME_PICKER_MIN_WIDTH - 2.0 * STROKE_THIN))
                    .overflow_hidden()
                    .flex_col()
                    .child(picker_body)
                    .child(separator)
                    .child(action_bar),
                );

            overlay()
                .anchor(&trigger_ref)
                .placement(Placement::Bottom)
                .align(Align::Start)
                .offset(px(FLYOUT_CENTER_OFFSET_Y))
                .cover(&highlight_ref, move || highlight_ready.get())
                .margin(px(8.0))
                .closing(move || closing.get())
                .bind_opacity(&popup_opacity)
                .bind_translate_y(&popup_ty)
                .style_with(move |s| {
                    if closing.get() {
                        s.pointer_events(PointerEvents::None)
                    } else {
                        s.pointer_events(PointerEvents::Auto)
                    }
                })
                .on_press_outside(move |_: &Point<Points>| {
                    closed_by_outside.replace(true);
                    open.set(false);
                })
                .on_cancel(move || {
                    closed_by_outside.replace(false);
                    open.set(false);
                })
                .child(surface)
        },
    );

    view()
        .w(px(TIME_PICKER_MIN_WIDTH))
        .child(trigger)
        .child(flyout_overlay)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clock_time_clamping_and_formatting_work() {
        assert_eq!(
            ClockTime::new(25, 75),
            ClockTime {
                hour: 23,
                minute: 59
            }
        );
        assert_eq!(ClockTime::new(0, 0).format_24h(), "00:00");
        assert_eq!(ClockTime::new(9, 5).format_24h(), "09:05");
        assert_eq!(ClockTime::new(23, 45).format_24h(), "23:45");
    }

    #[test]
    fn hour_12_and_24_conversions_handle_midnight_and_noon() {
        // Midnight: 00:00 == 12:00 AM
        let midnight = ClockTime::new(0, 0);
        assert_eq!(midnight.hour_12(), (12, false));
        assert_eq!(midnight.format_12h(), "12:00 AM");
        assert_eq!(ClockTime::from_12h(12, false, 0), midnight);

        // Noon: 12:00 == 12:00 PM
        let noon = ClockTime::new(12, 0);
        assert_eq!(noon.hour_12(), (12, true));
        assert_eq!(noon.format_12h(), "12:00 PM");
        assert_eq!(ClockTime::from_12h(12, true, 0), noon);

        // Round-trip every single hour of the 24-hour clock.
        for h in 0..24 {
            let t = ClockTime::new(h, 37);
            let (h12, is_pm) = t.hour_12();
            assert!((1..=12).contains(&h12));
            assert_eq!(ClockTime::from_12h(h12, is_pm, 37), t);
        }

        // Clamping out-of-range 12h inputs.
        assert_eq!(ClockTime::from_12h(0, false, 5), ClockTime::new(1, 5));
        assert_eq!(ClockTime::from_12h(15, true, 70), ClockTime::new(12, 59));
    }

    #[test]
    fn minute_increment_rounding_and_stepping_work() {
        assert_eq!(ClockTime::normalize_increment(0), 1);
        assert_eq!(ClockTime::normalize_increment(15), 15);
        assert_eq!(ClockTime::normalize_increment(90), 59);

        assert_eq!(ClockTime::minute_stops(15), vec![0, 15, 30, 45]);
        assert_eq!(ClockTime::minute_stops(20), vec![0, 20, 40]);
        assert_eq!(ClockTime::minute_stops(30), vec![0, 30]);
        assert_eq!(ClockTime::minute_stops(1).len(), 60);

        // Rounding to nearest stop for increment = 15
        assert_eq!(ClockTime::snap_minute(0, 15), 0);
        assert_eq!(ClockTime::snap_minute(7, 15), 0);
        assert_eq!(ClockTime::snap_minute(8, 15), 15);
        assert_eq!(ClockTime::snap_minute(22, 15), 15);
        assert_eq!(ClockTime::snap_minute(23, 15), 30);
        assert_eq!(ClockTime::snap_minute(59, 15), 45);

        // Stepping wraps smoothly
        let t = ClockTime::new(14, 45);
        assert_eq!(t.step_minute(15, 1), ClockTime::new(14, 0));
        assert_eq!(
            ClockTime::new(14, 0).step_minute(15, -1),
            ClockTime::new(14, 45)
        );
        assert_eq!(
            ClockTime::new(23, 59).step_hour(ClockFormat::Hour24, 1),
            ClockTime::new(0, 59)
        );
        assert_eq!(
            ClockTime::new(0, 15).step_hour(ClockFormat::Hour24, -1),
            ClockTime::new(23, 15)
        );

        // 12h stepping stays within AM/PM half
        assert_eq!(
            ClockTime::new(11, 30).step_hour(ClockFormat::Hour12, 1),
            ClockTime::new(0, 30)
        );
        assert_eq!(
            ClockTime::new(12, 30).step_hour(ClockFormat::Hour12, -1),
            ClockTime::new(23, 30)
        );
        assert_eq!(
            ClockTime::new(9, 15).toggle_period(),
            ClockTime::new(21, 15)
        );
        assert_eq!(
            ClockTime::new(0, 15).toggle_period(),
            ClockTime::new(12, 15)
        );
    }

    #[test]
    fn visible_column_slots_loop_and_clamp_properly() {
        // 24h wrapping across 0 and 23 over 9 visible rows (-4..=+4).
        assert_eq!(
            visible_column_slots(24, 0, true),
            [
                Some(20),
                Some(21),
                Some(22),
                Some(23),
                Some(0),
                Some(1),
                Some(2),
                Some(3),
                Some(4),
            ]
        );
        assert_eq!(
            visible_column_slots(24, 23, true),
            [
                Some(19),
                Some(20),
                Some(21),
                Some(22),
                Some(23),
                Some(0),
                Some(1),
                Some(2),
                Some(3),
            ]
        );
        // 12h wrapping (indices 0..12 representing hours 1..=12).
        assert_eq!(
            visible_column_slots(12, 1, true),
            [
                Some(9),
                Some(10),
                Some(11),
                Some(0),
                Some(1),
                Some(2),
                Some(3),
                Some(4),
                Some(5),
            ]
        );
        // Continuous looping for MinuteIncrement = 15 (4 stops: [00, 15, 30, 45]) with 30 (idx 2)
        // selected: displays 30, 45, 00, 15, [30], 45, 00, 15, 30 with zero blank slots.
        assert_eq!(
            visible_column_slots(4, 2, true),
            [
                Some(2),
                Some(3),
                Some(0),
                Some(1),
                Some(2),
                Some(3),
                Some(0),
                Some(1),
                Some(2),
            ]
        );
        // Non-looping 2-item AM/PM column never duplicates items.
        assert_eq!(
            visible_column_slots(2, 0, false),
            [None, None, None, None, Some(0), Some(1), None, None, None]
        );
        assert_eq!(
            visible_column_slots(2, 1, false),
            [None, None, None, Some(0), Some(1), None, None, None, None]
        );

        // Continuous 13-slot base buffer (`-6..=+6`) wraps the 9 visible slots identically.
        let vis = visible_column_slots(24, 0, true);
        let ren = continuous_column_slots::<RENDER_ROWS>(24, 0, true);
        assert_eq!(ren[0], Some(18));
        assert_eq!(ren[1], Some(19));
        assert_eq!(&ren[2..11], &vis[..]);
        assert_eq!(ren[11], Some(5));
        assert_eq!(ren[12], Some(6));

        // 3-slot `MonochromaticOverlayPresenter` slice matches center `-1, 0, +1` of base slots.
        let ov = continuous_column_slots::<OVERLAY_ROWS>(24, 0, true);
        assert_eq!(ov, [Some(23), Some(0), Some(1)]);
        assert_eq!(ov, [ren[5], ren[6], ren[7]]);
    }

    #[test]
    fn scroll_anchor_and_offset_handles_positive_negative_and_boundaries() {
        assert_eq!(scroll_anchor_and_offset(0.0), (0, 0.0));
        assert_eq!(scroll_anchor_and_offset(40.0), (1, 0.0));
        assert_eq!(scroll_anchor_and_offset(-40.0), (-1, 0.0));
        assert_eq!(scroll_anchor_and_offset(15.0), (0, -15.0));
        assert_eq!(scroll_anchor_and_offset(55.5), (1, -15.5));
        assert_eq!(scroll_anchor_and_offset(-15.0), (-1, -25.0));
        assert_eq!(scroll_anchor_and_offset(-95.0), (-3, -25.0));
        // Tiny negative float rounds cleanly to (0, 0.0) instead of (-1, -40.0).
        assert_eq!(scroll_anchor_and_offset(-1e-7), (0, 0.0));
        assert_eq!(scroll_anchor_and_offset(f32::NAN), (0, 0.0));

        // Reconstruction invariant: `base_idx * ROW_HEIGHT - frac_y == scroll_pos`
        for step in -200..=200 {
            let pos = (step as f32) * 3.7;
            let (base_idx, frac_y) = scroll_anchor_and_offset(pos);
            assert!(
                (-ROW_HEIGHT < frac_y) && (frac_y <= 0.0),
                "frac_y out of range for pos={pos}: {frac_y}"
            );
            let reconstructed = (base_idx as f32) * ROW_HEIGHT - frac_y;
            assert!(
                (reconstructed - pos).abs() < 1e-3,
                "reconstruction mismatch for pos={pos}: got {reconstructed}"
            );
        }

        // Negative looping base_idx wraps cleanly across 0/23; non-looping leaves out-of-range None.
        let neg_loop = continuous_column_slots::<OVERLAY_ROWS>(24, -1, true);
        assert_eq!(neg_loop, [Some(22), Some(23), Some(0)]);
        let neg_nonloop = continuous_column_slots::<OVERLAY_ROWS>(2, -1, false);
        assert_eq!(neg_nonloop, [None, None, Some(0)]);
        let edge_nonloop = continuous_column_slots::<OVERLAY_ROWS>(2, 1, false);
        assert_eq!(edge_nonloop, [Some(0), Some(1), None]);
    }

    #[test]
    fn continuous_scroll_glides_snap_invariants_and_wheel_momentum_work() {
        // Multi-row click duration matches `LoopingSelector_Partial.cpp:896`: `180 + 35*(|k|-1)` ms.
        assert_eq!(click_glide_duration_ms(1), 180.0);
        assert_eq!(click_glide_duration_ms(2), 215.0);
        assert_eq!(click_glide_duration_ms(3), 250.0);
        assert_eq!(click_glide_duration_ms(4), 285.0);

        // Wheel glide duration stays within smooth 185..=240ms range.
        assert_eq!(wheel_glide_duration_ms(ROW_HEIGHT), 185.0);
        assert!((wheel_glide_duration_ms(2.0 * ROW_HEIGHT) - 203.0).abs() < 1e-4);
        assert_eq!(wheel_glide_duration_ms(10.0 * ROW_HEIGHT), 240.0);

        // Ease-out cubic is strictly monotonic from 0 to 1 with fast initial velocity.
        assert_eq!(ease_out_cubic(0.0), 0.0);
        assert_eq!(ease_out_cubic(1.0), 1.0);
        assert!((ease_out_cubic(0.5) - 0.875).abs() < 1e-6);

        // Glide sampling starts at start_pos, advances smoothly, and finishes at exact end_pos.
        let (p0, done0) = sample_glide_position(0.0, 120.0, 0.0, 250.0);
        assert_eq!(p0, 0.0);
        assert!(!done0);
        let (p_mid, done_mid) = sample_glide_position(0.0, 120.0, 125.0, 250.0);
        assert!((p_mid - 105.0).abs() < 1e-3);
        assert!(!done_mid);
        let (p_end, done_end) = sample_glide_position(0.0, 120.0, 250.0, 250.0);
        assert_eq!(p_end, 120.0);
        assert!(done_end);

        // Snap-to-grid and looping re-base invariants.
        assert_eq!(snap_scroll_pos(19.0, 24, true), 0.0);
        assert_eq!(snap_scroll_pos(21.0, 24, true), 40.0);
        assert_eq!(snap_scroll_pos(-21.0, 24, true), -40.0);
        assert_eq!(snap_scroll_pos(-21.0, 2, false), 0.0);
        assert_eq!(snap_scroll_pos(999.0, 2, false), 40.0);
        assert_eq!(scroll_pos_to_item_index(-40.0, 24, true), 23);
        assert_eq!(scroll_pos_to_item_index(960.0, 24, true), 0);
        assert_eq!(rebase_settled_scroll(-40.0, 24, true), 23.0 * ROW_HEIGHT);
        assert_eq!(rebase_settled_scroll(1000.0, 24, true), 1.0 * ROW_HEIGHT);

        // Shortest signed distance for external sync & Home/End.
        assert_eq!(signed_step_distance(24, 9, 10, true), 1);
        assert_eq!(signed_step_distance(24, 9, 8, true), -1);
        assert_eq!(signed_step_distance(24, 23, 0, true), 1);
        assert_eq!(signed_step_distance(24, 0, 23, true), -1);
        assert_eq!(signed_step_distance(2, 0, 1, false), 1);
        assert_eq!(signed_step_distance(2, 1, 0, false), -1);
        assert_eq!(signed_step_distance(24, 5, 5, true), 0);

        // Multi-notch wheel accumulation & immediate mid-glide direction reversal.
        assert_eq!(next_target_after_step(0.0, 0.0, 1, 24, true), 40.0);
        // Same direction mid-glide accumulates onto target_scroll without resetting live_pos.
        assert_eq!(next_target_after_step(18.0, 40.0, 1, 24, true), 80.0);
        assert_eq!(next_target_after_step(38.0, 80.0, 1, 24, true), 120.0);
        // Reversing direction mid-glide anchors at live_pos (55.0 -> row 1 = 40.0), never drifting forward.
        assert_eq!(next_target_after_step(55.0, 120.0, -1, 24, true), 40.0);
        assert_eq!(next_target_after_step(65.0, 0.0, 1, 24, true), 80.0);
        // Non-looping AM/PM clamps strictly to [0.0, 40.0].
        assert_eq!(next_target_after_step(0.0, 0.0, -1, 2, false), 0.0);
        assert_eq!(next_target_after_step(40.0, 40.0, 1, 2, false), 40.0);

        // Discrete wheel line parsing.
        assert_eq!(wheel_line_steps(0.0, -3.0), -1);
        assert_eq!(wheel_line_steps(0.0, 3.0), 1);
        assert_eq!(wheel_line_steps(0.0, 6.0), 2);
        assert_eq!(wheel_line_steps(0.0, 99.0), MAX_WHEEL_STEPS_PER_EVENT);
        assert_eq!(wheel_line_steps(5.0, 1.0), 0);
        assert_eq!(wheel_line_steps(0.0, f32::NAN), 0);
    }

    #[test]
    fn hour_display_omits_leading_zero_and_flyout_metrics_match_winui3() {
        assert_eq!(format_hour_display(0).as_ref(), "0");
        assert_eq!(format_hour_display(2).as_ref(), "2");
        assert_eq!(format_hour_display(9).as_ref(), "9");
        assert_eq!(format_hour_display(12).as_ref(), "12");
        assert_eq!(format_hour_display(23).as_ref(), "23");

        assert_eq!(TIME_PICKER_MIN_WIDTH, 242.0);
        assert_eq!(TIME_PICKER_TRIGGER_HEIGHT, 30.0);
        assert_eq!(TIME_PICKER_CELL_PAD_TOP, 3.0);
        assert_eq!(TIME_PICKER_CELL_PAD_BOTTOM, 6.0);
        assert_eq!(FLYOUT_CORNER_RADIUS, CONTROL_CORNER_RADIUS);
        assert_eq!(FLYOUT_CORNER_RADIUS, 4.0);
        assert_eq!(VISIBLE_ROWS, 9);
        assert_eq!(CENTER_ROW_SLOT, 4);
        assert_eq!(RENDER_ROWS, 13);
        assert_eq!(RENDER_CENTER_SLOT, 6);
        assert_eq!(OVERLAY_ROWS, 3);
        assert_eq!(OVERLAY_CENTER_SLOT, 1);
        assert_eq!(FLYOUT_BODY_HEIGHT, 356.0);
        assert_eq!(HIGHLIGHT_BAND_TOP, 158.0);
        assert_eq!(HIGHLIGHT_BAND_HEIGHT, 40.0);
        assert_eq!(FLYOUT_TOTAL_HEIGHT, 398.0);
        assert_eq!(ROW_STACK_TOP, -82.0);
        assert_eq!(OVERLAY_STACK_TOP, -40.0);
        // Base center slot and overlay center slot align to exact 0.00px at `HIGHLIGHT_BAND_TOP`.
        assert_eq!(
            ROW_STACK_TOP + (RENDER_CENTER_SLOT as f32) * ROW_HEIGHT,
            HIGHLIGHT_BAND_TOP
        );
        assert_eq!(
            HIGHLIGHT_BAND_TOP + OVERLAY_STACK_TOP + (OVERLAY_CENTER_SLOT as f32) * ROW_HEIGHT,
            HIGHLIGHT_BAND_TOP
        );
        assert_eq!(
            (TIME_PICKER_TRIGGER_HEIGHT + FLYOUT_CENTER_OFFSET_Y)
                + STROKE_THIN
                + HIGHLIGHT_BAND_TOP
                + HIGHLIGHT_BAND_HEIGHT * 0.5,
            TIME_PICKER_TRIGGER_HEIGHT * 0.5
        );
        assert_eq!(STEP_BTN_HEIGHT, 34.0);
        assert_eq!(STEP_REPEAT_INITIAL_DELAY_MS, 350);
        assert_eq!(STEP_REPEAT_INTERVAL_MS, 80);
        assert_eq!(ACCEPT_GLYPH_SIZE, 16.0);
        assert_eq!(CANCEL_GLYPH_SIZE, 16.0);
        assert_eq!(SegoeGlyph::Accept.codepoint(), '\u{E8FB}');
    }

    #[test]
    fn non_divisor_and_boundary_minute_increments_snap_and_loop_cleanly() {
        // increment == 0 normalizes to 1 (60 stops)
        assert_eq!(ClockTime::minute_stops(0).len(), 60);
        assert_eq!(ClockTime::snap_minute(42, 0), 42);
        assert_eq!(
            ClockTime::new(10, 59).step_minute(0, 1),
            ClockTime::new(10, 0)
        );
        assert_eq!(
            ClockTime::new(10, 0).step_minute(0, -1),
            ClockTime::new(10, 59)
        );

        // increment >= 60 clamps to 59 ([0, 59]) and loops cleanly without blank slots
        assert_eq!(ClockTime::minute_stops(60), vec![0, 59]);
        assert_eq!(ClockTime::minute_stops(255), vec![0, 59]);
        assert_eq!(ClockTime::snap_minute(29, 60), 0);
        assert_eq!(ClockTime::snap_minute(30, 60), 59);
        assert_eq!(
            ClockTime::new(8, 0).step_minute(60, 1),
            ClockTime::new(8, 59)
        );
        assert_eq!(
            ClockTime::new(8, 59).step_minute(60, 1),
            ClockTime::new(8, 0)
        );
        assert!(visible_column_slots(2, 0, true).iter().all(Option::is_some));

        // Non-divisor increment = 7: [0, 7, 14, 21, 28, 35, 42, 49, 56]
        assert_eq!(
            ClockTime::minute_stops(7),
            vec![0, 7, 14, 21, 28, 35, 42, 49, 56]
        );
        assert_eq!(ClockTime::snap_minute(59, 7), 56);
        assert_eq!(
            ClockTime::new(12, 56).step_minute(7, 1),
            ClockTime::new(12, 0)
        );
        assert_eq!(
            ClockTime::new(12, 0).step_minute(7, -1),
            ClockTime::new(12, 56)
        );

        // Non-divisor increment = 25: [0, 25, 50]
        assert_eq!(ClockTime::minute_stops(25), vec![0, 25, 50]);
        assert_eq!(ClockTime::snap_minute(37, 25), 25);
        assert_eq!(ClockTime::snap_minute(38, 25), 50);
        assert_eq!(ClockTime::snap_minute(59, 25), 50);
        assert_eq!(
            ClockTime::new(6, 50).step_minute(25, 1),
            ClockTime::new(6, 0)
        );
        assert_eq!(
            ClockTime::new(6, 0).step_minute(25, -1),
            ClockTime::new(6, 50)
        );
        assert_eq!(
            visible_column_slots(3, 1, true),
            [
                Some(0),
                Some(1),
                Some(2),
                Some(0),
                Some(1),
                Some(2),
                Some(0),
                Some(1),
                Some(2),
            ]
        );

        // Exhaustive parity check: O(1) const `snap_minute` matches brute-force `minute_stops`
        // scan across every `(minute, increment)` pair.
        for inc in 0..=65_u8 {
            let stops = ClockTime::minute_stops(inc);
            let norm = ClockTime::normalize_increment(inc);
            assert_eq!(stops.len(), ((59 / norm) + 1) as usize);
            for minute in 0..=65_u8 {
                let clamped = minute.min(59);
                let mut best = stops[0];
                let mut best_dist = clamped.abs_diff(best);
                for &stop in &stops[1..] {
                    let d = clamped.abs_diff(stop);
                    if d < best_dist {
                        best = stop;
                        best_dist = d;
                    }
                }
                assert_eq!(
                    ClockTime::snap_minute(minute, inc),
                    best,
                    "mismatch for minute={minute}, inc={inc}"
                );
            }
        }
    }
}
