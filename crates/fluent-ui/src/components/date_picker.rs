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
//!   - `44px` header row with `YYYY年M月` (`BodyStrong` Medium) and `32×32` subtle prev/next
//!     month buttons (`CaretUpSolid8` / `CaretDownSolid8`, `TextFillColorPrimary` foreground).
//!   - `1px` `DividerStrokeColorDefault` separator.
//!   - 7-column weekday header (`日 一 二 三 四 五 六`, `12px` Regular `TextFillColorPrimary`).
//!   - 6×7 (`42`-cell) grid of `40×40` circular day cells (`2px` column gap, `3px` row gap):
//!     solid accent today circle, crisp `1px` outer accent ring on selected day, tight inner
//!     white ring when selected equals today, out-of-month `TextFillColorTertiary`, and
//!     out-of-bounds `TextFillColorDisabled`.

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
        FAST_OUT_SLOW_IN, FluentColors, FluentElevation, LINE_HEIGHT_BODY, LINE_HEIGHT_CAPTION,
        OVERLAY_CORNER_RADIUS, RADIUS_CIRCULAR, STROKE_THIN, TYPE_BODY, TYPE_BODY_STRONG,
        TYPE_CAPTION, bezier_easing, elevation::THEME_SHADOW_32,
    },
};
use nsh_core::{
    AccessibilityRole, AccessibilityState, KeyEvent, MouseEvent, PressEvent, WheelEvent,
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
const CALENDAR_NAV_BTN_SIZE: f32 = 32.0;
const CALENDAR_NAV_CARET_SIZE: f32 = 8.0;
const CALENDAR_CELL_SIZE: f32 = 40.0;
const CALENDAR_GRID_GAP: f32 = 2.0;
const CALENDAR_ROW_GAP: f32 = 3.0;
/// `(300 - (7 * 40 + 6 * 2)) / 2 = 4px` exact horizontal padding inside the 300px popup.
const CALENDAR_GRID_PAD_X: f32 = 4.0;
const CALENDAR_GRID_PAD_BOTTOM: f32 = 6.0;
const CALENDAR_WEEKDAY_ROW_HEIGHT: f32 = 32.0;
const CALENDAR_POPUP_OFFSET_Y: f32 = 6.0;
const TODAY_SELECTED_INNER_RING_INSET: f32 = 1.5;
const POPUP_ENTER_OFFSET_Y: f32 = -6.0;

const WEEKDAY_LABELS: [&str; 7] = ["日", "一", "二", "三", "四", "五", "六"];

/// Pure-Rust proleptic Gregorian civil calendar date (`year`, `month` `1..=12`, `day` `1..=31`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct CalendarDate {
    pub year: i32,
    pub month: u8,
    pub day: u8,
}

impl CalendarDate {
    /// Constructs a valid [`CalendarDate`], clamping `month` into `1..=12` and `day` into
    /// `1..=days_in_month(year, month)`.
    pub const fn new(year: i32, month: u8, day: u8) -> Self {
        let m = if month < 1 {
            1
        } else if month > 12 {
            12
        } else {
            month
        };
        let max_d = Self::days_in_month(year, m);
        let d = if day < 1 {
            1
        } else if day > max_d {
            max_d
        } else {
            day
        };
        Self {
            year,
            month: m,
            day: d,
        }
    }

