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
//! - Popup (`TimePickerFlyout`): `OverlayCornerRadius = 8px`, `242×398px`, cross-HWND
//!   `WindowsBackdrop` In-App Acrylic (`acrylic_in_app_surface`) + `1px`
//!   `SurfaceStrokeColorFlyoutBrush` outline + `32dp` elevation shadow ([`THEME_SHADOW_32`]),
//!   opened centered directly over the trigger (`HighlightRect` aligned over trigger),
//!   `on_press_outside` & `Esc` cancel:
//!   - `356px` clipped column picker body (9 visible `40px` rows centered inside `356px`) with
//!     centered `40px` `AccentFillColorDefault` selection highlight band (`y = 158..198`) spanning
//!     across the columns, `FontWeight::NORMAL` center text (`MonochromaticOverlayPresenter`),
//!     smooth `120ms` vertical slide transition on step/wheel, hover-only `34px`
//!     `CaretUpSolid8`/`CaretDownSolid8` step buttons occluding rows 0 & 8, continuous looping
//!     hour/minute columns, click-to-center rows, and mouse-wheel stepping per column.
//!   - `1px` `DividerStrokeColorDefault` separator.
//!   - `39px` 50/50 bottom action bar (`1px` divider + `39px` bar + `2px` border = `398px` total):
//!     left `16px` `✓` ([`SegoeGlyph::CheckMark`]) commits `on_change(draft)` and right `16px` `×`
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
        FluentColors, FluentElevation, LINE_HEIGHT_BODY, OVERLAY_CORNER_RADIUS, STROKE_THIN,
        TYPE_BODY, bezier_easing, elevation::THEME_SHADOW_32,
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
};
use std::{
    cell::Cell,
    rc::Rc,
    time::{Duration, Instant},
};

const TIME_PICKER_MIN_WIDTH: f32 = 242.0;
/// Official WinUI 3 `TimePicker` trigger height (`TimePicker_themeresources.xaml:120,235`:
/// no `MinHeight="32"`; `TimePickerHostPadding="0,3,0,6"` + 14px body text + 1px border = 30 DIP).
const TIME_PICKER_TRIGGER_HEIGHT: f32 = 30.0;
const TIME_PICKER_CELL_PAD_TOP: f32 = 3.0;
const TIME_PICKER_CELL_PAD_BOTTOM: f32 = 6.0;
/// Official WinUI 3 `TimePickerFlyout` (`TimePicker_themeresources.xaml:115,118,264`):
/// `MaxHeight = 398`, `ItemHeight = 40`, `356px` clipped body showing 9 rows (`-4..=+4`) with
/// `HighlightRect` centered at `y = 158..198`.
const VISIBLE_ROWS: usize = 9;
const CENTER_ROW_SLOT: usize = VISIBLE_ROWS / 2; // 4
/// Two extra clipped buffer rows (`-5` and `+5`) keep the top/bottom edges seamlessly filled
/// during the `±ROW_HEIGHT` vertical slide animation.
const RENDER_ROWS: usize = VISIBLE_ROWS + 2; // 11
const RENDER_CENTER_SLOT: usize = CENTER_ROW_SLOT + 1; // 5
const ROW_HEIGHT: f32 = 40.0;
const FLYOUT_BODY_HEIGHT: f32 = 356.0;
const HIGHLIGHT_BAND_HEIGHT: f32 = ROW_HEIGHT; // 40px
const HIGHLIGHT_BAND_TOP: f32 = (FLYOUT_BODY_HEIGHT - HIGHLIGHT_BAND_HEIGHT) * 0.5; // 158px
const ROW_STACK_HEIGHT: f32 = ROW_HEIGHT * RENDER_ROWS as f32; // 440px
const ROW_STACK_TOP: f32 = HIGHLIGHT_BAND_TOP - (RENDER_CENTER_SLOT as f32) * ROW_HEIGHT; // -42px
/// Official WinUI 3 `LoopingSelectorUpDownButtonHeight = 34` (`DateTimePickerFlyout_themeresources.xaml`),
/// tall enough to completely occlude row 0 / row 8 text while leaving 7 inner rows unobstructed.
const STEP_BTN_HEIGHT: f32 = 34.0;
const STEP_BTN_PRESSED_SCALE: f32 = 0.875;
const STEP_CARET_SIZE: f32 = 8.0;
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
/// GPU-only vertical slide transition duration when stepping a picker column by wheel/click/keys.
const COLUMN_SLIDE_DURATION_MS: f32 = 120.0;
/// Precision wheel / touchpad vertical distance in DIPs per discrete row step (`1:1` with `ROW_HEIGHT`).
const WHEEL_POINT_STEP_THRESHOLD: f32 = ROW_HEIGHT;
/// Idle timeout after which residual fractional touchpad scroll delta is discarded.
const WHEEL_IDLE_RESET: Duration = Duration::from_millis(200);
/// Maximum discrete column steps emitted by a single wheel event to guard against spike deltas.
const MAX_WHEEL_STEPS_PER_EVENT: i32 = 3;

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

