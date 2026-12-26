//! Official Microsoft WinUI 3 `CalendarDatePicker` and anchored `CalendarView` popup
//! (`CalendarDatePicker_themeresources.xaml` & `CalendarView_themeresources.xaml`).
//!
//! Fidelity guarantees:
//! - Pure-Rust civil Gregorian calendar math ([`CalendarDate`]): leap years (4/100/400 rule),
//!   per-month lengths, Howard Hinnant weekday calculation (`0 = Sun .. 6 = Sat`), month
//!   navigation across year boundaries with day clamping, ISO (`YYYY-MM-DD`) and display
//!   (`YYYY/MM/DD`) formatting, and 6×7 (42-cell) calendar grid generation.
//! - Trigger (`CalendarDatePicker`): `MinHeight = 32px`, `ControlCornerRadius = 4px`,
//!   `BackgroundSizing="InnerBorderEdge"` with `83ms` `ControlFastOutSlowIn` fill transitions
//!   (`ControlFillColorDefault`/`Secondary`/`Tertiary`) + `ControlElevationBorderBrush`
//!   directional bevel, left formatted date or `TextFillColorSecondary` placeholder, and right
//!   `16px` [`SegoeGlyph::Calendar`] (`U+E787`) in `TextFillColorSecondary`.
//! - Popup (`CalendarView`): `OverlayCornerRadius = 8px`, `300px` width, cross-HWND
//!   `WindowsBackdrop` In-App Acrylic (`acrylic_in_app_surface`) + `1px`
//!   `SurfaceStrokeColorFlyoutBrush` outline + `32dp` elevation shadow ([`THEME_SHADOW_32`]),
//!   `on_press_outside` & `Esc` dismiss with focus restore:
//!   - `44px` header row with clickable `CalendarViewHeaderButton` (`YYYY年M月` in Month mode,
//!     `YYYY年` in Year mode, disabled `YYYY - YYYY` in Decade mode; `BodyStrong` SemiBold,
//!     `ControlCornerRadius = 4px`, `SubtleFillColorSecondary`/`Tertiary` hover/press,
//!     `TextFillColorDisabled` when disabled in Decade mode) and `32×32` subtle prev/next
//!     scope buttons (`CaretUpSolid8` / `CaretDownSolid8`, stepping ±1 month / ±1 year / ±1
//!     decade and disabled at `[min_date, max_date]` / year `1..=9999` bounds).
//!   - `1px` `DividerStrokeColorDefault` separator.
//!   - Fixed-height `293px` clipped view stack with WinUI 3 GPU-only zoom/fade transitions
//!     (`scale` `0.84`/`1.29` + `opacity`, `0ms` under `reduce_motion()`) across all 3 display
//!     modes (`Month` / `Year` / `Decade`) with zero DOM teardown/remount:
//!     - **Month view**: 7-column weekday header (`日 一 二 三 四 五 六`) + 6×7 (`42`-cell)
//!       `40×40` circular day cells (`2px` column gap, `3px` row gap).
//!     - **Year view**: 4×4 (`16`-cell) `56×56` circular month cells (`1月`–`12月` in-scope +
//!       next year's `1月`–`4月` muted out-of-scope), solid accent today-month highlight.
//!     - **Decade view**: 4×4 (`16`-cell) `56×56` circular year cells (aligned to WinUI 3's
//!       4-column decade stride with leading/trailing muted out-of-scope years), solid accent
//!       today-year highlight.
//!   - Full roving-focus keyboard navigation in all 3 modes (Arrow keys, `PageUp`/`PageDown`,
//!     `Home`/`End`, `Enter`/`Space`, `Ctrl+ArrowUp`/`Ctrl+ArrowDown`, `Esc`).

use crate::{
    primitives::{
        segoe_glyphs::{SegoeGlyph, paint_segoe_glyph},
        surface::{
            acrylic_in_app_surface, control_elevation_gradient, focus_ring,
            paint_inner_border_edge_chrome,
        },
    },
    tokens::{
        CONTROL_CORNER_RADIUS, CONTROL_HEIGHT, CONTROL_PAD_X, DURATION_FAST_MS, DURATION_FASTER_MS,
        DURATION_NORMAL_MS, FAST_OUT_SLOW_IN, FluentColors, FluentElevation, LINE_HEIGHT_BODY,
        LINE_HEIGHT_CAPTION, OVERLAY_CORNER_RADIUS, RADIUS_CIRCULAR, STROKE_THIN, TYPE_BODY,
        TYPE_BODY_STRONG, TYPE_CAPTION, bezier_easing, elevation::THEME_SHADOW_32,
    },
};
use nsh_core::{
    AccessibilityCurrent, AccessibilityRole, AccessibilityState, KeyEvent, MouseEvent, PressEvent,
    WheelEvent,
    animation::Easing,
    element::{AdaptiveColor, FontWeight, Painter, canvas, color as resolve_color, dark, spawn},
    geometry::{Bounds, Point, Points, px},
    prelude::*,
};
use std::{cell::Cell, f32::consts::TAU, rc::Rc};

const DEFAULT_TRIGGER_MIN_WIDTH: f32 = 160.0;
const CALENDAR_ICON_SIZE: f32 = 16.0;
const CALENDAR_ICON_SLOT_W: f32 = 32.0;
const CALENDAR_POPUP_WIDTH: f32 = 300.0;
const CALENDAR_HEADER_HEIGHT: f32 = 44.0;
const CALENDAR_HEADER_PAD_X: f32 = 6.0;
const CALENDAR_HEADER_BTN_PAD_X: f32 = 8.0;
const CALENDAR_NAV_BTN_SIZE: f32 = 32.0;
const CALENDAR_NAV_CARET_SIZE: f32 = 8.0;
const CALENDAR_CELL_SIZE: f32 = 40.0;
/// WinUI 3 `CalendarViewItem` diameter in Year & Decade 4×4 grids (`74px` slot − `2×9px`
/// `roundedItemMargin` from `CalendarViewGeneratorHost::GetItemMargin()` = `56px`).
const CALENDAR_MONTH_YEAR_CELL_SIZE: f32 = 56.0;
const CALENDAR_GRID_GAP: f32 = 2.0;
const CALENDAR_ROW_GAP: f32 = 3.0;
/// `(300 - (7 * 40 + 6 * 2)) / 2 = 4px` exact horizontal padding inside the 300px popup.
const CALENDAR_GRID_PAD_X: f32 = 4.0;
const CALENDAR_GRID_PAD_BOTTOM: f32 = 6.0;
const CALENDAR_WEEKDAY_ROW_HEIGHT: f32 = 32.0;
/// Fixed body height shared by Month, Year, and Decade views (`32 + 6*40 + 5*3 + 6 = 293px`)
/// so switching display modes never resizes the popup HWND.
const CALENDAR_BODY_HEIGHT: f32 = CALENDAR_WEEKDAY_ROW_HEIGHT
    + 6.0 * CALENDAR_CELL_SIZE
    + 5.0 * CALENDAR_ROW_GAP
    + CALENDAR_GRID_PAD_BOTTOM;
const CALENDAR_MONTH_YEAR_GRID_PAD: f32 = 2.0;
const CALENDAR_POPUP_OFFSET_Y: f32 = 6.0;
const TODAY_SELECTED_INNER_RING_INSET: f32 = 1.5;
const POPUP_ENTER_OFFSET_Y: f32 = -6.0;
/// Official WinUI 3 `CalendarView_themeresources.xaml` `DisplayModeStates` zoom scales.
const MODE_ZOOM_OUT_SCALE: f32 = 0.84;
const MODE_ZOOM_IN_SCALE: f32 = 1.29;
const MODE_EXIT_DURATION_MS: f32 = 150.0;

const WEEKDAY_LABELS: [&str; 7] = ["日", "一", "二", "三", "四", "五", "六"];
const MONTH_LABELS: [&str; 13] = [
    "", "1月", "2月", "3月", "4月", "5月", "6月", "7月", "8月", "9月", "10月", "11月", "12月",
];
const DAY_LABELS: [&str; 32] = [
    "", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14", "15", "16",
    "17", "18", "19", "20", "21", "22", "23", "24", "25", "26", "27", "28", "29", "30", "31",
];

/// Pure-Rust proleptic Gregorian civil calendar date (`year: 1..=9999`, `month: 1..=12`,
/// `day: 1..=31`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct CalendarDate {
    pub year: i32,
    pub month: u8,
    pub day: u8,
}

impl CalendarDate {
    /// Minimum supported Gregorian civil year (`0001`).
    pub const MIN_YEAR: i32 = 1;
    /// Maximum supported Gregorian civil year (`9999`).
    pub const MAX_YEAR: i32 = 9999;
    /// Earliest supported date (`0001-01-01`).
    pub const MIN: Self = Self {
        year: Self::MIN_YEAR,
        month: 1,
        day: 1,
    };
    /// Latest supported date (`9999-12-31`).
    pub const MAX: Self = Self {
        year: Self::MAX_YEAR,
        month: 12,
        day: 31,
    };

    /// Constructs a valid [`CalendarDate`], clamping `year` into `1..=9999`, `month` into
    /// `1..=12`, and `day` into `1..=days_in_month(year, month)`.
    pub const fn new(year: i32, month: u8, day: u8) -> Self {
        let y = if year < Self::MIN_YEAR {
            Self::MIN_YEAR
        } else if year > Self::MAX_YEAR {
            Self::MAX_YEAR
        } else {
            year
        };
        let m = if month < 1 {
            1
        } else if month > 12 {
            12
        } else {
            month
        };
        let max_d = Self::days_in_month(y, m);
        let d = if day < 1 {
            1
        } else if day > max_d {
            max_d
        } else {
            day
        };
        Self {
            year: y,
            month: m,
            day: d,
        }
    }

    /// Checked constructor returning `None` if `year` is outside `1..=9999`, `month` is outside
    /// `1..=12`, or `day` is outside `1..=days_in_month(year, month)`.
    pub const fn try_new(year: i32, month: u8, day: u8) -> Option<Self> {
        if year < Self::MIN_YEAR || year > Self::MAX_YEAR || month < 1 || month > 12 {
            return None;
        }
        let max_d = Self::days_in_month(year, month);
        if day < 1 || day > max_d {
            return None;
        }
        Some(Self { year, month, day })
    }

    /// Returns `true` if `year` is a Gregorian leap year (divisible by 4, excluding centuries
    /// not divisible by 400).
    #[inline]
    pub const fn is_leap_year(year: i32) -> bool {
        (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0)
    }

    /// Returns the number of days in `month` (`1..=12`) of `year`, or `0` for an invalid month.
    #[inline]
    pub const fn days_in_month(year: i32, month: u8) -> u8 {
        match month {
            1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
            4 | 6 | 9 | 11 => 30,
            2 => {
                if Self::is_leap_year(year) {
                    29
                } else {
                    28
                }
            }
            _ => 0,
        }
    }

    /// Returns the day of week for this date as `0 = Sunday, 1 = Monday, ..., 6 = Saturday`.
    #[inline]
    pub const fn weekday(self) -> u8 {
        let days = days_from_civil(self.year, self.month, self.day);
        // 1970-01-01 (day 0) was Thursday (4).
        (days + 4).rem_euclid(7) as u8
    }

    /// Shifts this date by `delta_months` months (positive or negative across year boundaries),
    /// clamping the target year/month into `0001-01..=9999-12` and clamping `day` to the target
    /// month's length (e.g. `2026-01-31 + 1 month -> 2026-02-28`).
    pub const fn add_months(self, delta_months: i32) -> Self {
        let base = Self::new(self.year, self.month, self.day);
        let min_total = (Self::MIN_YEAR as i64) * 12;
        let max_total = (Self::MAX_YEAR as i64) * 12 + 11;
        let raw_total = (base.year as i64) * 12 + (base.month as i64 - 1) + (delta_months as i64);
        let total = if raw_total < min_total {
            min_total
        } else if raw_total > max_total {
            max_total
        } else {
            raw_total
        };
        let new_year = total.div_euclid(12) as i32;
        let new_month = (total.rem_euclid(12) + 1) as u8;
        let max_d = Self::days_in_month(new_year, new_month);
        let new_day = if base.day > max_d { max_d } else { base.day };
        Self {
            year: new_year,
            month: new_month,
            day: new_day,
        }
    }

    /// Shifts this date by `delta_days` days, clamping safely into
    /// [`CalendarDate::MIN`]..=[`CalendarDate::MAX`] (`0001-01-01..=9999-12-31`).
    pub const fn add_days(self, delta_days: i32) -> Self {
        let base = Self::new(self.year, self.month, self.day);
        let min_days = days_from_civil(Self::MIN_YEAR, 1, 1);
        let max_days = days_from_civil(Self::MAX_YEAR, 12, 31);
        let raw = days_from_civil(base.year, base.month, base.day) + (delta_days as i64);
        let clamped = if raw < min_days {
            min_days
        } else if raw > max_days {
            max_days
        } else {
            raw
        };
        civil_from_days(clamped)
    }