    /// Checked constructor returning `None` if `month` is outside `1..=12` or `day` is outside
    /// `1..=days_in_month(year, month)`.
    pub const fn try_new(year: i32, month: u8, day: u8) -> Option<Self> {
        if month < 1 || month > 12 {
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
    /// clamping `day` to the target month's length (e.g. `2026-01-31 + 1 month -> 2026-02-28`).
    pub const fn add_months(self, delta_months: i32) -> Self {
        let total = (self.year as i64) * 12 + (self.month as i64 - 1) + (delta_months as i64);
        let new_year = total.div_euclid(12) as i32;
        let new_month = (total.rem_euclid(12) + 1) as u8;
        let max_d = Self::days_in_month(new_year, new_month);
        let new_day = if self.day > max_d { max_d } else { self.day };
        Self {
            year: new_year,
            month: new_month,
            day: new_day,
        }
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
    pub const fn month_grid(year: i32, month: u8) -> [(Self, bool); 42] {
        let first = Self::new(year, month, 1);
        let lead = first.weekday() as usize;
        let prev = first.add_months(-1);
        let prev_days = Self::days_in_month(prev.year, prev.month);
        let cur_days = Self::days_in_month(first.year, first.month) as usize;
        let next = first.add_months(1);

        let placeholder = (first, false);
        let mut cells = [placeholder; 42];
        let mut idx = 0;

        while idx < 42 {
            if idx < lead {
                let d = prev_days - (lead - 1 - idx) as u8;
                cells[idx] = (
                    Self {
                        year: prev.year,
                        month: prev.month,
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
                        year: next.year,
                        month: next.month,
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

/// Subtle `32×32` navigation button (`CaretUpSolid8` / `CaretDownSolid8`) in the `CalendarView`
/// header row.
fn calendar_nav_button(
    glyph: SegoeGlyph,
    a11y_label: &'static str,
    on_click: impl Fn() + 'static,
) -> impl IntoElement {
    let (x1, y1, x2, y2) = FAST_OUT_SLOW_IN;
    let hovered = signal(false);
    let pressed = signal(false);
    let on_click = Rc::new(on_click);
    let on_click_key = Rc::clone(&on_click);

    let icon = canvas(move || {
        let color = if pressed.get() {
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
        .focusable(true)
        .w(px(CALENDAR_NAV_BTN_SIZE))
        .h(px(CALENDAR_NAV_BTN_SIZE))
        .rounded(px(CONTROL_CORNER_RADIUS))
        .flex_shrink(0.0)
        .items_center()
        .justify_center()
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
        .focus_visible(focus_ring)
        .on_mouse_enter(move |_: &MouseEvent| hovered.set(true))
        .on_mouse_leave(move |_: &MouseEvent| {
            hovered.set(false);
            pressed.set(false);
        })
        .on_press_down(move |_: &PressEvent| pressed.set(true))
        .on_press_up(move |_: &PressEvent| pressed.set(false))
        .on_press(move |_: &PressEvent| on_click())
        .on_key_down(move |ev: &KeyEvent| {
            if is_activate_key(ev) {
                on_click_key();
            }
        })
        .child(icon)
}

/// Paints the circular WinUI 3 `CalendarViewDayItem` chrome (`40×40`) in a single Direct2D pass:
/// - Today: solid `AccentFillColorDefault` circle (`Secondary` hover, `Tertiary` press).
/// - Today + Selected: solid accent circle + crisp `1px` inner `TextOnAccentFillColorPrimary` ring.
/// - Selected (not today): hover/press subtle fill + crisp `1px` outer `AccentFillColorDefault` ring.
/// - Normal: transparent rest, `SubtleFillColorSecondary` hover, `SubtleFillColorTertiary` press.
fn paint_day_cell_chrome(
    is_today: bool,
    is_selected: bool,
    is_disabled: bool,
    hovered: bool,
    pressed: bool,
) -> Painter {
    if is_disabled {
        return Painter::new();
    }

    let center = CALENDAR_CELL_SIZE * 0.5;
    let outer_r = center - 0.5;
    let mut p = Painter::new();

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

    let open = signal(false);
    let mounted = signal(false);
    let closing = signal(false);
    let generation = stored(0_u64);
    let hovered = signal(false);
    let pressed = signal(false);
    let suppress_next_open = stored(false);
    let closed_by_outside = stored(false);
    let box_size = signal((
        if width > 0.0 {
            width
        } else {
            DEFAULT_TRIGGER_MIN_WIDTH
        },
        CONTROL_HEIGHT,
    ));

    let initial_anchor = untracked(|| value_fn()).unwrap_or(today);
    let view_month = signal(CalendarDate::new(
        initial_anchor.year,
        initial_anchor.month,
        1,
    ));

    let trigger_ref = element_ref();
    let popup_ref = element_ref();

    let popup_opacity = animated_value(0.0_f32);
    let popup_ty = animated_value(0.0_f32);

    let bg_anim = animated_value(1.0_f32);
    let bg_paint = bg_anim.interpolate_colors(
        &[0.0, 1.0, 2.0],
        &[
            FluentColors::control_tertiary(),
            FluentColors::control_default(),
            FluentColors::control_secondary(),
        ],
    );
    let last_bg_target = Cell::new(1.0_f32);
    effect(move || {
        let target = if pressed.get() {
            0.0
        } else if hovered.get() {
            2.0
        } else {
            1.0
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

    // Manage popup mount/open/close animation lifecycle and focus restoration.
    effect(move || {
        if open.get() {
            let g = generation.get().wrapping_add(1);
            generation.replace(g);
            closed_by_outside.replace(false);
            let was_open = mounted.get_untracked() && !closing.get_untracked();
            mounted.set(true);
            closing.set(false);
            if !was_open {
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
                request_animation_frame(move |_| {
                    if open.get_untracked() {
                        popup_ref.focus();
                    }
                });
            }
        } else if mounted.get_untracked() && !closing.get_untracked() {
            if !closed_by_outside.replace(false) {
                trigger_ref.focus_back(popup_ref);
            }
            let g = generation.get().wrapping_add(1);
            generation.replace(g);
            if reduce_motion() {
                mounted.set(false);
                closing.set(false);
            } else {
                closing.set(true);
                popup_opacity.stop();
                let fade_end = popup_opacity.timing(0.0, DURATION_FASTER_MS, Easing::Linear);
                spawn(async move {
                    let _ = fade_end.await;
                    if generation.get() == g {
                        mounted.set(false);
                        closing.set(false);
                    }
                });
            }
        }
    });

    let toggle_open: Rc<dyn Fn()> = {
        let value_fn = Rc::clone(&value_fn);
        Rc::new(move || {
            let next = !open.get_untracked();
            if next {
                let anchor = untracked(|| value_fn()).unwrap_or(today);
                view_month.set(CalendarDate::new(anchor.year, anchor.month, 1));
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
            suppress_next_open.replace(false);
        })
        .on_press_down(move |_: &PressEvent| pressed.set(true))
        .on_press_up(move |_: &PressEvent| pressed.set(false))
        .on_press(move |_: &PressEvent| {
            if suppress_next_open.replace(false) {
                return;
            }
            toggle_press();
        })
        .on_key_down(move |ev: &KeyEvent| {
            if is_activate_key(ev) {
                suppress_next_open.replace(false);
                toggle_key();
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
        .child(trigger_chrome)
        .child(trigger_text)
        .child(calendar_glyph);

    trigger = if width > 0.0 {
        trigger.w(px(width))
    } else {
        trigger.min_w(px(DEFAULT_TRIGGER_MIN_WIDTH))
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

            let header = view()
                .w_full()
                .h(px(CALENDAR_HEADER_HEIGHT))
                .pl(px(CONTROL_PAD_X))
                .pr(px(CALENDAR_GRID_PAD_X))
                .flex_row()
                .items_center()
                .justify_between()
                .child(
                    text(move || {
                        let ym = view_month.get();
                        SharedString::from(format!("{}年{}月", ym.year, ym.month))
                    })
                    .text_size(px(TYPE_BODY_STRONG))
                    .line_height(px(LINE_HEIGHT_BODY))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(FluentColors::text_primary()),
                )
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .gap(px(CALENDAR_GRID_PAD_X))
                        .child(calendar_nav_button(
                            SegoeGlyph::CaretUpSolid8,
                            "Previous month",
                            move || view_month.set(view_month.get_untracked().add_months(-1)),
                        ))
                        .child(calendar_nav_button(
                            SegoeGlyph::CaretDownSolid8,
                            "Next month",
                            move || view_month.set(view_month.get_untracked().add_months(1)),
                        )),
                );

            let separator = view()
                .w_full()
                .h(px(STROKE_THIN))
                .bg(FluentColors::divider_stroke());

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

            let mut day_rows = view()
                .w_full()
                .px(px(CALENDAR_GRID_PAD_X))
                .pb(px(CALENDAR_GRID_PAD_BOTTOM))
                .flex_col()
                .gap(px(CALENDAR_ROW_GAP))
                .on_wheel(move |ev: &WheelEvent| {
                    let (_, dy) = ev.delta.xy();
                    if dy < 0.0 {
                        view_month.set(view_month.get_untracked().add_months(-1));
                    } else if dy > 0.0 {
                        view_month.set(view_month.get_untracked().add_months(1));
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
                    let cell_hovered = signal(false);
                    let cell_pressed = signal(false);
                    let val_chrome = Rc::clone(&value_for_popup);
                    let val_text = Rc::clone(&value_for_popup);
                    let on_pick = Rc::clone(&on_change_for_popup);

                    let cell_bg = canvas(move || {
                        let (cell_date, _) = grid.get()[cell_idx];
                        let is_today = cell_date == today;
                        let is_selected = val_chrome() == Some(cell_date);
                        let is_disabled = !cell_date.is_within(min_date, max_date);
                        paint_day_cell_chrome(
                            is_today,
                            is_selected,
                            is_disabled,
                            cell_hovered.get(),
                            cell_pressed.get(),
                        )
                    })
                    .absolute()
                    .inset(px(0.0))
                    .pointer_events(PointerEvents::None);

                    let day_label = text(move || {
                        let (cell_date, _) = grid.get()[cell_idx];
                        SharedString::from(cell_date.day.to_string())
                    })
                    .text_size(px(TYPE_BODY))
                    .line_height(px(LINE_HEIGHT_BODY))
                    .font_weight(FontWeight::NORMAL)
                    .text_color(move || {
                        let (cell_date, in_month) = grid.get()[cell_idx];
                        if !cell_date.is_within(min_date, max_date) {
                            return FluentColors::text_disabled();
                        }
                        if cell_date == today {
                            return FluentColors::text_on_accent_primary();
                        }
                        if val_text() == Some(cell_date) {
                            return FluentColors::accent_text_primary();
                        }
                        if !in_month {
                            return FluentColors::text_tertiary();
                        }
                        if cell_pressed.get() {
                            FluentColors::text_secondary()
                        } else {
                            FluentColors::text_primary()
                        }
                    })
                    .pointer_events(PointerEvents::None);

                    let cell_btn = view()
                        .relative()
                        .role(AccessibilityRole::Button)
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
                            let (cell_date, _) = grid.get_untracked()[cell_idx];
                            if cell_date.is_within(min_date, max_date) {
                                cell_pressed.set(true);
                            }
                        })
                        .on_press_up(move |_: &PressEvent| cell_pressed.set(false))
                        .on_press(move |_: &PressEvent| {
                            let (cell_date, _) = grid.get_untracked()[cell_idx];
                            if cell_date.is_within(min_date, max_date) {
                                on_pick(cell_date);
                                open.set(false);
                            }
                        })
                        .child(cell_bg)
                        .child(day_label);

                    row_view = row_view.child(cell_btn);
                }

                day_rows = day_rows.child(row_view);
            }

            let surface = view()
                .element_ref(&popup_ref)
                .focusable(true)
                .p(px(STROKE_THIN))
                .rounded(px(OVERLAY_CORNER_RADIUS))
                .style_with(|s| s.shadow(elevation_shadows(THEME_SHADOW_32)))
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
                    .child(weekday_row)
                    .child(day_rows),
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
                .style_with(move |s| {
                    if closing.get() {
                        s.pointer_events(PointerEvents::None)
                    } else {
                        s.pointer_events(PointerEvents::Auto)
                    }
                })
                .on_press_outside(move |_: &Point<Points>| {
                    if hovered.get_untracked() {
                        suppress_next_open.replace(true);
                    }
                    closed_by_outside.replace(true);
                    open.set(false);
                })
                .on_cancel(move || {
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
    }
}