/// Zero-allocation wheel step accumulator for discrete notched mice (`WheelDelta::Lines`) and
/// precision touchpads / high-resolution wheels (`WheelDelta::Points`).
struct WheelStepAccumulator {
    acc_points: Cell<f32>,
    last_event: Cell<Option<Instant>>,
}

impl WheelStepAccumulator {
    const fn new() -> Self {
        Self {
            acc_points: Cell::new(0.0),
            last_event: Cell::new(None),
        }
    }

    fn push(&self, delta: WheelDelta, now: Instant) -> i32 {
        match delta {
            WheelDelta::Lines(l) => {
                if !l.y.is_finite() || l.y == 0.0 || l.x.abs() > l.y.abs() {
                    return 0;
                }
                self.acc_points.set(0.0);
                self.last_event.set(Some(now));
                if l.y < 0.0 { -1 } else { 1 }
            }
            WheelDelta::Points(p) => {
                let dx = p.x.0;
                let dy = p.y.0;
                if !dy.is_finite() || dy == 0.0 || dx.abs() > dy.abs() {
                    return 0;
                }
                let mut acc = self.acc_points.get();
                let expired = self
                    .last_event
                    .get()
                    .is_some_and(|prev| now.saturating_duration_since(prev) > WHEEL_IDLE_RESET);
                if expired || (acc != 0.0 && acc.signum() != dy.signum()) {
                    acc = 0.0;
                }
                self.last_event.set(Some(now));
                acc += dy;
                let raw_steps = (acc / WHEEL_POINT_STEP_THRESHOLD).trunc() as i32;
                if raw_steps != 0 {
                    acc -= (raw_steps as f32) * WHEEL_POINT_STEP_THRESHOLD;
                }
                self.acc_points.set(acc);
                raw_steps.clamp(-MAX_WHEEL_STEPS_PER_EVENT, MAX_WHEEL_STEPS_PER_EVENT)
            }
        }
    }
}

/// Formats an hour for WinUI 3 trigger/flyout display without a leading zero (`"9"`, `"2"`).
#[inline]
fn format_hour_display(hour: u8) -> SharedString {
    SharedString::from(hour.to_string())
}