    /// Formats this date in ISO 8601 `"YYYY-MM-DD"` format.
    pub fn format_iso(self) -> String {
        format!("{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }

    /// Formats this date for display as `"YYYY/MM/DD"` (e.g. `"2026/12/26"`).
    pub fn format_display(self) -> String {
        format!("{:04}/{:02}/{:02}", self.year, self.month, self.day)
    }

    /// Returns `true` when `self` lies within the inclusive `[min_date, max_date]` range.
    #[inline]
    pub fn is_within(self, min_date: Option<Self>, max_date: Option<Self>) -> bool {
        if let Some(min) = min_date
            && self < min
        {
            return false;
        }
        if let Some(max) = max_date
            && self > max
        {
            return false;
        }
        true
    }

    /// Generates the 6×7 (`42`-cell, Sunday-first) calendar grid for `(year, month)`.
    /// Each entry is `(date, is_in_month)`.
    ///
    /// At the extreme year boundaries (`0001-01` and `9999-12`), leading/trailing out-of-month
    /// cells preserve exact weekday alignment using proleptic Gregorian neighbors (`0000-12` /
    /// `10000-01`) without wrapping or duplicating in-month dates.
    pub const fn month_grid(year: i32, month: u8) -> [(Self, bool); 42] {
        let first = Self::new(year, month, 1);
        let lead = first.weekday() as usize;
        let (prev_year, prev_month) = if first.month == 1 {
            (first.year - 1, 12)
        } else {
            (first.year, first.month - 1)
        };
        let prev_days = Self::days_in_month(prev_year, prev_month);
        let cur_days = Self::days_in_month(first.year, first.month) as usize;
        let (next_year, next_month) = if first.month == 12 {
            (first.year + 1, 1)
        } else {
            (first.year, first.month + 1)
        };

        let placeholder = (first, false);
        let mut cells = [placeholder; 42];
        let mut idx = 0;

        while idx < 42 {
            if idx < lead {
                let d = prev_days - (lead - 1 - idx) as u8;
                cells[idx] = (
                    Self {
                        year: prev_year,
                        month: prev_month,
                        day: d,
                    },
                    false,
                );
            } else if idx < lead + cur_days {
                let d = (idx - lead + 1) as u8;
                cells[idx] = (
                    Self {
                        year: first.year,
                        month: first.month,
                        day: d,
                    },
                    true,
                );
            } else {
                let d = (idx - lead - cur_days + 1) as u8;
                cells[idx] = (
                    Self {
                        year: next_year,
                        month: next_month,
                        day: d,
                    },
                    false,
                );
            }
            idx += 1;
        }

        cells
    }
}

/// Howard Hinnant's civil-from/to-days algorithm: days since `1970-01-01` (exact for all years).
#[inline]
const fn days_from_civil(year: i32, month: u8, day: u8) -> i64 {
    let y = (year as i64) - if month <= 2 { 1 } else { 0 };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let m = month as i64;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + (day as i64) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// Howard Hinnant's inverse civil-from-days algorithm: converts days since `1970-01-01` back to
/// `(year, month, day)`.
#[inline]
const fn civil_from_days(days: i64) -> CalendarDate {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = mp + if mp < 10 { 3 } else { -9 };
    let year = (y + if m <= 2 { 1 } else { 0 }) as i32;
    CalendarDate {
        year,
        month: m as u8,
        day: d as u8,
    }
}

/// Sanitizes an explicit trigger width, rejecting `NaN`, `±Inf`, and non-positive values.
#[inline]
fn sanitize_trigger_width(width: f32) -> Option<f32> {
    if width.is_finite() && width > 0.0 {
        Some(width)
    } else {
        None
    }
}

/// Returns `true` when `date` lies within the supported `1..=9999` Gregorian range AND the
/// optional inclusive `[min_date, max_date]` bounds.
#[inline]
fn is_date_selectable(
    date: CalendarDate,
    min_date: Option<CalendarDate>,
    max_date: Option<CalendarDate>,
) -> bool {
    date.year >= CalendarDate::MIN_YEAR
        && date.year <= CalendarDate::MAX_YEAR
        && date.is_within(min_date, max_date)
}

/// Clamps `date` safely into `CalendarDate::MIN..=CalendarDate::MAX` and `[min_date, max_date]`
/// (never panicking even if a caller passes inverted `min_date > max_date`).
#[inline]
fn clamp_date_to_bounds(
    date: CalendarDate,
    min_date: Option<CalendarDate>,
    max_date: Option<CalendarDate>,
) -> CalendarDate {
    let mut d = CalendarDate::new(date.year, date.month, date.day);
    if let (Some(min), Some(max)) = (min_date, max_date)
        && min > max
    {
        return d;
    }
    if let Some(min) = min_date {
        let min = CalendarDate::new(min.year, min.month, min.day);
        if d < min {
            d = min;
        }
    }
    if let Some(max) = max_date {
        let max = CalendarDate::new(max.year, max.month, max.day);
        if d > max {
            d = max;
        }
    }
    d
}

/// Chooses the initial anchor date when opening the popup: currently selected date (preserving
/// its month), or `today` clamped into `[min_date, max_date]` when nothing is selected.
#[inline]
fn initial_calendar_date(
    selected: Option<CalendarDate>,
    today: CalendarDate,
    min_date: Option<CalendarDate>,
    max_date: Option<CalendarDate>,
) -> CalendarDate {
    match selected {
        Some(d) => CalendarDate::new(d.year, d.month, d.day),
        None => clamp_date_to_bounds(today, min_date, max_date),
    }
}

/// Official WinUI 3 `CalendarViewDisplayMode` (`Month` / `Year` / `Decade`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CalendarViewDisplayMode {
    Month,
    Year,
    Decade,
}

impl CalendarViewDisplayMode {
    #[inline]
    const fn rank(self) -> u8 {
        match self {
            Self::Month => 0,
            Self::Year => 1,
            Self::Decade => 2,
        }
    }

    #[inline]
    const fn drill_up(self) -> Option<Self> {
        match self {
            Self::Month => Some(Self::Year),
            Self::Year => Some(Self::Decade),
            Self::Decade => None,
        }
    }

    #[inline]
    const fn drill_down(self) -> Option<Self> {
        match self {
            Self::Month => None,
            Self::Year => Some(Self::Month),
            Self::Decade => Some(Self::Year),
        }
    }

    #[inline]
    const fn has_more_views(self) -> bool {
        !matches!(self, Self::Decade)
    }
}

/// Returns the inclusive `(start_year, end_year)` bounds of the decade containing `year`,
/// clamped into `1..=9999` (matching WinUI 3 `CalendarViewGeneratorDecadeViewHost`:
/// `1 - 9`, `10 - 19`, ..., `2020 - 2029`, ..., `9990 - 9999`).
#[inline]
const fn decade_bounds(year: i32) -> (i32, i32) {
    let y = if year < CalendarDate::MIN_YEAR {
        CalendarDate::MIN_YEAR
    } else if year > CalendarDate::MAX_YEAR {
        CalendarDate::MAX_YEAR
    } else {
        year
    };
    if y < 10 {
        (CalendarDate::MIN_YEAR, 9)
    } else {
        let start = (y / 10) * 10;
        let end = start + 9;
        (
            start,
            if end > CalendarDate::MAX_YEAR {
                CalendarDate::MAX_YEAR
            } else {
                end
            },
        )
    }
}

/// Formats the `CalendarViewHeaderButton` label matching official WinUI 3 zh-CN:
/// - `Month`: `YYYY年M月` (e.g. `2026年12月`)
/// - `Year`: `YYYY年` (e.g. `2026年`)
/// - `Decade`: `YYYY - YYYY` (e.g. `2020 - 2029`)
fn calendar_header_text(mode: CalendarViewDisplayMode, view_month: CalendarDate) -> SharedString {
    match mode {
        CalendarViewDisplayMode::Month => {
            SharedString::from(format!("{}年{}月", view_month.year, view_month.month))
        }
        CalendarViewDisplayMode::Year => SharedString::from(format!("{}年", view_month.year)),
        CalendarViewDisplayMode::Decade => {
            let (start, end) = decade_bounds(view_month.year);
            SharedString::from(format!("{start} - {end}"))
        }
    }
}

/// Generates the 4×4 (`16`-cell) Year view month grid matching WinUI 3 `YearViewPanel`:
/// `1月..=12月` of `year` (in-scope) followed by `1月..=4月` of `year + 1` (out-of-scope).
const fn year_grid(year: i32) -> [(i32, u8, bool); 16] {
    let y = if year < CalendarDate::MIN_YEAR {
        CalendarDate::MIN_YEAR
    } else if year > CalendarDate::MAX_YEAR {
        CalendarDate::MAX_YEAR
    } else {
        year
    };
    let mut cells = [(y, 1, true); 16];
    let mut i = 0;
    while i < 16 {
        if i < 12 {
            cells[i] = (y, (i + 1) as u8, true);
        } else {
            cells[i] = (y + 1, (i - 11) as u8, false);
        }
        i += 1;
    }
    cells
}

/// Computes the Decade grid base year matching WinUI 3 `CalendarView` default `MinDate`
/// (`min_date.year` if set, otherwise `today.year - 100` clamped to `>= 1`).
#[inline]
const fn decade_grid_base_year(today: CalendarDate, min_date: Option<CalendarDate>) -> i32 {
    match min_date {
        Some(min) => {
            if min.year < CalendarDate::MIN_YEAR {
                CalendarDate::MIN_YEAR
            } else if min.year > CalendarDate::MAX_YEAR {
                CalendarDate::MAX_YEAR
            } else {
                min.year
            }
        }
        None => {
            let y = today.year - 100;
            if y < CalendarDate::MIN_YEAR {
                CalendarDate::MIN_YEAR
            } else {
                y
            }
        }
    }
}

/// Generates the 4×4 (`16`-cell) Decade view year grid matching WinUI 3 `DecadeViewPanel`:
/// aligns the decade start on the continuous 4-column stride from `base_year` (e.g. for
/// `2020 - 2029` with `base_year = 1926`, shows `2018, 2019` muted, `2020..=2029` in-scope,
/// `2030..=2033` muted) while clamping leading cells so years never dip below `1`.
const fn decade_grid(year: i32, base_year: i32) -> [(i32, bool); 16] {
    let (start, end) = decade_bounds(year);
    let lead = if start <= CalendarDate::MIN_YEAR {
        0
    } else {
        (start - base_year).rem_euclid(4)
    };
    let raw_start = start - lead;
    let grid_start = if raw_start < CalendarDate::MIN_YEAR {
        CalendarDate::MIN_YEAR
    } else {
        raw_start
    };
    let mut cells = [(CalendarDate::MIN_YEAR, false); 16];
    let mut i = 0;
    while i < 16 {
        let y = grid_start + i as i32;
        cells[i] = (y, y >= start && y <= end);
        i += 1;
    }
    cells
}

/// Returns `true` when `(year, month)` contains at least one selectable date within `1..=9999`
/// and optional inclusive `[min_date, max_date]`.
#[inline]
fn is_month_selectable(
    year: i32,
    month: u8,
    min_date: Option<CalendarDate>,
    max_date: Option<CalendarDate>,
) -> bool {
    if !(CalendarDate::MIN_YEAR..=CalendarDate::MAX_YEAR).contains(&year)
        || !(1..=12).contains(&month)
    {
        return false;
    }
    if let (Some(min), Some(max)) = (min_date, max_date)
        && min > max
    {
        return false;
    }
    if let Some(min) = min_date {
        let min = CalendarDate::new(min.year, min.month, min.day);
        if (year, month) < (min.year, min.month) {
            return false;
        }
    }
    if let Some(max) = max_date {
        let max = CalendarDate::new(max.year, max.month, max.day);
        if (year, month) > (max.year, max.month) {
            return false;
        }
    }
    true
}

/// Returns `true` when `year` contains at least one selectable date within `1..=9999` and
/// optional inclusive `[min_date, max_date]`.
#[inline]
fn is_year_selectable(
    year: i32,
    min_date: Option<CalendarDate>,
    max_date: Option<CalendarDate>,
) -> bool {
    if !(CalendarDate::MIN_YEAR..=CalendarDate::MAX_YEAR).contains(&year) {
        return false;
    }
    if let (Some(min), Some(max)) = (min_date, max_date)
        && min > max
    {
        return false;
    }
    if let Some(min) = min_date {
        let min = CalendarDate::new(min.year, min.month, min.day);
        if year < min.year {
            return false;
        }
    }
    if let Some(max) = max_date {
        let max = CalendarDate::new(max.year, max.month, max.day);
        if year > max.year {
            return false;
        }
    }
    true
}

/// Returns `true` when shifting `view_month` by `delta_months` moves to a distinct month that
/// does not step further past `[min_date, max_date]` or `0001-01..=9999-12`.
#[inline]
fn can_step_month(
    view_month: CalendarDate,
    delta_months: i32,
    min_date: Option<CalendarDate>,
    max_date: Option<CalendarDate>,
) -> bool {
    if delta_months == 0 {
        return false;
    }
    let cur = CalendarDate::new(view_month.year, view_month.month, 1);
    let target = cur.add_months(delta_months);
    if target.year == cur.year && target.month == cur.month {
        return false;
    }
    if delta_months < 0
        && let Some(min) = min_date
    {
        let min = CalendarDate::new(min.year, min.month, 1);
        if (target.year, target.month) < (min.year, min.month) {
            return false;
        }
    }
    if delta_months > 0
        && let Some(max) = max_date
    {
        let max = CalendarDate::new(max.year, max.month, 1);
        if (target.year, target.month) > (max.year, max.month) {
            return false;
        }
    }
    true
}

/// Returns `true` when shifting `year` by `delta_years` moves to a distinct year that does not
/// step further past `[min_date.year, max_date.year]` or `1..=9999`.
#[inline]
fn can_step_year(
    year: i32,
    delta_years: i32,
    min_date: Option<CalendarDate>,
    max_date: Option<CalendarDate>,
) -> bool {
    if delta_years == 0 {
        return false;
    }
    let cur = year.clamp(CalendarDate::MIN_YEAR, CalendarDate::MAX_YEAR);
    let target = ((cur as i64) + (delta_years as i64))
        .clamp(CalendarDate::MIN_YEAR as i64, CalendarDate::MAX_YEAR as i64)
        as i32;
    if target == cur {
        return false;
    }
    if delta_years < 0
        && let Some(min) = min_date
    {
        let min_y = min
            .year
            .clamp(CalendarDate::MIN_YEAR, CalendarDate::MAX_YEAR);
        if target < min_y {
            return false;
        }
    }
    if delta_years > 0
        && let Some(max) = max_date
    {
        let max_y = max
            .year
            .clamp(CalendarDate::MIN_YEAR, CalendarDate::MAX_YEAR);
        if target > max_y {
            return false;
        }
    }
    true
}

/// Shifts `year` by `delta_decades` decades while preserving decade-relative offset and
/// cleanly handling the 9-year first decade (`1 - 9` <-> `10 - 19`) and `9990 - 9999` ceiling.
#[inline]
fn step_decade_year(year: i32, delta_decades: i32) -> i32 {
    let cur = year.clamp(CalendarDate::MIN_YEAR, CalendarDate::MAX_YEAR);
    if delta_decades == 0 {
        return cur;
    }
    let (cur_start, _) = decade_bounds(cur);
    let offset = cur - cur_start;
    let raw_start = if cur_start == CalendarDate::MIN_YEAR {
        if delta_decades > 0 {
            (delta_decades as i64).saturating_mul(10)
        } else {
            1
        }
    } else {
        (cur_start as i64).saturating_add((delta_decades as i64).saturating_mul(10))
    };
    let (target_start, target_end) = if raw_start < 10 {
        (CalendarDate::MIN_YEAR, 9)
    } else if raw_start >= 9990 {
        (9990, CalendarDate::MAX_YEAR)
    } else {
        let s = raw_start as i32;
        (s, (s + 9).min(CalendarDate::MAX_YEAR))
    };
    (target_start + offset).clamp(target_start, target_end)
}

/// Returns `true` when stepping decades from `year` by `delta_decades` reaches a distinct
/// decade that still intersects `[min_date.year, max_date.year]` and `1..=9999`.
#[inline]
fn can_step_decade(
    year: i32,
    delta_decades: i32,
    min_date: Option<CalendarDate>,
    max_date: Option<CalendarDate>,
) -> bool {
    if delta_decades == 0 {
        return false;
    }
    let (cur_start, cur_end) = decade_bounds(year);
    let next_year = step_decade_year(year, delta_decades);
    let (next_start, next_end) = decade_bounds(next_year);
    if next_start == cur_start && next_end == cur_end {
        return false;
    }
    if delta_decades < 0
        && let Some(min) = min_date
    {
        let min_y = min
            .year
            .clamp(CalendarDate::MIN_YEAR, CalendarDate::MAX_YEAR);
        if next_end < min_y {
            return false;
        }
    }
    if delta_decades > 0
        && let Some(max) = max_date
    {
        let max_y = max
            .year
            .clamp(CalendarDate::MIN_YEAR, CalendarDate::MAX_YEAR);
        if next_start > max_y {
            return false;
        }
    }
    true
}

/// Returns `true` when stepping the active display mode by `delta` (`±1` month / year /
/// decade) stays within `[min_date, max_date]` and `1..=9999`.
#[inline]
fn can_step_scope(
    mode: CalendarViewDisplayMode,
    view_month: CalendarDate,
    delta: i32,
    min_date: Option<CalendarDate>,
    max_date: Option<CalendarDate>,
) -> bool {
    match mode {
        CalendarViewDisplayMode::Month => can_step_month(view_month, delta, min_date, max_date),
        CalendarViewDisplayMode::Year => can_step_year(view_month.year, delta, min_date, max_date),
        CalendarViewDisplayMode::Decade => {
            can_step_decade(view_month.year, delta, min_date, max_date)
        }
    }
}

/// Zero-allocation static day label for valid days `1..=31`.
#[inline]
fn day_label_str(day: u8) -> SharedString {
    DAY_LABELS
        .get(day as usize)
        .copied()
        .map(SharedString::new_static)
        .unwrap_or_else(|| SharedString::from(day.to_string()))
}

/// Zero-allocation static month label (`"1月"`..=`"12月"`).
#[inline]
fn month_label_str(month: u8) -> SharedString {
    MONTH_LABELS
        .get(month as usize)
        .copied()
        .map(SharedString::new_static)
        .unwrap_or_else(|| SharedString::from(format!("{month}月")))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CalendarNavKey {
    Left,
    Right,
    Up,
    Down,
    PageUp { shift: bool },
    PageDown { shift: bool },
    Home,
    End,
}

#[inline]
fn parse_calendar_nav_key(ev: &KeyEvent) -> Option<CalendarNavKey> {
    if ev.modifiers.ctrl || ev.modifiers.alt || ev.modifiers.cmd {
        return None;
    }
    match ev.key.as_ref() {
        "ArrowLeft" if !ev.modifiers.shift => Some(CalendarNavKey::Left),
        "ArrowRight" if !ev.modifiers.shift => Some(CalendarNavKey::Right),
        "ArrowUp" if !ev.modifiers.shift => Some(CalendarNavKey::Up),
        "ArrowDown" if !ev.modifiers.shift => Some(CalendarNavKey::Down),
        "Home" if !ev.modifiers.shift => Some(CalendarNavKey::Home),
        "End" if !ev.modifiers.shift => Some(CalendarNavKey::End),
        "PageUp" => Some(CalendarNavKey::PageUp {
            shift: ev.modifiers.shift,
        }),
        "PageDown" => Some(CalendarNavKey::PageDown {
            shift: ev.modifiers.shift,
        }),
        _ => None,
    }
}

#[inline]
fn apply_calendar_nav_key(
    current: CalendarDate,
    key: CalendarNavKey,
    min_date: Option<CalendarDate>,
    max_date: Option<CalendarDate>,
) -> CalendarDate {
    let candidate = match key {
        CalendarNavKey::Left => current.add_days(-1),
        CalendarNavKey::Right => current.add_days(1),
        CalendarNavKey::Up => current.add_days(-7),
        CalendarNavKey::Down => current.add_days(7),
        CalendarNavKey::PageUp { shift } => current.add_months(if shift { -12 } else { -1 }),
        CalendarNavKey::PageDown { shift } => current.add_months(if shift { 12 } else { 1 }),
        CalendarNavKey::Home => CalendarDate::new(current.year, current.month, 1),
        CalendarNavKey::End => CalendarDate::new(
            current.year,
            current.month,
            CalendarDate::days_in_month(current.year, current.month),
        ),
    };
    clamp_date_to_bounds(candidate, min_date, max_date)
}

#[inline]
fn parse_mode_switch_key(ev: &KeyEvent) -> Option<i8> {
    if ev.repeat || !ev.modifiers.ctrl || ev.modifiers.alt || ev.modifiers.cmd || ev.modifiers.shift
    {
        return None;
    }
    match ev.key.as_ref() {
        "ArrowUp" => Some(1),
        "ArrowDown" => Some(-1),
        _ => None,
    }
}

#[inline]
fn apply_year_nav_key(
    current: CalendarDate,
    key: CalendarNavKey,
    min_date: Option<CalendarDate>,
    max_date: Option<CalendarDate>,
) -> CalendarDate {
    let candidate = match key {
        CalendarNavKey::Left => current.add_months(-1),
        CalendarNavKey::Right => current.add_months(1),
        CalendarNavKey::Up => current.add_months(-4),
        CalendarNavKey::Down => current.add_months(4),
        CalendarNavKey::PageUp { .. } => current.add_months(-12),
        CalendarNavKey::PageDown { .. } => current.add_months(12),
        CalendarNavKey::Home => CalendarDate::new(current.year, 1, current.day),
        CalendarNavKey::End => CalendarDate::new(current.year, 12, current.day),
    };
    clamp_date_to_bounds(candidate, min_date, max_date)
}

#[inline]
fn apply_decade_nav_key(
    current: CalendarDate,
    key: CalendarNavKey,
    min_date: Option<CalendarDate>,
    max_date: Option<CalendarDate>,
) -> CalendarDate {
    let target_year = match key {
        CalendarNavKey::Left => current.year.saturating_sub(1),
        CalendarNavKey::Right => current.year.saturating_add(1),
        CalendarNavKey::Up => current.year.saturating_sub(4),
        CalendarNavKey::Down => current.year.saturating_add(4),
        CalendarNavKey::PageUp { .. } => step_decade_year(current.year, -1),
        CalendarNavKey::PageDown { .. } => step_decade_year(current.year, 1),
        CalendarNavKey::Home => decade_bounds(current.year).0,
        CalendarNavKey::End => decade_bounds(current.year).1,
    };
    let candidate = CalendarDate::new(target_year, current.month, current.day);
    clamp_date_to_bounds(candidate, min_date, max_date)
}

#[inline]
fn is_alt_down_key(ev: &KeyEvent) -> bool {
    !ev.repeat
        && ev.modifiers.alt
        && !ev.modifiers.ctrl
        && !ev.modifiers.cmd
        && !ev.modifiers.shift
        && (ev.key.as_ref() == "ArrowDown" || ev.code.as_ref() == "ArrowDown")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct DayCellMeta {
    date: CalendarDate,
    in_month: bool,
    is_today: bool,
    is_selected: bool,
    is_disabled: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct MonthCellMeta {
    year: i32,
    month: u8,
    in_scope: bool,
    is_today: bool,
    is_disabled: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct YearCellMeta {
    year: i32,
    in_scope: bool,
    is_today: bool,
    is_disabled: bool,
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

#[inline]
fn is_activate_key(ev: &KeyEvent) -> bool {
    !ev.repeat
        && !ev.modifiers.ctrl
        && !ev.modifiers.alt
        && !ev.modifiers.cmd
        && (ev.key.as_ref() == "Enter" || ev.key.as_ref() == " " || ev.code.as_ref() == "Space")
}

/// Official WinUI 3 `CalendarView` `HeaderButton` (`HeaderNavigationButtonStyle`):
/// full-width left-aligned `BodyStrong` SemiBold button (`ControlCornerRadius = 4px`,
/// `SubtleFillColorSecondary` hover, `SubtleFillColorTertiary` press, `TextFillColorDisabled`
/// when disabled in `Decade` mode).
fn calendar_header_button(
    label: impl Fn() -> SharedString + 'static,
    enabled: impl Fn() -> bool + 'static,
    text_opacity: AnimatedValue,
    on_click: impl Fn() + 'static,
) -> impl IntoElement {
    let (x1, y1, x2, y2) = FAST_OUT_SLOW_IN;
    let hovered = signal(false);
    let pressed = signal(false);
    let label: Rc<dyn Fn() -> SharedString> = Rc::new(label);
    let label_a11y = Rc::clone(&label);
    let enabled: Rc<dyn Fn() -> bool> = Rc::new(enabled);
    let enabled_text = Rc::clone(&enabled);
    let enabled_disabled = Rc::clone(&enabled);
    let enabled_focus = Rc::clone(&enabled);
    let enabled_bg = Rc::clone(&enabled);
    let enabled_down = Rc::clone(&enabled);
    let enabled_press = Rc::clone(&enabled);
    let enabled_key = Rc::clone(&enabled);
    let on_click = Rc::new(on_click);
    let on_click_key = Rc::clone(&on_click);

    let title = text(move || label())
        .text_size(px(TYPE_BODY_STRONG))
        .line_height(px(LINE_HEIGHT_BODY))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(move || {
            if !enabled_text() {
                FluentColors::text_disabled()
            } else if pressed.get() {
                FluentColors::text_secondary()
            } else {
                FluentColors::text_primary()
            }
        })
        .bind_opacity(&text_opacity)
        .pointer_events(PointerEvents::None);

    view()
        .role(AccessibilityRole::Button)
        .label(move || label_a11y())
        .disabled(move || !enabled_disabled())
        .focusable(move || enabled_focus())
        .flex_1()
        .h(px(CALENDAR_NAV_BTN_SIZE))
        .px(px(CALENDAR_HEADER_BTN_PAD_X))
        .rounded(px(CONTROL_CORNER_RADIUS))
        .flex_row()
        .items_center()
        .justify_start()
        .bg(move || {
            if !enabled_bg() {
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
        .focus_visible(focus_ring)
        .on_mouse_enter(move |_: &MouseEvent| hovered.set(true))
        .on_mouse_leave(move |_: &MouseEvent| {
            hovered.set(false);
            pressed.set(false);
        })
        .on_press_down(move |_: &PressEvent| {
            if enabled_down() {
                pressed.set(true);
            }
        })
        .on_press_up(move |_: &PressEvent| pressed.set(false))
        .on_press(move |_: &PressEvent| {
            if enabled_press() {
                on_click();
            }
        })
        .on_key_down(move |ev: &KeyEvent| {
            if is_activate_key(ev) && enabled_key() {
                on_click_key();
            }
        })
        .child(title)
}

/// Subtle `32×32` navigation button (`CaretUpSolid8` / `CaretDownSolid8`) in the `CalendarView`
/// header row, honoring disabled state at `[min_date, max_date]` and year `1..=9999` boundaries.
fn calendar_nav_button(
    glyph: SegoeGlyph,
    a11y_label: impl Fn() -> SharedString + 'static,
    enabled: impl Fn() -> bool + 'static,
    on_click: impl Fn() + 'static,
) -> impl IntoElement {
    let (x1, y1, x2, y2) = FAST_OUT_SLOW_IN;
    let hovered = signal(false);
    let pressed = signal(false);
    let enabled: Rc<dyn Fn() -> bool> = Rc::new(enabled);
    let enabled_icon = Rc::clone(&enabled);
    let enabled_disabled = Rc::clone(&enabled);
    let enabled_focus = Rc::clone(&enabled);
    let enabled_bg = Rc::clone(&enabled);
    let enabled_down = Rc::clone(&enabled);
    let enabled_press = Rc::clone(&enabled);
    let enabled_key = Rc::clone(&enabled);
    let on_click = Rc::new(on_click);
    let on_click_key = Rc::clone(&on_click);

    let icon = canvas(move || {
        let color = if !enabled_icon() {
            FluentColors::text_disabled()
        } else if pressed.get() {
            FluentColors::text_secondary()
        } else {
            FluentColors::text_primary()
        };
        paint_segoe_glyph(glyph, CALENDAR_NAV_CARET_SIZE, resolve_color(color))
    })
    .size(px(CALENDAR_NAV_CARET_SIZE))
    .pointer_events(PointerEvents::None);

    view()
        .role(AccessibilityRole::Button)
        .label(a11y_label)
        .disabled(move || !enabled_disabled())
        .focusable(move || enabled_focus())
        .w(px(CALENDAR_NAV_BTN_SIZE))
        .h(px(CALENDAR_NAV_BTN_SIZE))
        .rounded(px(CONTROL_CORNER_RADIUS))
        .flex_shrink(0.0)
        .items_center()
        .justify_center()
        .bg(move || {
            if !enabled_bg() {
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
        .focus_visible(focus_ring)
        .on_mouse_enter(move |_: &MouseEvent| hovered.set(true))
        .on_mouse_leave(move |_: &MouseEvent| {
            hovered.set(false);
            pressed.set(false);
        })
        .on_press_down(move |_: &PressEvent| {
            if enabled_down() {
                pressed.set(true);
            }
        })
        .on_press_up(move |_: &PressEvent| pressed.set(false))
        .on_press(move |_: &PressEvent| {
            if enabled_press() {
                on_click();
            }
        })
        .on_key_down(move |ev: &KeyEvent| {
            if is_activate_key(ev) && enabled_key() {
                on_click_key();
            }
        })
        .child(icon)
}

/// Paints the circular WinUI 3 `CalendarViewItem` chrome (`56×56`) used by Year (month) and
/// Decade (year) views (`CalendarViewBaseItemChrome.cpp` + `CalendarViewGeneratorHost.cpp`):
/// - Today: solid `AccentFillColorDefault` circle (`Secondary` hover, `Tertiary` press,
///   `AccentFillColorDisabled` when out-of-range). Per WinUI 3, Year and Decade views do not
///   render selection rings (`CalendarViewGeneratorYearViewHost.cpp` / `DecadeViewHost.cpp`).
/// - Normal / Out-of-scope: transparent rest, `SubtleFillColorSecondary` hover,
///   `SubtleFillColorTertiary` press.
fn paint_month_year_cell_chrome(
    is_today: bool,
    is_disabled: bool,
    hovered: bool,
    pressed: bool,
) -> Painter {
    let center = CALENDAR_MONTH_YEAR_CELL_SIZE * 0.5;
    let outer_r = center - 0.5;
    let mut p = Painter::new();

    if is_disabled {
        if is_today {
            p = p
                .begin_path()
                .arc(px(center), px(center), px(center), 0.0, TAU)
                .close_path()
                .fill_color(resolve_color(FluentColors::accent_disabled()))
                .fill();
        }
        return p;
    }

    if is_today {
        let fill = if pressed {
            FluentColors::accent_tertiary()
        } else if hovered {
            FluentColors::accent_secondary()
        } else {
            FluentColors::accent_default()
        };
        return p
            .begin_path()
            .arc(px(center), px(center), px(center), 0.0, TAU)
            .close_path()
            .fill_color(resolve_color(fill))
            .fill();
    }

    if pressed {
        p = p
            .begin_path()
            .arc(px(center), px(center), px(outer_r), 0.0, TAU)
            .close_path()
            .fill_color(resolve_color(FluentColors::subtle_tertiary()))
            .fill();
    } else if hovered {
        p = p
            .begin_path()
            .arc(px(center), px(center), px(outer_r), 0.0, TAU)
            .close_path()
            .fill_color(resolve_color(FluentColors::subtle_secondary()))
            .fill();
    }

    p
}

/// Paints the circular WinUI 3 `CalendarViewDayItem` chrome (`40×40`) in a single Direct2D pass:
/// - Today: solid `AccentFillColorDefault` circle (`Secondary` hover, `Tertiary` press,
///   `AccentFillColorDisabled` when out-of-range).
/// - Today + Selected: solid accent circle + crisp `1px` inner `TextOnAccentFillColorPrimary` ring.
/// - Selected (not today): hover/press subtle fill + crisp `1px` outer `AccentFillColorDefault`
///   ring (`AccentFillColorDisabled` when out-of-range).
/// - Normal: transparent rest, `SubtleFillColorSecondary` hover, `SubtleFillColorTertiary` press.
fn paint_day_cell_chrome(
    is_today: bool,
    is_selected: bool,
    is_disabled: bool,
    hovered: bool,
    pressed: bool,
) -> Painter {
    let center = CALENDAR_CELL_SIZE * 0.5;
    let outer_r = center - 0.5;
    let mut p = Painter::new();

    if is_disabled {
        if is_today {
            let today_outer_r = center;
            p = p
                .begin_path()
                .arc(px(center), px(center), px(today_outer_r), 0.0, TAU)
                .close_path()
                .fill_color(resolve_color(FluentColors::accent_disabled()))
                .fill();
            if is_selected {
                let inner_ring_r = today_outer_r - TODAY_SELECTED_INNER_RING_INSET;
                p = p
                    .begin_path()
                    .arc(px(center), px(center), px(inner_ring_r), 0.0, TAU)
                    .close_path()
                    .stroke_color(resolve_color(FluentColors::text_on_accent_disabled()))
                    .line_width(px(STROKE_THIN))
                    .stroke();
            }
        } else if is_selected {
            p = p
                .begin_path()
                .arc(px(center), px(center), px(outer_r - 0.5), 0.0, TAU)
                .close_path()
                .stroke_color(resolve_color(FluentColors::accent_disabled()))
                .line_width(px(STROKE_THIN))
                .stroke();
        }
        return p;
    }

    if is_today {
        let fill = if pressed {
            FluentColors::accent_tertiary()
        } else if hovered {
            FluentColors::accent_secondary()
        } else {
            FluentColors::accent_default()
        };
        let today_outer_r = center;
        p = p
            .begin_path()
            .arc(px(center), px(center), px(today_outer_r), 0.0, TAU)
            .close_path()
            .fill_color(resolve_color(fill))
            .fill();

        if is_selected {
            // WinUI 3 `CalendarViewTodaySelectedInnerBorderBrush`: tight 1px white/inverse inner
            // ring inset 1.5px from outer radius so the outer accent ring is 1px and inner fill
            // stays maximized (36px diameter inside 40px cell).
            let inner_ring_r = today_outer_r - TODAY_SELECTED_INNER_RING_INSET;
            p = p
                .begin_path()
                .arc(px(center), px(center), px(inner_ring_r), 0.0, TAU)
                .close_path()
                .stroke_color(resolve_color(FluentColors::text_on_accent_primary()))
                .line_width(px(STROKE_THIN))
                .stroke();
        }
        return p;
    }

    if pressed {
        p = p
            .begin_path()
            .arc(px(center), px(center), px(outer_r), 0.0, TAU)
            .close_path()
            .fill_color(resolve_color(FluentColors::subtle_tertiary()))
            .fill();
    } else if hovered {
        p = p
            .begin_path()
            .arc(px(center), px(center), px(outer_r), 0.0, TAU)
            .close_path()
            .fill_color(resolve_color(FluentColors::subtle_secondary()))
            .fill();
    }

    if is_selected {
        let ring_color = if pressed {
            FluentColors::accent_tertiary()
        } else if hovered {
            FluentColors::accent_secondary()
        } else {
            FluentColors::accent_default()
        };
        p = p
            .begin_path()
            .arc(px(center), px(center), px(outer_r - 0.5), 0.0, TAU)
            .close_path()
            .stroke_color(resolve_color(ring_color))
            .line_width(px(STROKE_THIN))
            .stroke();
    }

    p
}

/// Official Microsoft WinUI 3 `CalendarDatePicker` with an anchored `CalendarView` popup.
pub fn calendar_date_picker(
    value: impl Fn() -> Option<CalendarDate> + 'static,
    today: CalendarDate,
    placeholder: impl IntoReactive<SharedString>,
    min_date: Option<CalendarDate>,
    max_date: Option<CalendarDate>,
    width: f32,
    on_change: impl Fn(CalendarDate) + 'static,
) -> impl IntoElement {
    let fast_out_slow_in = bezier_easing(FAST_OUT_SLOW_IN);
    let value_fn: Rc<dyn Fn() -> Option<CalendarDate>> = Rc::new(value);
    let on_change: Rc<dyn Fn(CalendarDate)> = Rc::new(on_change);
    let placeholder_rx = placeholder.into_reactive();
    let today = CalendarDate::new(today.year, today.month, today.day);
    let safe_width = sanitize_trigger_width(width);

    let open = signal(false);
    let mounted = signal(false);
    let closing = signal(false);
    let generation = stored(0_u64);
    let hovered = signal(false);
    let pressed = signal(false);
    let suppress_next_open = stored(false);
    let closed_by_outside = stored(false);
    let focus_raf: Stored<Option<Spawned<()>>> = stored(None);
    let close_task: Stored<Option<Spawned<()>>> = stored(None);
    let suppress_reset_raf: Stored<Option<Spawned<()>>> = stored(None);
    let mode_transition_task: Stored<Option<Spawned<()>>> = stored(None);
    let mode_transition_gen = stored(0_u64);
    let cell_refs_holder: Stored<Option<[ElementRef; 42]>> = stored(None);
    let month_cell_refs_holder: Stored<Option<[ElementRef; 16]>> = stored(None);
    let decade_cell_refs_holder: Stored<Option<[ElementRef; 16]>> = stored(None);
    let box_size = signal((
        safe_width.unwrap_or(DEFAULT_TRIGGER_MIN_WIDTH),
        CONTROL_HEIGHT,
    ));

    let initial_anchor = initial_calendar_date(untracked(|| value_fn()), today, min_date, max_date);
    let display_mode = signal(CalendarViewDisplayMode::Month);
    let view_month = signal(CalendarDate::new(
        initial_anchor.year,
        initial_anchor.month,
        1,
    ));
    let focused_date = signal(initial_anchor);
    let decade_base_year = decade_grid_base_year(today, min_date);

    let trigger_ref = element_ref();
    let popup_ref = element_ref();

    let popup_opacity = animated_value(0.0_f32);
    let popup_ty = animated_value(0.0_f32);
    let header_opacity = animated_value(1.0_f32);
    let month_opacity = animated_value(1.0_f32);
    let month_scale = animated_value(1.0_f32);
    let year_opacity = animated_value(0.0_f32);
    let year_scale = animated_value(1.0_f32);
    let decade_opacity = animated_value(0.0_f32);
    let decade_scale = animated_value(1.0_f32);

    let cancel_focus_raf = move || {
        if let Some(task) = focus_raf.try_with(Option::take).flatten() {
            task.cancel();
        }
    };
    let cancel_close_task = move || {
        if let Some(task) = close_task.try_with(Option::take).flatten() {
            task.cancel();
        }
    };
    let cancel_suppress_reset_raf = move || {
        if let Some(task) = suppress_reset_raf.try_with(Option::take).flatten() {
            task.cancel();
        }
    };
    let cancel_mode_transition = move || {
        if let Some(task) = mode_transition_task.try_with(Option::take).flatten() {
            task.cancel();
        }
    };

    cleanup(move || {
        cancel_focus_raf();
        cancel_close_task();
        cancel_suppress_reset_raf();
        cancel_mode_transition();
    });

    let layer_anims = move |mode: CalendarViewDisplayMode| -> (AnimatedValue, AnimatedValue) {
        match mode {
            CalendarViewDisplayMode::Month => (month_opacity, month_scale),
            CalendarViewDisplayMode::Year => (year_opacity, year_scale),
            CalendarViewDisplayMode::Decade => (decade_opacity, decade_scale),
        }
    };

    let set_mode_instant = move |target: CalendarViewDisplayMode| {
        cancel_mode_transition();
        mode_transition_gen.replace(mode_transition_gen.get().wrapping_add(1));
        header_opacity.stop();
        header_opacity.set(1.0);
        for mode in [
            CalendarViewDisplayMode::Month,
            CalendarViewDisplayMode::Year,
            CalendarViewDisplayMode::Decade,
        ] {
            let (op, sc) = layer_anims(mode);
            op.stop();
            sc.stop();
            op.set(if mode == target { 1.0 } else { 0.0 });
            sc.set(1.0);
        }
    };

    let focus_active_cell = move || {
        let target = focused_date.get_untracked();
        let ym = view_month.get_untracked();
        match display_mode.get_untracked() {
            CalendarViewDisplayMode::Month => {
                if is_date_selectable(target, min_date, max_date) {
                    let grid = CalendarDate::month_grid(ym.year, ym.month);
                    if let Some(idx) = grid.iter().position(|(d, _)| *d == target)
                        && let Some(refs) = cell_refs_holder.try_with(|opt| *opt).flatten()
                    {
                        refs[idx].focus();
                        return;
                    }
                }
            }
            CalendarViewDisplayMode::Year => {
                if is_month_selectable(target.year, target.month, min_date, max_date) {
                    let grid = year_grid(ym.year);
                    if let Some(idx) = grid
                        .iter()
                        .position(|(y, m, _)| *y == target.year && *m == target.month)
                        && let Some(refs) = month_cell_refs_holder.try_with(|opt| *opt).flatten()
                    {
                        refs[idx].focus();
                        return;
                    }
                }
            }
            CalendarViewDisplayMode::Decade => {
                if is_year_selectable(target.year, min_date, max_date) {
                    let grid = decade_grid(ym.year, decade_base_year);
                    if let Some(idx) = grid.iter().position(|(y, _)| *y == target.year)
                        && let Some(refs) = decade_cell_refs_holder.try_with(|opt| *opt).flatten()
                    {
                        refs[idx].focus();
                        return;
                    }
                }
            }
        }
        popup_ref.focus();
    };

    let schedule_focus_active_cell = move || {
        cancel_focus_raf();
        let g = generation.get();
        let task = request_animation_frame(move |_| {
            if generation.get() == g && open.get_untracked() {
                focus_active_cell();
            }
        });
        focus_raf.replace(Some(task));
    };

    let transition_display_mode = move |next: CalendarViewDisplayMode, focus_target: bool| {
        let prev = display_mode.get_untracked();
        if prev == next {
            if focus_target {
                schedule_focus_active_cell();
            }
            return;
        }
        cancel_mode_transition();
        let tg = mode_transition_gen.get().wrapping_add(1);
        mode_transition_gen.replace(tg);
        display_mode.set(next);

        if reduce_motion() {
            set_mode_instant(next);
        } else {
            let drilling_up = next.rank() > prev.rank();
            let exit_scale = if drilling_up {
                MODE_ZOOM_OUT_SCALE
            } else {
                MODE_ZOOM_IN_SCALE
            };
            let enter_start_scale = if drilling_up {
                MODE_ZOOM_IN_SCALE
            } else {
                MODE_ZOOM_OUT_SCALE
            };

            // Hide any third uninvolved layer immediately.
            for mode in [
                CalendarViewDisplayMode::Month,
                CalendarViewDisplayMode::Year,
                CalendarViewDisplayMode::Decade,
            ] {
                if mode != prev && mode != next {
                    let (op, sc) = layer_anims(mode);
                    op.stop();
                    sc.stop();
                    op.set(0.0);
                    sc.set(1.0);
                }
            }

            // WinUI 3 `HeaderButtonStates::ViewChanging`: fade header text 0 -> 1 in 167ms.
            header_opacity.stop();
            header_opacity.set(0.0);
            let _ = header_opacity.timing(1.0, DURATION_FAST_MS, fast_out_slow_in);

            let (prev_op, prev_sc) = layer_anims(prev);
            let (next_op, next_sc) = layer_anims(next);

            prev_op.stop();
            prev_sc.stop();
            next_op.stop();
            next_sc.stop();
            next_op.set(0.0);
            next_sc.set(enter_start_scale);

            let exit_done = prev_op.timing(0.0, MODE_EXIT_DURATION_MS, fast_out_slow_in);
            let _ = prev_sc.timing(exit_scale, MODE_EXIT_DURATION_MS, fast_out_slow_in);

            let task = spawn(async move {
                let _ = exit_done.await;
                if mode_transition_gen.get() == tg {
                    prev_sc.set(1.0);
                    let _ = next_op.timing(1.0, DURATION_NORMAL_MS, fast_out_slow_in);
                    let _ = next_sc.timing(1.0, DURATION_NORMAL_MS, fast_out_slow_in);
                }
            });
            mode_transition_task.replace(Some(task));
        }

        // Always move focus to the active grid cell when explicitly requested OR when drilling
        // into Decade mode (since `HeaderButton` becomes disabled in Decade mode).
        if focus_target || !next.has_more_views() {
            schedule_focus_active_cell();
        }
    };

    let bg_anim = animated_value(0.0_f32);
    let bg_paint = bg_anim.interpolate_colors(
        &[0.0, 1.0, 2.0],
        &[
            FluentColors::control_default(),
            FluentColors::control_secondary(),
            FluentColors::control_tertiary(),
        ],
    );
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
                bg_anim.stop();
                bg_anim.set(target);
            } else {
                let _ = bg_anim.timing(target, DURATION_FASTER_MS, fast_out_slow_in);
            }
        }
    });

    // Manage popup mount/open/close animation lifecycle and focus restoration.
    effect(move || {
        if open.get() {
            cancel_focus_raf();
            cancel_close_task();
            let g = generation.get().wrapping_add(1);
            generation.replace(g);
            closed_by_outside.replace(false);
            let was_mounted = mounted.get_untracked();
            let was_closing = closing.get_untracked();
            mounted.set(true);
            closing.set(false);
            if !was_mounted {
                popup_opacity.stop();
                popup_ty.stop();
                if reduce_motion() {
                    popup_opacity.set(1.0);
                    popup_ty.set(0.0);
                } else {
                    popup_opacity.set(0.0);
                    popup_ty.set(POPUP_ENTER_OFFSET_Y);
                    let _ = popup_opacity.timing(1.0, DURATION_FAST_MS, fast_out_slow_in);
                    let _ = popup_ty.timing(0.0, DURATION_FAST_MS, fast_out_slow_in);
                }
            } else if was_closing {
                // Re-opened mid-close fade: smoothly reverse back to open without snapping.
                popup_opacity.stop();
                popup_ty.stop();
                if reduce_motion() {
                    popup_opacity.set(1.0);
                    popup_ty.set(0.0);
                } else {
                    let _ = popup_opacity.timing(1.0, DURATION_FASTER_MS, fast_out_slow_in);
                    let _ = popup_ty.timing(0.0, DURATION_FAST_MS, fast_out_slow_in);
                }
            }
            if !was_mounted || was_closing {
                let task = request_animation_frame(move |_| {
                    if generation.get() == g && open.get_untracked() {
                        focus_active_cell();
                    }
                });
                focus_raf.replace(Some(task));
            }
        } else if mounted.get_untracked() && !closing.get_untracked() {
            cancel_focus_raf();
            cancel_close_task();
            cancel_mode_transition();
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
                close_task.replace(Some(task));
            }
        }
    });

    let open_popup: Rc<dyn Fn()> = {
        let value_fn = Rc::clone(&value_fn);
        Rc::new(move || {
            let anchor = initial_calendar_date(untracked(|| value_fn()), today, min_date, max_date);
            display_mode.set(CalendarViewDisplayMode::Month);
            set_mode_instant(CalendarViewDisplayMode::Month);
            view_month.set(CalendarDate::new(anchor.year, anchor.month, 1));
            focused_date.set(anchor);
            trigger_ref.focus_back_origin();
            open.set(true);
        })
    };

    let toggle_open: Rc<dyn Fn()> = {
        let open_popup = Rc::clone(&open_popup);
        Rc::new(move || {
            if open.get_untracked() {
                open.set(false);
            } else {
                open_popup();
            }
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

    let value_for_label = Rc::clone(&value_fn);
    let value_for_color = Rc::clone(&value_fn);
    let trigger_text = text(move || match value_for_label() {
        Some(d) => SharedString::from(d.format_display()),
        None => placeholder_rx.get(),
    })
    .flex_1()
    .truncate()
    .text_size(px(TYPE_BODY))
    .line_height(px(LINE_HEIGHT_BODY))
    .font_weight(FontWeight::NORMAL)
    .text_color(move || {
        if value_for_color().is_none() || pressed.get() {
            FluentColors::text_secondary()
        } else {
            FluentColors::text_primary()
        }
    })
    .pointer_events(PointerEvents::None);

    let calendar_glyph = view()
        .w(px(CALENDAR_ICON_SLOT_W))
        .h(px(CONTROL_HEIGHT))
        .flex_shrink(0.0)
        .items_center()
        .justify_center()
        .pointer_events(PointerEvents::None)
        .child(
            canvas(move || {
                paint_segoe_glyph(
                    SegoeGlyph::Calendar,
                    CALENDAR_ICON_SIZE,
                    resolve_color(FluentColors::text_secondary()),
                )
            })
            .size(px(CALENDAR_ICON_SIZE)),
        );

    let toggle_press = Rc::clone(&toggle_open);
    let toggle_key = Rc::clone(&toggle_open);
    let open_alt_down = Rc::clone(&open_popup);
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
        .min_h(px(CONTROL_HEIGHT))
        .pl(px(CONTROL_PAD_X))
        .rounded(px(CONTROL_CORNER_RADIUS))
        .flex_row()
        .items_center()
        .justify_between()
        .focus_visible(focus_ring)
        .on_mouse_enter(move |_: &MouseEvent| hovered.set(true))
        .on_mouse_leave(move |_: &MouseEvent| {
            hovered.set(false);
            pressed.set(false);
            cancel_suppress_reset_raf();
            suppress_next_open.replace(false);
        })
        .on_press_down(move |_: &PressEvent| pressed.set(true))
        .on_press_up(move |_: &PressEvent| pressed.set(false))
        .on_press(move |_: &PressEvent| {
            cancel_suppress_reset_raf();
            if suppress_next_open.replace(false) {
                return;
            }
            toggle_press();
        })
        .on_key_down(move |ev: &KeyEvent| {
            if is_activate_key(ev) {
                cancel_suppress_reset_raf();
                suppress_next_open.replace(false);
                toggle_key();
            } else if is_alt_down_key(ev) && !open.get_untracked() {
                cancel_suppress_reset_raf();
                suppress_next_open.replace(false);
                open_alt_down();
            }
        })
        .on_layout(move |b: &Bounds<Points>| {
            let w = b.size.width.0;
            let h = b.size.height.0;
            if w.is_finite() && h.is_finite() {
                let (pw, ph) = box_size.get_untracked();
                if (pw - w).abs() > 0.01 || (ph - h).abs() > 0.01 {
                    box_size.set((w, h));
                }
            }
        })
        .child(trigger_chrome)
        .child(trigger_text)
        .child(calendar_glyph);

    trigger = match safe_width {
        Some(w) => trigger.w(px(w)),
        None => trigger.min_w(px(DEFAULT_TRIGGER_MIN_WIDTH)),
    };

    let value_for_popup = Rc::clone(&value_fn);
    let on_change_for_popup = Rc::clone(&on_change);

    let calendar_overlay = when(
        move || mounted.get(),
        move || {
            let grid = computed(move || {
                let ym = view_month.get();
                CalendarDate::month_grid(ym.year, ym.month)
            });
            let months_grid = computed(move || year_grid(view_month.get().year));
            let years_grid = computed(move || decade_grid(view_month.get().year, decade_base_year));
            let value_for_selected = Rc::clone(&value_for_popup);
            let selected_date = computed(move || value_for_selected());

            let cell_refs: [ElementRef; 42] = std::array::from_fn(|_| element_ref());
            let month_cell_refs: [ElementRef; 16] = std::array::from_fn(|_| element_ref());
            let decade_cell_refs: [ElementRef; 16] = std::array::from_fn(|_| element_ref());
            cell_refs_holder.replace(Some(cell_refs));
            month_cell_refs_holder.replace(Some(month_cell_refs));
            decade_cell_refs_holder.replace(Some(decade_cell_refs));
            cleanup(move || {
                cell_refs_holder.replace(None);
                month_cell_refs_holder.replace(None);
                decade_cell_refs_holder.replace(None);
            });

            let step_active_scope = move |delta: i32, refocus_if_boundary: bool| {
                let mode = display_mode.get_untracked();
                let cur_ym = view_month.get_untracked();
                if !can_step_scope(mode, cur_ym, delta, min_date, max_date) {
                    return;
                }
                let next_ym = match mode {
                    CalendarViewDisplayMode::Month => cur_ym.add_months(delta),
                    CalendarViewDisplayMode::Year => {
                        let next_year = (cur_ym.year + delta)
                            .clamp(CalendarDate::MIN_YEAR, CalendarDate::MAX_YEAR);
                        CalendarDate::new(next_year, cur_ym.month, 1)
                    }
                    CalendarViewDisplayMode::Decade => {
                        let next_year = step_decade_year(cur_ym.year, delta);
                        CalendarDate::new(next_year, cur_ym.month, 1)
                    }
                };
                let cur_focus = focused_date.get_untracked();
                let next_focus = match mode {
                    CalendarViewDisplayMode::Month => {
                        let next_day = cur_focus
                            .day
                            .min(CalendarDate::days_in_month(next_ym.year, next_ym.month));
                        clamp_date_to_bounds(
                            CalendarDate::new(next_ym.year, next_ym.month, next_day),
                            min_date,
                            max_date,
                        )
                    }
                    CalendarViewDisplayMode::Year | CalendarViewDisplayMode::Decade => {
                        clamp_date_to_bounds(
                            CalendarDate::new(next_ym.year, cur_focus.month, cur_focus.day),
                            min_date,
                            max_date,
                        )
                    }
                };
                let synced_ym = CalendarDate::new(next_focus.year, next_focus.month, 1);
                view_month.set(synced_ym);
                focused_date.set(next_focus);
                if refocus_if_boundary
                    && !can_step_scope(mode, synced_ym, delta, min_date, max_date)
                {
                    focus_active_cell();
                }
            };

            let select_month_and_drill_down = move |year: i32, month: u8| {
                if !is_month_selectable(year, month, min_date, max_date) {
                    return;
                }
                let cur_focus = focused_date.get_untracked();
                let clamped = clamp_date_to_bounds(
                    CalendarDate::new(year, month, cur_focus.day),
                    min_date,
                    max_date,
                );
                view_month.set(CalendarDate::new(clamped.year, clamped.month, 1));
                focused_date.set(clamped);
                transition_display_mode(CalendarViewDisplayMode::Month, true);
            };

            let select_year_and_drill_down = move |year: i32| {
                if !is_year_selectable(year, min_date, max_date) {
                    return;
                }
                let cur_focus = focused_date.get_untracked();
                let clamped = clamp_date_to_bounds(
                    CalendarDate::new(year, cur_focus.month, cur_focus.day),
                    min_date,
                    max_date,
                );
                view_month.set(CalendarDate::new(clamped.year, clamped.month, 1));
                focused_date.set(clamped);
                transition_display_mode(CalendarViewDisplayMode::Year, true);
            };

            let header = view()
                .w_full()
                .h(px(CALENDAR_HEADER_HEIGHT))
                .px(px(CALENDAR_HEADER_PAD_X))
                .flex_row()
                .items_center()
                .gap(px(CALENDAR_GRID_PAD_X))
                .child(calendar_header_button(
                    move || calendar_header_text(display_mode.get(), view_month.get()),
                    move || display_mode.get().has_more_views(),
                    header_opacity,
                    move || {
                        if let Some(next_mode) = display_mode.get_untracked().drill_up() {
                            transition_display_mode(next_mode, false);
                        }
                    },
                ))
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .flex_shrink(0.0)
                        .gap(px(CALENDAR_GRID_PAD_X))
                        .child(calendar_nav_button(
                            SegoeGlyph::CaretUpSolid8,
                            move || match display_mode.get() {
                                CalendarViewDisplayMode::Month => {
                                    SharedString::new_static("Previous month")
                                }
                                CalendarViewDisplayMode::Year => {
                                    SharedString::new_static("Previous year")
                                }
                                CalendarViewDisplayMode::Decade => {
                                    SharedString::new_static("Previous decade")
                                }
                            },
                            move || {
                                can_step_scope(
                                    display_mode.get(),
                                    view_month.get(),
                                    -1,
                                    min_date,
                                    max_date,
                                )
                            },
                            move || step_active_scope(-1, true),
                        ))
                        .child(calendar_nav_button(
                            SegoeGlyph::CaretDownSolid8,
                            move || match display_mode.get() {
                                CalendarViewDisplayMode::Month => {
                                    SharedString::new_static("Next month")
                                }
                                CalendarViewDisplayMode::Year => {
                                    SharedString::new_static("Next year")
                                }
                                CalendarViewDisplayMode::Decade => {
                                    SharedString::new_static("Next decade")
                                }
                            },
                            move || {
                                can_step_scope(
                                    display_mode.get(),
                                    view_month.get(),
                                    1,
                                    min_date,
                                    max_date,
                                )
                            },
                            move || step_active_scope(1, true),
                        )),
                );

            let separator = view()
                .w_full()
                .h(px(STROKE_THIN))
                .bg(FluentColors::divider_stroke());

            // ── Month View (Weekday Header + 6×7 Day Grid) ────────────────────────
            let mut weekday_row = view()
                .w_full()
                .h(px(CALENDAR_WEEKDAY_ROW_HEIGHT))
                .px(px(CALENDAR_GRID_PAD_X))
                .flex_row()
                .items_center()
                .gap(px(CALENDAR_GRID_GAP));

            for day_name in WEEKDAY_LABELS {
                weekday_row = weekday_row.child(
                    view()
                        .w(px(CALENDAR_CELL_SIZE))
                        .h(px(CALENDAR_WEEKDAY_ROW_HEIGHT))
                        .items_center()
                        .justify_center()
                        .child(
                            text(day_name)
                                .text_size(px(TYPE_CAPTION))
                                .line_height(px(LINE_HEIGHT_CAPTION))
                                .font_weight(FontWeight::NORMAL)
                                .text_color(FluentColors::text_primary()),
                        ),
                );
            }

            let on_commit_key = Rc::clone(&on_change_for_popup);
            let mut day_rows = view()
                .w_full()
                .px(px(CALENDAR_GRID_PAD_X))
                .pb(px(CALENDAR_GRID_PAD_BOTTOM))
                .flex_col()
                .gap(px(CALENDAR_ROW_GAP))
                .on_wheel(move |ev: &WheelEvent| {
                    let (_, dy) = ev.delta.xy();
                    if dy.is_finite() {
                        if dy < 0.0 {
                            step_active_scope(-1, false);
                        } else if dy > 0.0 {
                            step_active_scope(1, false);
                        }
                    }
                })
                .on_key_down(move |ev: &KeyEvent| {
                    if display_mode.get_untracked() == CalendarViewDisplayMode::Month
                        && is_activate_key(ev)
                    {
                        let target = focused_date.get_untracked();
                        if is_date_selectable(target, min_date, max_date) {
                            on_commit_key(target);
                            open.set(false);
                        }
                    }
                });

            for row in 0..6 {
                let mut row_view = view()
                    .w_full()
                    .flex_row()
                    .items_center()
                    .gap(px(CALENDAR_GRID_GAP));

                for col in 0..7 {
                    let cell_idx = row * 7 + col;
                    let cell_ref = cell_refs[cell_idx];
                    let cell_hovered = signal(false);
                    let cell_pressed = signal(false);
                    let on_pick = Rc::clone(&on_change_for_popup);

                    // Per-cell memo: changing selection repaints ONLY the 2 affected cells,
                    // and switching months updates all 42 fixed cells in place with zero
                    // DOM teardown/remount.
                    let cell_meta = computed(move || {
                        let (date, in_month) = grid.get()[cell_idx];
                        DayCellMeta {
                            date,
                            in_month,
                            is_today: date == today,
                            is_selected: selected_date.get() == Some(date),
                            is_disabled: !is_date_selectable(date, min_date, max_date),
                        }
                    });
                    let cell_is_tab_stop = computed(move || {
                        let meta = cell_meta.get();
                        display_mode.get() == CalendarViewDisplayMode::Month
                            && !meta.is_disabled
                            && meta.date == focused_date.get()
                    });

                    let cell_bg = canvas(move || {
                        let meta = cell_meta.get();
                        paint_day_cell_chrome(
                            meta.is_today,
                            meta.is_selected,
                            meta.is_disabled,
                            cell_hovered.get(),
                            cell_pressed.get(),
                        )
                    })
                    .absolute()
                    .inset(px(0.0))
                    .pointer_events(PointerEvents::None);

                    let day_label = text(move || day_label_str(cell_meta.get().date.day))
                        .text_size(px(TYPE_BODY))
                        .line_height(px(LINE_HEIGHT_BODY))
                        .font_weight(FontWeight::NORMAL)
                        .text_color(move || {
                            let meta = cell_meta.get();
                            if meta.is_disabled {
                                if meta.is_today {
                                    return FluentColors::text_on_accent_disabled();
                                }
                                if meta.is_selected {
                                    return FluentColors::accent_text_disabled();
                                }
                                return FluentColors::text_disabled();
                            }
                            if meta.is_today {
                                return if cell_pressed.get() {
                                    FluentColors::text_on_accent_secondary()
                                } else {
                                    FluentColors::text_on_accent_primary()
                                };
                            }
                            if meta.is_selected {
                                return if cell_pressed.get() {
                                    FluentColors::accent_text_tertiary()
                                } else {
                                    FluentColors::accent_text_primary()
                                };
                            }
                            if !meta.in_month {
                                return if cell_hovered.get() && !cell_pressed.get() {
                                    FluentColors::text_primary()
                                } else {
                                    FluentColors::text_tertiary()
                                };
                            }
                            if cell_pressed.get() {
                                FluentColors::text_secondary()
                            } else {
                                FluentColors::text_primary()
                            }
                        })
                        .pointer_events(PointerEvents::None);

                    let cell_btn = view()
                        .element_ref(&cell_ref)
                        .relative()
                        .role(AccessibilityRole::Button)
                        .label(move || SharedString::from(cell_meta.get().date.format_display()))
                        .disabled(move || cell_meta.get().is_disabled)
                        .accessibility_state(move || {
                            let meta = cell_meta.get();
                            AccessibilityState {
                                selected: meta.is_selected,
                                current: meta.is_today.then_some(AccessibilityCurrent::Date),
                                ..Default::default()
                            }
                        })
                        .focusable(move || cell_is_tab_stop.get())
                        .focus_visible(focus_ring)
                        .w(px(CALENDAR_CELL_SIZE))
                        .h(px(CALENDAR_CELL_SIZE))
                        .rounded(px(RADIUS_CIRCULAR))
                        .items_center()
                        .justify_center()
                        .on_mouse_enter(move |_: &MouseEvent| cell_hovered.set(true))
                        .on_mouse_leave(move |_: &MouseEvent| {
                            cell_hovered.set(false);
                            cell_pressed.set(false);
                        })
                        .on_press_down(move |_: &PressEvent| {
                            if !cell_meta.get_untracked().is_disabled {
                                cell_pressed.set(true);
                            }
                        })
                        .on_press_up(move |_: &PressEvent| cell_pressed.set(false))
                        .on_press(move |_: &PressEvent| {
                            let meta = cell_meta.get_untracked();
                            if !meta.is_disabled {
                                focused_date.set(meta.date);
                                on_pick(meta.date);
                                open.set(false);
                            }
                        })
                        .child(cell_bg)
                        .child(day_label);

                    row_view = row_view.child(cell_btn);
                }

                day_rows = day_rows.child(row_view);
            }

            let month_layer = view()
                .absolute()
                .inset(px(0.0))
                .flex_col()
                .bind_opacity(&month_opacity)
                .bind_scale(&month_scale)
                .pointer_events(move || {
                    if display_mode.get() == CalendarViewDisplayMode::Month {
                        PointerEvents::Auto
                    } else {
                        PointerEvents::None
                    }
                })
                .child(weekday_row)
                .child(day_rows);

            // ── Year View (4×4 Month Picker Grid) ─────────────────────────────────
            let mut year_layer = view()
                .absolute()
                .inset(px(0.0))
                .p(px(CALENDAR_MONTH_YEAR_GRID_PAD))
                .flex_col()
                .bind_opacity(&year_opacity)
                .bind_scale(&year_scale)
                .pointer_events(move || {
                    if display_mode.get() == CalendarViewDisplayMode::Year {
                        PointerEvents::Auto
                    } else {
                        PointerEvents::None
                    }
                })
                .on_wheel(move |ev: &WheelEvent| {
                    let (_, dy) = ev.delta.xy();
                    if dy.is_finite() {
                        if dy < 0.0 {
                            step_active_scope(-1, false);
                        } else if dy > 0.0 {
                            step_active_scope(1, false);
                        }
                    }
                })
                .on_key_down(move |ev: &KeyEvent| {
                    if display_mode.get_untracked() == CalendarViewDisplayMode::Year
                        && is_activate_key(ev)
                    {
                        let target = focused_date.get_untracked();
                        select_month_and_drill_down(target.year, target.month);
                    }
                });

            for row in 0..4 {
                let mut row_view = view().w_full().flex_1().flex_row().items_center();

                for col in 0..4 {
                    let cell_idx = row * 4 + col;
                    let cell_ref = month_cell_refs[cell_idx];
                    let cell_hovered = signal(false);
                    let cell_pressed = signal(false);

                    let cell_meta = computed(move || {
                        let (year, month, in_scope) = months_grid.get()[cell_idx];
                        MonthCellMeta {
                            year,
                            month,
                            in_scope,
                            is_today: year == today.year && month == today.month,
                            is_disabled: !is_month_selectable(year, month, min_date, max_date),
                        }
                    });
                    let cell_is_tab_stop = computed(move || {
                        let meta = cell_meta.get();
                        let focused = focused_date.get();
                        display_mode.get() == CalendarViewDisplayMode::Year
                            && !meta.is_disabled
                            && meta.year == focused.year
                            && meta.month == focused.month
                    });

                    let cell_bg = canvas(move || {
                        let meta = cell_meta.get();
                        paint_month_year_cell_chrome(
                            meta.is_today,
                            meta.is_disabled,
                            cell_hovered.get(),
                            cell_pressed.get(),
                        )
                    })
                    .absolute()
                    .inset(px(0.0))
                    .pointer_events(PointerEvents::None);

                    let month_label = text(move || month_label_str(cell_meta.get().month))
                        .text_size(px(TYPE_BODY))
                        .line_height(px(LINE_HEIGHT_BODY))
                        .font_weight(FontWeight::NORMAL)
                        .text_color(move || {
                            let meta = cell_meta.get();
                            if meta.is_disabled {
                                return if meta.is_today {
                                    FluentColors::text_on_accent_disabled()
                                } else {
                                    FluentColors::text_disabled()
                                };
                            }
                            if meta.is_today {
                                return if cell_pressed.get() {
                                    FluentColors::text_on_accent_secondary()
                                } else {
                                    FluentColors::text_on_accent_primary()
                                };
                            }
                            if !meta.in_scope {
                                return if cell_pressed.get() {
                                    FluentColors::text_tertiary()
                                } else if cell_hovered.get() {
                                    FluentColors::text_primary()
                                } else {
                                    FluentColors::text_secondary()
                                };
                            }
                            if cell_pressed.get() {
                                FluentColors::text_secondary()
                            } else {
                                FluentColors::text_primary()
                            }
                        })
                        .pointer_events(PointerEvents::None);

                    let cell_btn = view()
                        .element_ref(&cell_ref)
                        .relative()
                        .role(AccessibilityRole::Button)
                        .label(move || {
                            let meta = cell_meta.get();
                            SharedString::from(format!("{}年{}月", meta.year, meta.month))
                        })
                        .disabled(move || cell_meta.get().is_disabled)
                        .accessibility_state(move || {
                            let meta = cell_meta.get();
                            AccessibilityState {
                                current: meta.is_today.then_some(AccessibilityCurrent::Date),
                                ..Default::default()
                            }
                        })
                        .focusable(move || cell_is_tab_stop.get())
                        .focus_visible(focus_ring)
                        .w(px(CALENDAR_MONTH_YEAR_CELL_SIZE))
                        .h(px(CALENDAR_MONTH_YEAR_CELL_SIZE))
                        .rounded(px(RADIUS_CIRCULAR))
                        .items_center()
                        .justify_center()
                        .on_mouse_enter(move |_: &MouseEvent| cell_hovered.set(true))
                        .on_mouse_leave(move |_: &MouseEvent| {
                            cell_hovered.set(false);
                            cell_pressed.set(false);
                        })
                        .on_press_down(move |_: &PressEvent| {
                            if !cell_meta.get_untracked().is_disabled {
                                cell_pressed.set(true);
                            }
                        })
                        .on_press_up(move |_: &PressEvent| cell_pressed.set(false))
                        .on_press(move |_: &PressEvent| {
                            let meta = cell_meta.get_untracked();
                            if !meta.is_disabled {
                                select_month_and_drill_down(meta.year, meta.month);
                            }
                        })
                        .child(cell_bg)
                        .child(month_label);

                    row_view = row_view.child(
                        view()
                            .flex_1()
                            .h_full()
                            .items_center()
                            .justify_center()
                            .child(cell_btn),
                    );
                }

                year_layer = year_layer.child(row_view);
            }

            // ── Decade View (4×4 Year Picker Grid) ────────────────────────────────
            let mut decade_layer = view()
                .absolute()
                .inset(px(0.0))
                .p(px(CALENDAR_MONTH_YEAR_GRID_PAD))
                .flex_col()
                .bind_opacity(&decade_opacity)
                .bind_scale(&decade_scale)
                .pointer_events(move || {
                    if display_mode.get() == CalendarViewDisplayMode::Decade {
                        PointerEvents::Auto
                    } else {
                        PointerEvents::None
                    }
                })
                .on_wheel(move |ev: &WheelEvent| {
                    let (_, dy) = ev.delta.xy();
                    if dy.is_finite() {
                        if dy < 0.0 {
                            step_active_scope(-1, false);
                        } else if dy > 0.0 {
                            step_active_scope(1, false);
                        }
                    }
                })
                .on_key_down(move |ev: &KeyEvent| {
                    if display_mode.get_untracked() == CalendarViewDisplayMode::Decade
                        && is_activate_key(ev)
                    {
                        let target = focused_date.get_untracked();
                        select_year_and_drill_down(target.year);
                    }
                });

            for row in 0..4 {
                let mut row_view = view().w_full().flex_1().flex_row().items_center();

                for col in 0..4 {
                    let cell_idx = row * 4 + col;
                    let cell_ref = decade_cell_refs[cell_idx];
                    let cell_hovered = signal(false);
                    let cell_pressed = signal(false);

                    let cell_meta = computed(move || {
                        let (year, in_scope) = years_grid.get()[cell_idx];
                        YearCellMeta {
                            year,
                            in_scope,
                            is_today: year == today.year,
                            is_disabled: !is_year_selectable(year, min_date, max_date),
                        }
                    });
                    let cell_is_tab_stop = computed(move || {
                        let meta = cell_meta.get();
                        display_mode.get() == CalendarViewDisplayMode::Decade
                            && !meta.is_disabled
                            && meta.year == focused_date.get().year
                    });

                    let cell_bg = canvas(move || {
                        let meta = cell_meta.get();
                        paint_month_year_cell_chrome(
                            meta.is_today,
                            meta.is_disabled,
                            cell_hovered.get(),
                            cell_pressed.get(),
                        )
                    })
                    .absolute()
                    .inset(px(0.0))
                    .pointer_events(PointerEvents::None);

                    let year_label =
                        text(move || SharedString::from(cell_meta.get().year.to_string()))
                            .text_size(px(TYPE_BODY))
                            .line_height(px(LINE_HEIGHT_BODY))
                            .font_weight(FontWeight::NORMAL)
                            .text_color(move || {
                                let meta = cell_meta.get();
                                if meta.is_disabled {
                                    return if meta.is_today {
                                        FluentColors::text_on_accent_disabled()
                                    } else {
                                        FluentColors::text_disabled()
                                    };
                                }
                                if meta.is_today {
                                    return if cell_pressed.get() {
                                        FluentColors::text_on_accent_secondary()
                                    } else {
                                        FluentColors::text_on_accent_primary()
                                    };
                                }
                                if !meta.in_scope {
                                    return if cell_pressed.get() {
                                        FluentColors::text_tertiary()
                                    } else if cell_hovered.get() {
                                        FluentColors::text_primary()
                                    } else {
                                        FluentColors::text_secondary()
                                    };
                                }
                                if cell_pressed.get() {
                                    FluentColors::text_secondary()
                                } else {
                                    FluentColors::text_primary()
                                }
                            })
                            .pointer_events(PointerEvents::None);

                    let cell_btn = view()
                        .element_ref(&cell_ref)
                        .relative()
                        .role(AccessibilityRole::Button)
                        .label(move || SharedString::from(format!("{}年", cell_meta.get().year)))
                        .disabled(move || cell_meta.get().is_disabled)
                        .accessibility_state(move || {
                            let meta = cell_meta.get();
                            AccessibilityState {
                                current: meta.is_today.then_some(AccessibilityCurrent::Date),
                                ..Default::default()
                            }
                        })
                        .focusable(move || cell_is_tab_stop.get())
                        .focus_visible(focus_ring)
                        .w(px(CALENDAR_MONTH_YEAR_CELL_SIZE))
                        .h(px(CALENDAR_MONTH_YEAR_CELL_SIZE))
                        .rounded(px(RADIUS_CIRCULAR))
                        .items_center()
                        .justify_center()
                        .on_mouse_enter(move |_: &MouseEvent| cell_hovered.set(true))
                        .on_mouse_leave(move |_: &MouseEvent| {
                            cell_hovered.set(false);
                            cell_pressed.set(false);
                        })
                        .on_press_down(move |_: &PressEvent| {
                            if !cell_meta.get_untracked().is_disabled {
                                cell_pressed.set(true);
                            }
                        })
                        .on_press_up(move |_: &PressEvent| cell_pressed.set(false))
                        .on_press(move |_: &PressEvent| {
                            let meta = cell_meta.get_untracked();
                            if !meta.is_disabled {
                                select_year_and_drill_down(meta.year);
                            }
                        })
                        .child(cell_bg)
                        .child(year_label);

                    row_view = row_view.child(
                        view()
                            .flex_1()
                            .h_full()
                            .items_center()
                            .justify_center()
                            .child(cell_btn),
                    );
                }

                decade_layer = decade_layer.child(row_view);
            }

            let views_stack = view()
                .relative()
                .w_full()
                .h(px(CALENDAR_BODY_HEIGHT))
                .overflow_hidden()
                .child(month_layer)
                .child(year_layer)
                .child(decade_layer);

            // `shadow_bounds_reserve` locks the popup's full `THEME_SHADOW_32` extent into
            // `drawn_area` from Frame 0 so `NshPopup` allocates its final HWND rectangle once
            // on open and never calls `SetWindowPos` mid-animation.
            let shadow_reserve_outset =
                (THEME_SHADOW_32.key_offset_y.abs() + 1.5 * THEME_SHADOW_32.key_blur).ceil() + 2.0;
            let shadow_bounds_reserve = view()
                .absolute()
                .inset(px(-shadow_reserve_outset))
                .pointer_events(PointerEvents::None);

            let surface = view()
                .element_ref(&popup_ref)
                .relative()
                .focusable(true)
                .p(px(STROKE_THIN))
                .rounded(px(OVERLAY_CORNER_RADIUS))
                .style_with(|s| s.shadow(elevation_shadows(THEME_SHADOW_32)))
                .on_key_down(move |ev: &KeyEvent| {
                    if let Some(dir) = parse_mode_switch_key(ev) {
                        let cur_mode = display_mode.get_untracked();
                        let next_mode = if dir > 0 {
                            cur_mode.drill_up()
                        } else {
                            cur_mode.drill_down()
                        };
                        if let Some(next_mode) = next_mode {
                            if dir < 0 {
                                let focused = focused_date.get_untracked();
                                view_month.set(CalendarDate::new(focused.year, focused.month, 1));
                            }
                            transition_display_mode(next_mode, true);
                        }
                        return;
                    }
                    if let Some(nav_key) = parse_calendar_nav_key(ev) {
                        let mode = display_mode.get_untracked();
                        let current = focused_date.get_untracked();
                        let next = match mode {
                            CalendarViewDisplayMode::Month => {
                                apply_calendar_nav_key(current, nav_key, min_date, max_date)
                            }
                            CalendarViewDisplayMode::Year => {
                                apply_year_nav_key(current, nav_key, min_date, max_date)
                            }
                            CalendarViewDisplayMode::Decade => {
                                apply_decade_nav_key(current, nav_key, min_date, max_date)
                            }
                        };
                        focused_date.set(next);
                        let cur_ym = view_month.get_untracked();
                        match mode {
                            CalendarViewDisplayMode::Month => {
                                if cur_ym.year != next.year || cur_ym.month != next.month {
                                    view_month.set(CalendarDate::new(next.year, next.month, 1));
                                }
                            }
                            CalendarViewDisplayMode::Year => {
                                if cur_ym.year != next.year {
                                    view_month.set(CalendarDate::new(next.year, next.month, 1));
                                }
                            }
                            CalendarViewDisplayMode::Decade => {
                                if decade_bounds(cur_ym.year) != decade_bounds(next.year) {
                                    view_month.set(CalendarDate::new(next.year, next.month, 1));
                                }
                            }
                        }
                        focus_active_cell();
                    }
                })
                .child(shadow_bounds_reserve)
                .child(
                    acrylic_in_app_surface(
                        OVERLAY_CORNER_RADIUS,
                        FluentColors::surface_stroke_flyout(),
                    )
                    .role(AccessibilityRole::Dialog)
                    .w(px(CALENDAR_POPUP_WIDTH))
                    .overflow_hidden()
                    .flex_col()
                    .child(header)
                    .child(separator)
                    .child(views_stack),
                );

            overlay()
                .anchor(&trigger_ref)
                .placement(Placement::Bottom)
                .align(Align::Start)
                .offset(px(CALENDAR_POPUP_OFFSET_Y))
                .margin(px(8.0))
                .closing(move || closing.get())
                .bind_opacity(&popup_opacity)
                .bind_translate_y(&popup_ty)
                .pointer_events(move || {
                    if closing.get() {
                        PointerEvents::None
                    } else {
                        PointerEvents::Auto
                    }
                })
                .on_press_outside(move |_: &Point<Points>| {
                    if hovered.get_untracked() {
                        suppress_next_open.replace(true);
                        cancel_suppress_reset_raf();
                        let task = request_animation_frame(move |_| {
                            if !pressed.get_untracked() {
                                suppress_next_open.replace(false);
                            }
                        });
                        suppress_reset_raf.replace(Some(task));
                    }
                    closed_by_outside.replace(true);
                    open.set(false);
                })
                .on_cancel(move || {
                    cancel_suppress_reset_raf();
                    suppress_next_open.replace(false);
                    open.set(false);
                })
                .child(surface)
        },
    );

    view().child(trigger).child(calendar_overlay)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leap_year_rules_match_gregorian_calendar() {
        assert!(CalendarDate::is_leap_year(2000));
        assert!(!CalendarDate::is_leap_year(1900));
        assert!(CalendarDate::is_leap_year(2024));
        assert!(!CalendarDate::is_leap_year(2026));
        assert!(CalendarDate::is_leap_year(2400));
        assert!(!CalendarDate::is_leap_year(2100));

        assert_eq!(CalendarDate::days_in_month(2000, 2), 29);
        assert_eq!(CalendarDate::days_in_month(1900, 2), 28);
        assert_eq!(CalendarDate::days_in_month(2024, 2), 29);
        assert_eq!(CalendarDate::days_in_month(2026, 2), 28);
        assert_eq!(CalendarDate::days_in_month(2026, 4), 30);
        assert_eq!(CalendarDate::days_in_month(2026, 12), 31);
        assert_eq!(CalendarDate::days_in_month(2026, 0), 0);
        assert_eq!(CalendarDate::days_in_month(2026, 13), 0);
    }

    #[test]
    fn constructors_clamping_and_formatting_work() {
        assert_eq!(
            CalendarDate::new(2026, 2, 31),
            CalendarDate {
                year: 2026,
                month: 2,
                day: 28
            }
        );
        assert_eq!(
            CalendarDate::new(2024, 2, 31),
            CalendarDate {
                year: 2024,
                month: 2,
                day: 29
            }
        );
        assert_eq!(CalendarDate::new(2026, 0, 0), CalendarDate::new(2026, 1, 1));
        assert_eq!(
            CalendarDate::new(2026, 99, 99),
            CalendarDate::new(2026, 12, 31)
        );
        assert!(CalendarDate::try_new(2026, 2, 29).is_none());
        assert!(CalendarDate::try_new(2024, 2, 29).is_some());

        let d = CalendarDate::new(2026, 12, 26);
        assert_eq!(d.format_iso(), "2026-12-26");
        assert_eq!(d.format_display(), "2026/12/26");
        let early = CalendarDate::new(2026, 3, 5);
        assert_eq!(early.format_iso(), "2026-03-05");
        assert_eq!(early.format_display(), "2026/03/05");
    }

    #[test]
    fn weekday_computation_matches_known_dates() {
        // 0 = Sunday .. 6 = Saturday
        assert_eq!(CalendarDate::new(1970, 1, 1).weekday(), 4); // Thursday
        assert_eq!(CalendarDate::new(2000, 1, 1).weekday(), 6); // Saturday
        assert_eq!(CalendarDate::new(2024, 2, 29).weekday(), 4); // Thursday
        assert_eq!(CalendarDate::new(2026, 1, 1).weekday(), 4); // Thursday
        assert_eq!(CalendarDate::new(2026, 12, 26).weekday(), 6); // Saturday
        assert_eq!(CalendarDate::new(2026, 12, 27).weekday(), 0); // Sunday
    }

    #[test]
    fn month_navigation_handles_year_boundaries_and_day_clamping() {
        assert_eq!(
            CalendarDate::new(2026, 12, 15).add_months(1),
            CalendarDate::new(2027, 1, 15)
        );
        assert_eq!(
            CalendarDate::new(2026, 1, 15).add_months(-1),
            CalendarDate::new(2025, 12, 15)
        );
        assert_eq!(
            CalendarDate::new(2026, 1, 31).add_months(1),
            CalendarDate::new(2026, 2, 28)
        );
        assert_eq!(
            CalendarDate::new(2024, 1, 31).add_months(1),
            CalendarDate::new(2024, 2, 29)
        );
        assert_eq!(
            CalendarDate::new(2026, 3, 10).add_months(-14),
            CalendarDate::new(2025, 1, 10)
        );
        assert_eq!(
            CalendarDate::new(2026, 3, 10).add_months(24),
            CalendarDate::new(2028, 3, 10)
        );
    }

    #[test]
    fn month_grid_generates_42_contiguous_aligned_cells() {
        // December 2026: Dec 1 is Tuesday (weekday = 2), 31 days -> 2 leading Nov days, 9 trailing Jan days.
        let grid = CalendarDate::month_grid(2026, 12);
        assert_eq!(grid.len(), 42);
        assert_eq!(grid[0], (CalendarDate::new(2026, 11, 29), false));
        assert_eq!(grid[1], (CalendarDate::new(2026, 11, 30), false));
        assert_eq!(grid[2], (CalendarDate::new(2026, 12, 1), true));
        assert_eq!(grid[32], (CalendarDate::new(2026, 12, 31), true));
        assert_eq!(grid[33], (CalendarDate::new(2027, 1, 1), false));
        assert_eq!(grid[41], (CalendarDate::new(2027, 1, 9), false));

        for (i, (date, _)) in grid.iter().enumerate() {
            assert_eq!(date.weekday() as usize, i % 7);
        }

        // February 2026 starts on Sunday (weekday = 0), 28 days -> 0 leading, 14 trailing March days.
        let feb = CalendarDate::month_grid(2026, 2);
        assert_eq!(feb[0], (CalendarDate::new(2026, 2, 1), true));
        assert_eq!(feb[27], (CalendarDate::new(2026, 2, 28), true));
        assert_eq!(feb[28], (CalendarDate::new(2026, 3, 1), false));
        assert_eq!(feb[41], (CalendarDate::new(2026, 3, 14), false));
        for (i, (date, _)) in feb.iter().enumerate() {
            assert_eq!(date.weekday() as usize, i % 7);
        }

        // Bounds check helper
        let min = Some(CalendarDate::new(2026, 12, 10));
        let max = Some(CalendarDate::new(2026, 12, 20));
        assert!(!CalendarDate::new(2026, 12, 9).is_within(min, max));
        assert!(CalendarDate::new(2026, 12, 10).is_within(min, max));
        assert!(CalendarDate::new(2026, 12, 20).is_within(min, max));
        assert!(!CalendarDate::new(2026, 12, 21).is_within(min, max));
    }

    #[test]
    fn calendar_popup_metrics_match_winui3() {
        let popup_height = CALENDAR_HEADER_HEIGHT
            + STROKE_THIN
            + CALENDAR_WEEKDAY_ROW_HEIGHT
            + 6.0 * CALENDAR_CELL_SIZE
            + 5.0 * CALENDAR_ROW_GAP
            + CALENDAR_GRID_PAD_BOTTOM
            + 2.0 * STROKE_THIN;
        assert!(
            (336.0..=340.0).contains(&popup_height),
            "expected CalendarView popup height in 336..=340 DIP, got {popup_height}"
        );
        assert_eq!(CALENDAR_POPUP_OFFSET_Y, 6.0);
        assert_eq!(TODAY_SELECTED_INNER_RING_INSET, 1.5);
        let shadow_reserve_outset =
            (THEME_SHADOW_32.key_offset_y.abs() + 1.5 * THEME_SHADOW_32.key_blur).ceil() + 2.0;
        assert!(shadow_reserve_outset >= 37.0);
    }

    #[test]
    fn year_bounds_and_day_arithmetic_stay_safe() {
        assert_eq!(CalendarDate::new(0, 1, 1), CalendarDate::MIN);
        assert_eq!(CalendarDate::new(-500, 6, 15), CalendarDate::new(1, 6, 15));
        assert_eq!(CalendarDate::new(10_000, 12, 31), CalendarDate::MAX);
        assert_eq!(CalendarDate::new(i32::MAX, 12, 31), CalendarDate::MAX);
        assert_eq!(CalendarDate::new(i32::MIN, 1, 1), CalendarDate::MIN);
        assert!(CalendarDate::try_new(0, 12, 31).is_none());
        assert!(CalendarDate::try_new(10_000, 1, 1).is_none());
        assert_eq!(CalendarDate::try_new(1, 1, 1), Some(CalendarDate::MIN));
        assert_eq!(CalendarDate::try_new(9999, 12, 31), Some(CalendarDate::MAX));

        // `add_months` clamps safely near year 1 and year 9999 and extreme deltas.
        assert_eq!(
            CalendarDate::new(1, 1, 15).add_months(-1),
            CalendarDate::new(1, 1, 15)
        );
        assert_eq!(
            CalendarDate::new(1, 1, 15).add_months(i32::MIN),
            CalendarDate::new(1, 1, 15)
        );
        assert_eq!(
            CalendarDate::new(9999, 12, 15).add_months(1),
            CalendarDate::new(9999, 12, 15)
        );
        assert_eq!(
            CalendarDate::new(9999, 12, 15).add_months(i32::MAX),
            CalendarDate::new(9999, 12, 15)
        );

        // `add_days` round-trips across leap days, year boundaries, and clamps at MIN/MAX.
        assert_eq!(
            CalendarDate::new(2024, 2, 28).add_days(1),
            CalendarDate::new(2024, 2, 29)
        );
        assert_eq!(
            CalendarDate::new(2024, 2, 29).add_days(1),
            CalendarDate::new(2024, 3, 1)
        );
        assert_eq!(
            CalendarDate::new(2026, 12, 31).add_days(1),
            CalendarDate::new(2027, 1, 1)
        );
        assert_eq!(
            CalendarDate::new(2026, 1, 1).add_days(-1),
            CalendarDate::new(2025, 12, 31)
        );
        assert_eq!(CalendarDate::MIN.add_days(-1), CalendarDate::MIN);
        assert_eq!(CalendarDate::MIN.add_days(i32::MIN), CalendarDate::MIN);
        assert_eq!(CalendarDate::MAX.add_days(1), CalendarDate::MAX);
        assert_eq!(CalendarDate::MAX.add_days(i32::MAX), CalendarDate::MAX);

        // Extreme month grids preserve weekday alignment and mark out-of-range neighbors disabled.
        let min_grid = CalendarDate::month_grid(1, 1);
        for (i, (date, _)) in min_grid.iter().enumerate() {
            assert_eq!(date.weekday() as usize, i % 7);
        }
        assert!(!min_grid[0].1);
        assert!(!is_date_selectable(min_grid[0].0, None, None));
        assert_eq!(min_grid[1], (CalendarDate::MIN, true));
        assert!(is_date_selectable(min_grid[1].0, None, None));

        let max_grid = CalendarDate::month_grid(9999, 12);
        for (i, (date, _)) in max_grid.iter().enumerate() {
            assert_eq!(date.weekday() as usize, i % 7);
        }
        assert!(!max_grid[41].1);
        assert!(!is_date_selectable(max_grid[41].0, None, None));
    }

    #[test]
    fn trigger_width_sanitization_rejects_non_finite_and_non_positive() {
        assert_eq!(sanitize_trigger_width(f32::NAN), None);
        assert_eq!(sanitize_trigger_width(f32::INFINITY), None);
        assert_eq!(sanitize_trigger_width(f32::NEG_INFINITY), None);
        assert_eq!(sanitize_trigger_width(0.0), None);
        assert_eq!(sanitize_trigger_width(-160.0), None);
        assert_eq!(sanitize_trigger_width(220.0), Some(220.0));
    }

    #[test]
    fn bounds_clamping_month_stepping_and_initial_anchor_work() {
        let min = Some(CalendarDate::new(2026, 12, 10));
        let max = Some(CalendarDate::new(2027, 1, 20));
        let today = CalendarDate::new(2026, 11, 5);

        // Unselected picker clamps `today` into `[min, max]` so popup opens on a valid month.
        assert_eq!(
            initial_calendar_date(None, today, min, max),
            CalendarDate::new(2026, 12, 10)
        );
        // Selected date initializes view month to that selected date.
        assert_eq!(
            initial_calendar_date(Some(CalendarDate::new(2027, 1, 15)), today, min, max),
            CalendarDate::new(2027, 1, 15)
        );

        // Inverted bounds (`min > max`) never panic.
        assert_eq!(
            clamp_date_to_bounds(today, max, min),
            CalendarDate::new(2026, 11, 5)
        );
        assert!(!is_date_selectable(today, max, min));

        // Month navigation disables stepping past `[min, max]` or year `1..=9999`.
        assert!(!can_step_month(
            CalendarDate::new(2026, 12, 1),
            -1,
            min,
            max
        ));
        assert!(can_step_month(CalendarDate::new(2026, 12, 1), 1, min, max));
        assert!(can_step_month(CalendarDate::new(2027, 1, 1), -1, min, max));
        assert!(!can_step_month(CalendarDate::new(2027, 1, 1), 1, min, max));
        assert!(!can_step_month(CalendarDate::MIN, -1, None, None));
        assert!(!can_step_month(CalendarDate::MAX, 1, None, None));
    }

    #[test]
    fn keyboard_navigation_handles_arrows_paging_home_end_and_bounds() {
        let mut ev = KeyEvent::default();
        ev.key = SharedString::new_static("ArrowLeft");
        assert_eq!(parse_calendar_nav_key(&ev), Some(CalendarNavKey::Left));
        ev.modifiers.ctrl = true;
        assert_eq!(parse_calendar_nav_key(&ev), None);

        let mut pg = KeyEvent::default();
        pg.key = SharedString::new_static("PageUp");
        assert_eq!(
            parse_calendar_nav_key(&pg),
            Some(CalendarNavKey::PageUp { shift: false })
        );
        pg.modifiers.shift = true;
        assert_eq!(
            parse_calendar_nav_key(&pg),
            Some(CalendarNavKey::PageUp { shift: true })
        );

        let mut alt_down = KeyEvent::default();
        alt_down.key = SharedString::new_static("ArrowDown");
        alt_down.modifiers.alt = true;
        assert!(is_alt_down_key(&alt_down));
        alt_down.modifiers.alt = false;
        assert!(!is_alt_down_key(&alt_down));

        let min = Some(CalendarDate::new(2026, 12, 10));
        let max = Some(CalendarDate::new(2027, 1, 20));
        let cur = CalendarDate::new(2026, 12, 12);

        assert_eq!(
            apply_calendar_nav_key(cur, CalendarNavKey::Left, min, max),
            CalendarDate::new(2026, 12, 11)
        );
        assert_eq!(
            apply_calendar_nav_key(cur, CalendarNavKey::Up, min, max),
            CalendarDate::new(2026, 12, 10)
        );
        assert_eq!(
            apply_calendar_nav_key(cur, CalendarNavKey::Down, min, max),
            CalendarDate::new(2026, 12, 19)
        );
        assert_eq!(
            apply_calendar_nav_key(cur, CalendarNavKey::PageDown { shift: false }, min, max),
            CalendarDate::new(2027, 1, 12)
        );
        assert_eq!(
            apply_calendar_nav_key(cur, CalendarNavKey::PageDown { shift: true }, min, max),
            CalendarDate::new(2027, 1, 20)
        );
        assert_eq!(
            apply_calendar_nav_key(cur, CalendarNavKey::Home, min, max),
            CalendarDate::new(2026, 12, 10)
        );
        assert_eq!(
            apply_calendar_nav_key(cur, CalendarNavKey::End, min, max),
            CalendarDate::new(2026, 12, 31)
        );

        for day in 1..=31 {
            assert_eq!(day_label_str(day).as_ref(), day.to_string());
        }
        for month in 1..=12 {
            assert_eq!(month_label_str(month).as_ref(), format!("{month}月"));
        }
    }

    #[test]
    fn display_mode_transitions_and_header_text_match_winui3() {
        assert_eq!(
            CalendarViewDisplayMode::Month.drill_up(),
            Some(CalendarViewDisplayMode::Year)
        );
        assert_eq!(
            CalendarViewDisplayMode::Year.drill_up(),
            Some(CalendarViewDisplayMode::Decade)
        );
        assert_eq!(CalendarViewDisplayMode::Decade.drill_up(), None);

        assert_eq!(
            CalendarViewDisplayMode::Decade.drill_down(),
            Some(CalendarViewDisplayMode::Year)
        );
        assert_eq!(
            CalendarViewDisplayMode::Year.drill_down(),
            Some(CalendarViewDisplayMode::Month)
        );
        assert_eq!(CalendarViewDisplayMode::Month.drill_down(), None);

        assert!(CalendarViewDisplayMode::Month.has_more_views());
        assert!(CalendarViewDisplayMode::Year.has_more_views());
        assert!(!CalendarViewDisplayMode::Decade.has_more_views());

        let dec_2026 = CalendarDate::new(2026, 12, 1);
        assert_eq!(
            calendar_header_text(CalendarViewDisplayMode::Month, dec_2026).as_ref(),
            "2026年12月"
        );
        assert_eq!(
            calendar_header_text(CalendarViewDisplayMode::Year, dec_2026).as_ref(),
            "2026年"
        );
        assert_eq!(
            calendar_header_text(CalendarViewDisplayMode::Decade, dec_2026).as_ref(),
            "2020 - 2029"
        );
        assert_eq!(
            calendar_header_text(CalendarViewDisplayMode::Decade, CalendarDate::new(5, 1, 1))
                .as_ref(),
            "1 - 9"
        );
        assert_eq!(
            calendar_header_text(
                CalendarViewDisplayMode::Decade,
                CalendarDate::new(9995, 1, 1)
            )
            .as_ref(),
            "9990 - 9999"
        );
    }

    #[test]
    fn year_and_decade_grids_match_winui3_4x4_layout_and_bounds() {
        // Year view: 12 in-scope months of 2026 + 4 out-of-scope months (Jan..Apr) of 2027.
        let yg = year_grid(2026);
        assert_eq!(yg.len(), 16);
        for m in 1..=12_u8 {
            assert_eq!(yg[(m - 1) as usize], (2026, m, true));
        }
        assert_eq!(yg[12], (2027, 1, false));
        assert_eq!(yg[13], (2027, 2, false));
        assert_eq!(yg[14], (2027, 3, false));
        assert_eq!(yg[15], (2027, 4, false));

        // Year 9999 trailing 10000-01..04 cells are marked out-of-scope and disabled.
        let yg_max = year_grid(9999);
        assert_eq!(yg_max[11], (9999, 12, true));
        assert!(is_month_selectable(9999, 12, None, None));
        assert_eq!(yg_max[12], (10000, 1, false));
        assert!(!is_month_selectable(10000, 1, None, None));

        // Decade view with default WinUI 3 base year (today=2026 -> 1926):
        // 2020 - 2029 aligns to [2018, 2019, 2020..=2029, 2030..=2033].
        let base = decade_grid_base_year(CalendarDate::new(2026, 12, 26), None);
        assert_eq!(base, 1926);
        let dg = decade_grid(2026, base);
        assert_eq!(dg[0], (2018, false));
        assert_eq!(dg[1], (2019, false));
        assert_eq!(dg[2], (2020, true));
        assert_eq!(dg[8], (2026, true));
        assert_eq!(dg[11], (2029, true));
        assert_eq!(dg[12], (2030, false));
        assert_eq!(dg[15], (2033, false));

        // First decade (1 - 9) starts cleanly at year 1 (never 0 or negative).
        let dg_min = decade_grid(5, base);
        assert_eq!(dg_min[0], (1, true));
        assert_eq!(dg_min[8], (9, true));
        assert_eq!(dg_min[9], (10, false));
        assert_eq!(dg_min[15], (16, false));

        // Last decade (9990 - 9999) marks years >= 10000 out-of-scope and disabled.
        let dg_max = decade_grid(9995, base);
        assert_eq!(dg_max[0], (9990, true));
        assert_eq!(dg_max[9], (9999, true));
        assert!(is_year_selectable(9999, None, None));
        assert_eq!(dg_max[10], (10000, false));
        assert!(!is_year_selectable(10000, None, None));
    }

    #[test]
    fn year_and_decade_stepping_and_selectability_respect_bounds() {
        let min = Some(CalendarDate::new(2022, 4, 10));
        let max = Some(CalendarDate::new(2031, 9, 20));

        // Month selectability
        assert!(!is_month_selectable(2022, 3, min, max));
        assert!(is_month_selectable(2022, 4, min, max));
        assert!(is_month_selectable(2031, 9, min, max));
        assert!(!is_month_selectable(2031, 10, min, max));
        assert!(!is_month_selectable(2026, 6, max, min)); // inverted bounds

        // Year selectability
        assert!(!is_year_selectable(2021, min, max));
        assert!(is_year_selectable(2022, min, max));
        assert!(is_year_selectable(2031, min, max));
        assert!(!is_year_selectable(2032, min, max));
        assert!(!is_year_selectable(2026, max, min)); // inverted bounds

        // Year stepping
        assert!(!can_step_year(2022, -1, min, max));
        assert!(can_step_year(2022, 1, min, max));
        assert!(can_step_year(2031, -1, min, max));
        assert!(!can_step_year(2031, 1, min, max));
        assert!(!can_step_year(1, -1, None, None));
        assert!(!can_step_year(9999, 1, None, None));

        // Decade stepping with partial-decade intersection & 1..9 <-> 10..19 edge case
        assert!(!can_step_decade(2026, -1, min, max)); // 2010..=2019 < 2022
        assert!(can_step_decade(2026, 1, min, max)); // 2030..=2039 intersects 2031
        assert!(can_step_decade(2031, -1, min, max)); // 2020..=2029 intersects 2022
        assert!(!can_step_decade(2031, 1, min, max)); // 2040..=2049 > 2031
        assert!(!can_step_decade(5, -1, None, None));
        assert!(can_step_decade(5, 1, None, None));
        assert_eq!(step_decade_year(5, 1), 14);
        assert_eq!(step_decade_year(10, -1), 1);
        assert_eq!(step_decade_year(15, -1), 6);
        assert_eq!(step_decade_year(2026, 1), 2036);
        assert_eq!(step_decade_year(2026, -1), 2016);
        assert!(!can_step_decade(9995, 1, None, None));
        assert!(can_step_decade(9995, -1, None, None));
        assert_eq!(step_decade_year(9995, -1), 9985);
    }

    #[test]
    fn year_and_decade_keyboard_navigation_and_ctrl_shortcuts_work() {
        let mut ctrl_up = KeyEvent::default();
        ctrl_up.key = SharedString::new_static("ArrowUp");
        ctrl_up.modifiers.ctrl = true;
        assert_eq!(parse_mode_switch_key(&ctrl_up), Some(1));
        ctrl_up.repeat = true;
        assert_eq!(parse_mode_switch_key(&ctrl_up), None);

        let mut ctrl_down = KeyEvent::default();
        ctrl_down.key = SharedString::new_static("ArrowDown");
        ctrl_down.modifiers.ctrl = true;
        assert_eq!(parse_mode_switch_key(&ctrl_down), Some(-1));
        ctrl_down.modifiers.shift = true;
        assert_eq!(parse_mode_switch_key(&ctrl_down), None);

        let min = Some(CalendarDate::new(2021, 3, 10));
        let max = Some(CalendarDate::new(2028, 10, 20));
        let cur = CalendarDate::new(2026, 6, 15);

        // Year mode 4-column grid navigation
        assert_eq!(
            apply_year_nav_key(cur, CalendarNavKey::Left, min, max),
            CalendarDate::new(2026, 5, 15)
        );
        assert_eq!(
            apply_year_nav_key(cur, CalendarNavKey::Right, min, max),
            CalendarDate::new(2026, 7, 15)
        );
        assert_eq!(
            apply_year_nav_key(cur, CalendarNavKey::Up, min, max),
            CalendarDate::new(2026, 2, 15)
        );
        assert_eq!(
            apply_year_nav_key(cur, CalendarNavKey::Down, min, max),
            CalendarDate::new(2026, 10, 15)
        );
        assert_eq!(
            apply_year_nav_key(cur, CalendarNavKey::Home, min, max),
            CalendarDate::new(2026, 1, 15)
        );
        assert_eq!(
            apply_year_nav_key(cur, CalendarNavKey::End, min, max),
            CalendarDate::new(2026, 12, 15)
        );
        assert_eq!(
            apply_year_nav_key(cur, CalendarNavKey::PageUp { shift: false }, min, max),
            CalendarDate::new(2025, 6, 15)
        );
        assert_eq!(
            apply_year_nav_key(cur, CalendarNavKey::PageDown { shift: false }, min, max),
            CalendarDate::new(2027, 6, 15)
        );

        // Decade mode 4-column grid navigation
        assert_eq!(
            apply_decade_nav_key(cur, CalendarNavKey::Left, min, max),
            CalendarDate::new(2025, 6, 15)
        );
        assert_eq!(
            apply_decade_nav_key(cur, CalendarNavKey::Right, min, max),
            CalendarDate::new(2027, 6, 15)
        );
        assert_eq!(
            apply_decade_nav_key(cur, CalendarNavKey::Up, min, max),
            CalendarDate::new(2022, 6, 15)
        );
        assert_eq!(
            apply_decade_nav_key(cur, CalendarNavKey::Down, min, max),
            CalendarDate::new(2028, 10, 20) // clamped to max
        );
        assert_eq!(
            apply_decade_nav_key(cur, CalendarNavKey::Home, min, max),
            CalendarDate::new(2021, 3, 10) // 2020 clamped to min
        );
        assert_eq!(
            apply_decade_nav_key(cur, CalendarNavKey::End, min, max),
            CalendarDate::new(2028, 10, 20) // 2029 clamped to max
        );
        assert_eq!(
            apply_decade_nav_key(cur, CalendarNavKey::PageUp { shift: false }, min, max),
            CalendarDate::new(2021, 3, 10)
        );
        assert_eq!(
            apply_decade_nav_key(cur, CalendarNavKey::PageDown { shift: false }, min, max),
            CalendarDate::new(2028, 10, 20)
        );
    }
}