/// Computes `N` slots centered at `N / 2` around `current_idx` for a column of `len` items
/// (`looping == true` wraps seamlessly modulo `len` whenever `len > 1`; `looping == false`
/// leaves out-of-range slots empty so non-looping columns like AM/PM never duplicate items).
fn column_slots<const N: usize>(
    len: usize,
    current_idx: usize,
    looping: bool,
) -> [Option<usize>; N] {
    if len == 0 {
        return [None; N];
    }
    let cur = current_idx.min(len - 1) as i32;
    let half = (N / 2) as i32;
    let mut out = [None; N];
    for (slot, slot_out) in out.iter_mut().enumerate() {
        let delta = slot as i32 - half;
        if looping && len > 1 {
            *slot_out = Some((cur + delta).rem_euclid(len as i32) as usize);
        } else {
            let candidate = cur + delta;
            if candidate >= 0 && (candidate as usize) < len {
                *slot_out = Some(candidate as usize);
            }
        }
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
    column_slots::<VISIBLE_ROWS>(len, current_idx, looping)
}

/// Computes the 11-slot `(offset -5..=+5)` rendered item indices around `current_idx`
/// (9 visible slots + 1 top and 1 bottom offscreen buffer row for seamless vertical slides).
fn render_column_slots(
    len: usize,
    current_idx: usize,
    looping: bool,
) -> [Option<usize>; RENDER_ROWS] {
    column_slots::<RENDER_ROWS>(len, current_idx, looping)
}

/// Computes the signed vertical slide direction (`+1` = rows glide up as selection advances
/// downward, `-1` = rows glide down as selection moves upward, `0` = no change) when a
/// column's index changes from `old` to `new`.
fn column_slide_direction(len: usize, old: usize, new: usize, looping: bool, hint: i8) -> i8 {
    if len <= 1 || old == new {
        return 0;
    }
    if looping {
        let fwd = (new + len - old) % len;
        let bwd = (old + len - new) % len;
        if fwd < bwd {
            1
        } else if bwd < fwd {
            -1
        } else if hint != 0 {
            hint.signum()
        } else {
            1
        }
    } else if new > old {
        1
    } else {
        -1
    }
}

/// Renders a single looping/steppable picker column (`h(356px)`, clipped) with 9 visible `40px`
/// rows (+ 2 offscreen slide-buffer rows) reading memoized reactive text (zero DOM allocation
/// on step/wheel), GPU-only `120ms` vertical `translate_y` slide transitions, hover-only `34px`
/// top/bottom `CaretUpSolid8`/`CaretDownSolid8` step button overlays, click-to-center row
/// selection, precision-aware mouse-wheel stepping, and keyboard (`Up`/`Down`/`Left`/`Right`/
/// `Home`/`End`/`Enter`) support.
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
) -> impl IntoElement {
    let (x1, y1, x2, y2) = FAST_OUT_SLOW_IN;
    let fast_out_slow_in = bezier_easing(FAST_OUT_SLOW_IN);
    let len = items.len();
    let always_populated = looping && len > 1;
    let cur_idx = computed(move || {
        if len == 0 {
            0
        } else {
            current_index().min(len - 1)
        }
    });
    let slots = computed(move || render_column_slots(len, cur_idx.get(), looping));
    let on_select_index: Rc<dyn Fn(usize)> = Rc::new(on_select_index);
    let on_focus_col: Rc<dyn Fn()> = Rc::new(on_focus_col);
    let on_move_col: Rc<dyn Fn(i32)> = Rc::new(on_move_col);
    let on_commit: Rc<dyn Fn()> = Rc::new(on_commit);
    let col_hovered = signal(false);

    let slide_ty = animated_value(0.0_f32);
    cleanup(move || slide_ty.stop());

    let prev_idx: Cell<Option<usize>> = Cell::new(None);
    let pending_dir: Rc<Cell<i8>> = Rc::new(Cell::new(0));
    let pending_dir_eff = Rc::clone(&pending_dir);
    effect(move || {
        let next = cur_idx.get();
        let Some(old) = prev_idx.replace(Some(next)) else {
            return;
        };
        let hint = pending_dir_eff.replace(0);
        let dir = column_slide_direction(len, old, next, looping, hint);
        if dir == 0 {
            return;
        }
        slide_ty.stop();
        if reduce_motion() {
            slide_ty.set(0.0);
        } else {
            slide_ty.set((dir as f32) * ROW_HEIGHT);
            let _ = slide_ty.timing(0.0, COLUMN_SLIDE_DURATION_MS, fast_out_slow_in);
        }
    });

    let step: Rc<dyn Fn(i32)> = {
        let on_select_index = Rc::clone(&on_select_index);
        let pending_dir = Rc::clone(&pending_dir);
        Rc::new(move |delta: i32| {
            if len == 0 || delta == 0 {
                return;
            }
            let cur = cur_idx.get_untracked().min(len - 1) as i64;
            let next = if looping {
                (cur + delta as i64).rem_euclid(len as i64) as usize
            } else {
                (cur + delta as i64).clamp(0, (len - 1) as i64) as usize
            };
            if next != cur as usize {
                pending_dir.set(delta.signum() as i8);
                on_select_index(next);
            }
        })
    };

    let make_step_btn = |glyph: SegoeGlyph, delta: i32, is_top: bool, a11y: &'static str| {
        let hovered = signal(false);
        let pressed = signal(false);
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
            .on_mouse_enter(move |_: &MouseEvent| hovered.set(true))
            .on_mouse_leave(move |_: &MouseEvent| {
                hovered.set(false);
                pressed.set(false);
            })
            .on_press_down(move |_: &PressEvent| pressed.set(true))
            .on_press_up(move |_: &PressEvent| pressed.set(false))
            .on_press(move |_: &PressEvent| {
                col_ref.focus();
                on_focus_btn();
                step_btn(delta);
                if !can_step_untracked() {
                    hovered.set(false);
                    pressed.set(false);
                }
            })
            .child(
                view()
                    .w_full()
                    .h_full()
                    .rounded(px(CONTROL_CORNER_RADIUS))
                    .items_center()
                    .justify_center()
                    .bg(move || {
                        if !col_hovered.get() || !can_step() {
                            AdaptiveColor::TRANSPARENT
                        } else if pressed.get() {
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
                    .child(caret),
            );

        btn = if is_top {
            btn.top(px(0.0))
        } else {
            btn.bottom(px(0.0))
        };
        btn
    };

    let wheel_acc = WheelStepAccumulator::new();
    let step_wheel = Rc::clone(&step);
    let step_key = Rc::clone(&step);
    let select_key = Rc::clone(&on_select_index);
    let on_focus_evt = Rc::clone(&on_focus_col);
    let move_col_key = Rc::clone(&on_move_col);
    let commit_key = Rc::clone(&on_commit);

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
        .on_mouse_leave(move |_: &MouseEvent| col_hovered.set(false))
        .on_wheel(move |ev: &WheelEvent| {
            let steps = wheel_acc.push(ev.delta, Instant::now());
            if steps != 0 {
                step_wheel(steps);
            }
        })
        .on_key_down(move |ev: &KeyEvent| {
            if ev.modifiers.ctrl || ev.modifiers.alt || ev.modifiers.cmd {
                return;
            }
            match ev.key.as_ref() {
                "ArrowUp" => step_key(-1),
                "ArrowDown" => step_key(1),
                "Home" if !ev.repeat && len > 0 => select_key(0),
                "End" if !ev.repeat && len > 0 => select_key(len - 1),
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
        .bind_translate_y(&slide_ty);

    for slot in 0..RENDER_ROWS {
        let is_center = slot == RENDER_CENTER_SLOT;
        let row_hovered = signal(false);
        let row_pressed = signal(false);
        let items_label = Rc::clone(&items);
        let select_for_press = Rc::clone(&on_select_index);
        let on_focus_row = Rc::clone(&on_focus_col);
        let pending_dir_press = Rc::clone(&pending_dir);

        let row_text = text(
            move || match slots.get()[slot].and_then(|idx| items_label.get(idx)) {
                Some(s) => s.clone(),
                None => SharedString::from(""),
            },
        )
        .text_size(px(TYPE_BODY))
        .line_height(px(LINE_HEIGHT_BODY))
        .font_weight(FontWeight::NORMAL)
        .text_color(move || {
            if is_center {
                FluentColors::text_on_accent_primary()
            } else if row_pressed.get() {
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
            .on_mouse_enter(move |_: &MouseEvent| row_hovered.set(true))
            .on_mouse_leave(move |_: &MouseEvent| {
                row_hovered.set(false);
                row_pressed.set(false);
            })
            .on_press_down(move |_: &PressEvent| {
                if !is_center && slots.get_untracked()[slot].is_some() {
                    row_pressed.set(true);
                }
            })
            .on_press_up(move |_: &PressEvent| row_pressed.set(false))
            .on_press(move |_: &PressEvent| {
                col_ref.focus();
                on_focus_row();
                if !is_center && let Some(target_idx) = slots.get_untracked()[slot] {
                    let delta = slot as i32 - RENDER_CENTER_SLOT as i32;
                    pending_dir_press.set(delta.signum() as i8);
                    select_for_press(target_idx);
                }
            })
            .child(
                view()
                    .w_full()
                    .h_full()
                    .rounded(px(CONTROL_CORNER_RADIUS))
                    .items_center()
                    .justify_center()
                    .bg(move || {
                        if is_center {
                            return AdaptiveColor::TRANSPARENT;
                        }
                        if !always_populated && slots.get()[slot].is_none() {
                            return AdaptiveColor::TRANSPARENT;
                        }
                        if row_pressed.get() {
                            FluentColors::subtle_tertiary()
                        } else if row_hovered.get() {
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

    col.child(rows_stack)
        .child(focus_overlay)
        .child(make_step_btn(SegoeGlyph::CaretUpSolid8, -1, true, up_label))
        .child(make_step_btn(
            SegoeGlyph::CaretDownSolid8,
            1,
            false,
            down_label,
        ))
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
            let hour_col = picker_column(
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
            let minute_col = picker_column(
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

            let mut columns_row = view()
                .w_full()
                .h(px(FLYOUT_BODY_HEIGHT))
                .flex_row()
                .items_stretch();

            if format == ClockFormat::Hour12 {
                let commit_period = Rc::clone(&commit);
                let period_col = picker_column(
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
            }

            columns_row = columns_row
                .child(hour_col)
                .child(col_divider())
                .child(minute_col);

            let highlight_ref = element_ref();
            let highlight_ready = signal(false);

            // Centered 40px accent selection highlight band behind the center row of all columns.
            let highlight_band = view()
                .element_ref(&highlight_ref)
                .absolute()
                .left(px(4.0))
                .right(px(4.0))
                .top(px(HIGHLIGHT_BAND_TOP))
                .h(px(HIGHLIGHT_BAND_HEIGHT))
                .rounded(px(CONTROL_CORNER_RADIUS))
                .bg(FluentColors::accent_default)
                .pointer_events(PointerEvents::None)
                .on_layout(move |_: &Bounds<Points>| {
                    if !highlight_ready.get_untracked() {
                        highlight_ready.set(true);
                    }
                });

            let picker_body = view()
                .relative()
                .w_full()
                .h(px(FLYOUT_BODY_HEIGHT))
                .overflow_hidden()
                .child(highlight_band)
                .child(columns_row);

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
                    SegoeGlyph::CheckMark,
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

            let surface = view()
                .element_ref(&popup_ref)
                .relative()
                .max_h(px(FLYOUT_TOTAL_HEIGHT))
                .focusable(true)
                .capture_keys(surface_key_capture())
                .p(px(STROKE_THIN))
                .rounded(px(OVERLAY_CORNER_RADIUS))
                .style_with(|s| s.shadow(elevation_shadows(THEME_SHADOW_32)))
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
                        OVERLAY_CORNER_RADIUS,
                        FluentColors::surface_stroke_flyout(),
                    )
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

        // Render buffer slots (`-5..=+5`) wrap the 9 visible slots identically.
        let vis = visible_column_slots(24, 0, true);
        let ren = render_column_slots(24, 0, true);
        assert_eq!(ren[0], Some(19));
        assert_eq!(&ren[1..10], &vis[..]);
        assert_eq!(ren[10], Some(5));
    }

    #[test]
    fn column_slide_direction_handles_wrapping_bounds_and_two_item_hints() {
        assert_eq!(column_slide_direction(24, 9, 10, true, 0), 1);
        assert_eq!(column_slide_direction(24, 9, 8, true, 0), -1);
        assert_eq!(column_slide_direction(24, 23, 0, true, 0), 1);
        assert_eq!(column_slide_direction(24, 0, 23, true, 0), -1);
        assert_eq!(column_slide_direction(2, 0, 1, true, -1), -1);
        assert_eq!(column_slide_direction(2, 0, 1, true, 1), 1);
        assert_eq!(column_slide_direction(2, 0, 1, false, 0), 1);
        assert_eq!(column_slide_direction(2, 1, 0, false, 0), -1);
        assert_eq!(column_slide_direction(24, 5, 5, true, 1), 0);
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
        assert_eq!(VISIBLE_ROWS, 9);
        assert_eq!(CENTER_ROW_SLOT, 4);
        assert_eq!(FLYOUT_BODY_HEIGHT, 356.0);
        assert_eq!(HIGHLIGHT_BAND_TOP, 158.0);
        assert_eq!(HIGHLIGHT_BAND_HEIGHT, 40.0);
        assert_eq!(FLYOUT_TOTAL_HEIGHT, 398.0);
        assert_eq!(ROW_STACK_TOP, -42.0);
        assert_eq!(
            (TIME_PICKER_TRIGGER_HEIGHT + FLYOUT_CENTER_OFFSET_Y)
                + STROKE_THIN
                + HIGHLIGHT_BAND_TOP
                + HIGHLIGHT_BAND_HEIGHT * 0.5,
            TIME_PICKER_TRIGGER_HEIGHT * 0.5
        );
        assert_eq!(STEP_BTN_HEIGHT, 34.0);
        assert_eq!(ACCEPT_GLYPH_SIZE, 16.0);
        assert_eq!(CANCEL_GLYPH_SIZE, 16.0);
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

    #[test]
    fn wheel_step_accumulator_handles_notches_touchpad_and_reversals() {
        let acc = WheelStepAccumulator::new();
        let t0 = Instant::now();

        // Standard discrete wheel notches (`Lines`: negative = up/-1, positive = down/+1).
        assert_eq!(acc.push(WheelDelta::Lines(Point::new(0.0, -3.0)), t0), -1);
        assert_eq!(acc.push(WheelDelta::Lines(Point::new(0.0, 3.0)), t0), 1);
        // Horizontal-dominant swipe ignored.
        assert_eq!(acc.push(WheelDelta::Lines(Point::new(5.0, 1.0)), t0), 0);

        // Precision touchpad: micro-deltas accumulate until `ROW_HEIGHT` (40px) is crossed.
        let t1 = t0 + Duration::from_millis(16);
        assert_eq!(
            acc.push(WheelDelta::Points(Point::new(px(0.0), px(15.0))), t1),
            0
        );
        assert_eq!(
            acc.push(
                WheelDelta::Points(Point::new(px(0.0), px(15.0))),
                t1 + Duration::from_millis(16)
            ),
            0
        );
        assert_eq!(
            acc.push(
                WheelDelta::Points(Point::new(px(0.0), px(15.0))),
                t1 + Duration::from_millis(32)
            ),
            1
        );
        // Remainder (5px) carries forward: +35px reaches 40px -> +1.
        assert_eq!(
            acc.push(
                WheelDelta::Points(Point::new(px(0.0), px(35.0))),
                t1 + Duration::from_millis(48)
            ),
            1
        );

        // Direction reversal clears stale residual immediately.
        let t2 = t1 + Duration::from_millis(64);
        assert_eq!(
            acc.push(WheelDelta::Points(Point::new(px(0.0), px(25.0))), t2),
            0
        );
        assert_eq!(
            acc.push(
                WheelDelta::Points(Point::new(px(0.0), px(-40.0))),
                t2 + Duration::from_millis(16)
            ),
            -1
        );

        // Idle timeout (> 200ms) discards stale partial delta.
        let t3 = t2 + Duration::from_millis(50);
        assert_eq!(
            acc.push(WheelDelta::Points(Point::new(px(0.0), px(30.0))), t3),
            0
        );
        assert_eq!(
            acc.push(
                WheelDelta::Points(Point::new(px(0.0), px(20.0))),
                t3 + Duration::from_millis(250)
            ),
            0
        );

        // Large anomalous spike is clamped to `±MAX_WHEEL_STEPS_PER_EVENT`.
        let t4 = t3 + Duration::from_millis(300);
        assert_eq!(
            acc.push(WheelDelta::Points(Point::new(px(0.0), px(500.0))), t4),
            MAX_WHEEL_STEPS_PER_EVENT
        );
        assert_eq!(
            acc.push(
                WheelDelta::Points(Point::new(px(0.0), px(-500.0))),
                t4 + Duration::from_millis(16)
            ),
            -MAX_WHEEL_STEPS_PER_EVENT
        );
    }
}
