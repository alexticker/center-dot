//! Official Microsoft WinUI 3 `TimePicker` and anchored `TimePickerFlyout`
//! (`TimePicker_themeresources.xaml` & `DateTimePickerFlyout_themeresources.xaml`).
//!
//! Fidelity guarantees:
//! - Pure-Rust [`ClockTime`] (`hour: 0..=23`, `minute: 0..=59`) with 12h/24h conversion
//!   (`00:00` = `12:00 AM`, `12:00` = `12:00 PM`), display formatting, and `minute_increment`
//!   rounding & looping stepping.
//! - Trigger (`TimePicker`): `MinHeight = 32px`, `MinWidth = 242px` (`TimePickerThemeMinWidth`),
//!   `ControlCornerRadius = 4px`, `BackgroundSizing="InnerBorderEdge"` with `83ms`
//!   `ControlFastOutSlowIn` fill transitions (`ControlFillColorDefault`/`Secondary`/`Tertiary`) +
//!   `ControlElevationBorderBrush` directional bevel, segmented horizontal cells separated by
//!   full-height `1px` `ControlStrokeColorDefault` vertical dividers:
//!   - [`ClockFormat::Hour24`]: `[ h | MM ]` (2 equal cells, no leading zero on hours).
//!   - [`ClockFormat::Hour12`]: `[ 上午/下午 | h | MM ]` (3 equal cells, zh-CN period-first order).
//! - Popup (`TimePickerFlyout`): `OverlayCornerRadius = 8px`, `242px` width, cross-HWND
//!   `WindowsBackdrop` In-App Acrylic (`acrylic_in_app_surface`) + `1px`
//!   `SurfaceStrokeColorFlyoutBrush` outline + `32dp` elevation shadow ([`THEME_SHADOW_32`]),
//!   `on_press_outside` & `Esc` cancel:
//!   - `280px` column picker body (7 visible `40px` rows) with centered `40px`
//!     `AccentFillColorDefault` selection highlight band spanning across the columns, hover-only
//!     `CaretUpSolid8`/`CaretDownSolid8` step buttons, continuous looping hour/minute columns,
//!     click-to-center rows, and mouse-wheel stepping per column.
//!   - `1px` `DividerStrokeColorDefault` separator.
//!   - `40px` 50/50 bottom action bar: left `16px` `✓` ([`SegoeGlyph::CheckMark`]) commits
//!     `on_change(draft)` and right `16px` `×` ([`SegoeGlyph::ChromeClose`]) cancels and discards
//!     draft.

use crate::{
    primitives::{
        segoe_glyphs::{SegoeGlyph, paint_segoe_glyph},
        surface::{
            acrylic_in_app_surface, control_elevation_gradient, focus_ring,
            paint_inner_border_edge_chrome,
        },
    },
    tokens::{
        CONTROL_CORNER_RADIUS, CONTROL_HEIGHT, DURATION_FAST_MS, DURATION_FASTER_MS,
        FAST_OUT_SLOW_IN, FluentColors, FluentElevation, LINE_HEIGHT_BODY, OVERLAY_CORNER_RADIUS,
        STROKE_THIN, TYPE_BODY, bezier_easing, elevation::THEME_SHADOW_32,
    },
};
use nsh_core::{
    AccessibilityRole, AccessibilityState, KeyEvent, MouseEvent, PressEvent, WheelEvent,
    animation::Easing,
    element::{AdaptiveColor, FontWeight, Painter, canvas, color as resolve_color, dark, spawn},
    geometry::{Bounds, Point, Points, px},
    prelude::*,
};
use std::{cell::Cell, rc::Rc};

const TIME_PICKER_MIN_WIDTH: f32 = 242.0;
const VISIBLE_ROWS: usize = 7;
const CENTER_ROW_SLOT: usize = VISIBLE_ROWS / 2; // 3
const ROW_HEIGHT: f32 = 40.0;
const FLYOUT_BODY_HEIGHT: f32 = ROW_HEIGHT * VISIBLE_ROWS as f32; // 280px
const HIGHLIGHT_BAND_HEIGHT: f32 = ROW_HEIGHT; // 40px
const HIGHLIGHT_BAND_TOP: f32 = ROW_HEIGHT * CENTER_ROW_SLOT as f32; // 120px
const STEP_BTN_HEIGHT: f32 = 28.0;
const STEP_CARET_SIZE: f32 = 8.0;
const ACTION_BAR_HEIGHT: f32 = 40.0;
const ACCEPT_GLYPH_SIZE: f32 = 16.0;
const CANCEL_GLYPH_SIZE: f32 = 16.0;
const POPUP_ENTER_OFFSET_Y: f32 = -6.0;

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

    /// Rounds `minute` (clamped to `0..=59`) to the nearest valid stop for `minute_increment`.
    pub fn snap_minute(minute: u8, increment: u8) -> u8 {
        let clamped = minute.min(59);
        let stops = Self::minute_stops(increment);
        let mut best = stops[0];
        let mut best_dist = clamped.abs_diff(best);
        for &stop in &stops[1..] {
            let dist = clamped.abs_diff(stop);
            if dist < best_dist {
                best = stop;
                best_dist = dist;
            }
        }
        best
    }

    /// Returns a copy of `self` with `minute` snapped to the nearest `minute_increment` stop.
    #[inline]
    pub fn snapped(self, increment: u8) -> Self {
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
                let next_h = (self.hour as i32 + delta).rem_euclid(24) as u8;
                Self {
                    hour: next_h,
                    minute: self.minute,
                }
            }
            ClockFormat::Hour12 => {
                let (h12, is_pm) = self.hour_12();
                // Map 1..=12 -> 0..=11, step modulo 12, map back to 1..=12.
                let idx = ((h12 as i32 - 1) + delta).rem_euclid(12) as u8;
                Self::from_12h(idx + 1, is_pm, self.minute)
            }
        }
    }

    /// Steps the minute field by `delta` valid stops for `minute_increment` (wrapping around).
    pub fn step_minute(self, increment: u8, delta: i32) -> Self {
        let stops = Self::minute_stops(increment);
        let snapped = Self::snap_minute(self.minute, increment);
        let pos = stops.iter().position(|&m| m == snapped).unwrap_or(0) as i32;
        let next_pos = (pos + delta).rem_euclid(stops.len() as i32) as usize;
        Self {
            hour: self.hour,
            minute: stops[next_pos],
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

#[inline]
fn is_activate_key(ev: &KeyEvent) -> bool {
    !ev.repeat
        && !ev.modifiers.ctrl
        && !ev.modifiers.alt
        && !ev.modifiers.cmd
        && (ev.key.as_ref() == "Enter" || ev.key.as_ref() == " " || ev.code.as_ref() == "Space")
}

/// Formats an hour for WinUI 3 trigger/flyout display without a leading zero (`"9"`, `"2"`).
#[inline]
fn format_hour_display(hour: u8) -> SharedString {
    SharedString::from(hour.to_string())
}

/// Computes the 7-slot `(offset -3..=+3)` item indices around `current_idx` for a column of
/// `len` items (`looping == true` wraps seamlessly modulo `len` whenever `len > 1`;
/// `looping == false` leaves out-of-range slots empty so non-looping columns like AM/PM never
/// duplicate items).
fn visible_column_slots(
    len: usize,
    current_idx: usize,
    looping: bool,
) -> [Option<usize>; VISIBLE_ROWS] {
    if len == 0 {
        return [None; VISIBLE_ROWS];
    }
    let cur = current_idx.min(len - 1) as i32;
    let half = CENTER_ROW_SLOT as i32;
    let mut out = [None; VISIBLE_ROWS];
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

/// Renders a single looping/steppable picker column (`h(280px)`) with 7 stacked `40px` rows,
/// hover-only top/bottom `CaretUpSolid8`/`CaretDownSolid8` step button overlays, click-to-center
/// row selection, and mouse-wheel stepping.
fn picker_column(
    items: Rc<Vec<SharedString>>,
    looping: bool,
    current_index: impl Fn() -> usize + 'static,
    on_select_index: impl Fn(usize) + 'static,
    up_label: &'static str,
    down_label: &'static str,
) -> impl IntoElement {
    let (x1, y1, x2, y2) = FAST_OUT_SLOW_IN;
    let len = items.len();
    let current_index: Rc<dyn Fn() -> usize> = Rc::new(current_index);
    let on_select_index: Rc<dyn Fn(usize)> = Rc::new(on_select_index);
    let col_hovered = signal(false);

    let step: Rc<dyn Fn(i32)> = {
        let current_index = Rc::clone(&current_index);
        let on_select_index = Rc::clone(&on_select_index);
        Rc::new(move |delta: i32| {
            if len == 0 {
                return;
            }
            let cur = current_index().min(len - 1) as i32;
            let next = if looping {
                (cur + delta).rem_euclid(len as i32) as usize
            } else {
                (cur + delta).clamp(0, (len - 1) as i32) as usize
            };
            on_select_index(next);
        })
    };

    let make_step_btn = |glyph: SegoeGlyph, delta: i32, is_top: bool, a11y: &'static str| {
        let hovered = signal(false);
        let pressed = signal(false);
        let step_btn = Rc::clone(&step);
        let cur_for_vis = Rc::clone(&current_index);
        let can_step = move || {
            if len <= 1 {
                return false;
            }
            if looping {
                return true;
            }
            let cur = cur_for_vis().min(len - 1);
            if delta < 0 { cur > 0 } else { cur + 1 < len }
        };
        let can_step_op = can_step.clone();
        let can_step_pe = can_step;

        let caret = canvas(move || {
            let color = if pressed.get() {
                FluentColors::text_secondary()
            } else {
                FluentColors::text_primary()
            };
            paint_segoe_glyph(glyph, STEP_CARET_SIZE, resolve_color(color))
        })
        .size(px(STEP_CARET_SIZE))
        .pointer_events(PointerEvents::None);

        let mut btn = view()
            .absolute()
            .left(px(0.0))
            .right(px(0.0))
            .role(AccessibilityRole::Button)
            .label(a11y)
            .h(px(STEP_BTN_HEIGHT))
            .px(px(4.0))
            .py(px(2.0))
            .bg(FluentColors::acrylic_in_app_default())
            .items_center()
            .justify_center()
            .opacity(move || {
                if col_hovered.get() && can_step_op() {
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
                if col_hovered.get() && can_step_pe() {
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
            .on_press(move |_: &PressEvent| step_btn(delta))
            .child(
                view()
                    .w_full()
                    .h_full()
                    .rounded(px(CONTROL_CORNER_RADIUS))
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
    let mut col = view()
        .relative()
        .flex_1()
        .h(px(FLYOUT_BODY_HEIGHT))
        .flex_col()
        .items_stretch()
        .on_mouse_enter(move |_: &MouseEvent| col_hovered.set(true))
        .on_mouse_leave(move |_: &MouseEvent| col_hovered.set(false))
        .on_wheel(move |ev: &WheelEvent| {
            let (_, dy) = ev.delta.xy();
            if dy < 0.0 {
                step_wheel(-1);
            } else if dy > 0.0 {
                step_wheel(1);
            }
        });

    for slot in 0..VISIBLE_ROWS {
        let is_center = slot == CENTER_ROW_SLOT;
        let row_hovered = signal(false);
        let row_pressed = signal(false);
        let items_label = Rc::clone(&items);
        let cur_for_text = Rc::clone(&current_index);
        let cur_for_down = Rc::clone(&current_index);
        let cur_for_press = Rc::clone(&current_index);
        let cur_for_bg = Rc::clone(&current_index);
        let select_for_press = Rc::clone(&on_select_index);

        let row_text = text(move || {
            let slots = visible_column_slots(len, cur_for_text(), looping);
            match slots[slot].and_then(|idx| items_label.get(idx)) {
                Some(s) => s.clone(),
                None => SharedString::from(""),
            }
        })
        .text_size(px(TYPE_BODY))
        .line_height(px(LINE_HEIGHT_BODY))
        .font_weight(if is_center {
            FontWeight::MEDIUM
        } else {
            FontWeight::NORMAL
        })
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
            .w_full()
            .h(px(ROW_HEIGHT))
            .px(px(4.0))
            .py(px(1.0))
            .items_center()
            .justify_center()
            .on_mouse_enter(move |_: &MouseEvent| row_hovered.set(true))
            .on_mouse_leave(move |_: &MouseEvent| {
                row_hovered.set(false);
                row_pressed.set(false);
            })
            .on_press_down(move |_: &PressEvent| {
                if !is_center {
                    let slots = visible_column_slots(len, cur_for_down(), looping);
                    if slots[slot].is_some() {
                        row_pressed.set(true);
                    }
                }
            })
            .on_press_up(move |_: &PressEvent| row_pressed.set(false))
            .on_press(move |_: &PressEvent| {
                if !is_center {
                    let slots = visible_column_slots(len, cur_for_press(), looping);
                    if let Some(target_idx) = slots[slot] {
                        select_for_press(target_idx);
                    }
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
                        let slots = visible_column_slots(len, cur_for_bg(), looping);
                        if slots[slot].is_none() {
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

        col = col.child(row_inner);
    }

    col.child(make_step_btn(SegoeGlyph::CaretUpSolid8, -1, true, up_label))
        .child(make_step_btn(
            SegoeGlyph::CaretDownSolid8,
            1,
            false,
            down_label,
        ))
}

/// Action button (`✓` accept or `×` cancel) in the `40px` 50/50 bottom bar of `TimePickerFlyout`.
fn flyout_action_button(
    glyph: SegoeGlyph,
    glyph_size: f32,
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
        paint_segoe_glyph(glyph, glyph_size, resolve_color(color))
    })
    .size(px(glyph_size))
    .pointer_events(PointerEvents::None);

    view()
        .flex_1()
        .h_full()
        .p(px(4.0))
        .role(AccessibilityRole::Button)
        .label(a11y_label)
        .focusable(true)
        .items_center()
        .justify_center()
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
        .child(
            view()
                .w_full()
                .h_full()
                .rounded(px(CONTROL_CORNER_RADIUS))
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
    let minute_stops = Rc::new(ClockTime::minute_stops(inc));

    let open = signal(false);
    let mounted = signal(false);
    let closing = signal(false);
    let generation = stored(0_u64);
    let hovered = signal(false);
    let pressed = signal(false);
    let suppress_next_open = stored(false);
    let closed_by_outside = stored(false);
    let box_size = signal((TIME_PICKER_MIN_WIDTH, CONTROL_HEIGHT));
    let draft = signal(untracked(|| value_fn()).snapped(inc));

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

    // Manage flyout mount/open/close animation lifecycle and focus restoration.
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
            .h(px(CONTROL_HEIGHT - 2.0))
            .my(px(1.0))
            .flex_shrink(0.0)
            .bg(FluentColors::control_stroke_default())
            .pointer_events(PointerEvents::None)
    };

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
        .w(px(TIME_PICKER_MIN_WIDTH))
        .min_w(px(TIME_PICKER_MIN_WIDTH))
        .min_h(px(CONTROL_HEIGHT))
        .h(px(CONTROL_HEIGHT))
        .rounded(px(CONTROL_CORNER_RADIUS))
        .flex_row()
        .items_center()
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
        .child(trigger_chrome);

    if format == ClockFormat::Hour12 {
        let val_period = Rc::clone(&value_fn);
        let period_cell = view()
            .flex_1()
            .h_full()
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
    let stops_for_flyout = Rc::clone(&minute_stops);

    let flyout_overlay = when(
        move || mounted.get(),
        move || {
            let hour_items: Rc<Vec<SharedString>> = Rc::new(match format {
                ClockFormat::Hour24 => (0..24).map(format_hour_display).collect(),
                ClockFormat::Hour12 => (1..=12).map(format_hour_display).collect(),
            });

            let minute_items: Rc<Vec<SharedString>> = Rc::new(
                stops_for_flyout
                    .iter()
                    .map(|&m| SharedString::from(format!("{m:02}")))
                    .collect(),
            );

            let period_items: Rc<Vec<SharedString>> = Rc::new(vec![
                SharedString::from(PERIOD_AM_LABEL),
                SharedString::from(PERIOD_PM_LABEL),
            ]);

            let hour_col = picker_column(
                hour_items,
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
                "Previous hour",
                "Next hour",
            );

            let stops_read = Rc::clone(&stops_for_flyout);
            let stops_write = Rc::clone(&stops_for_flyout);
            let minute_looping = stops_for_flyout.len() > 1;
            let minute_col = picker_column(
                minute_items,
                minute_looping,
                move || {
                    let m = ClockTime::snap_minute(draft.get().minute, inc);
                    stops_read.iter().position(|&s| s == m).unwrap_or(0)
                },
                move |idx| {
                    if let Some(&m) = stops_write.get(idx) {
                        let cur = draft.get_untracked();
                        draft.set(ClockTime::new(cur.hour, m));
                    }
                },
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
                let period_col = picker_column(
                    period_items,
                    false,
                    move || usize::from(draft.get().hour_12().1),
                    move |idx| {
                        let cur = draft.get_untracked();
                        draft.set(cur.with_period(idx == 1));
                    },
                    "AM",
                    "PM",
                );
                columns_row = columns_row.child(period_col).child(col_divider());
            }

            columns_row = columns_row
                .child(hour_col)
                .child(col_divider())
                .child(minute_col);

            // Centered 40px accent selection highlight band behind the center row of all columns.
            let highlight_band = view()
                .absolute()
                .left(px(4.0))
                .right(px(4.0))
                .top(px(HIGHLIGHT_BAND_TOP))
                .h(px(HIGHLIGHT_BAND_HEIGHT))
                .rounded(px(CONTROL_CORNER_RADIUS))
                .bg(FluentColors::accent_default)
                .pointer_events(PointerEvents::None);

            let picker_body = view()
                .relative()
                .w_full()
                .h(px(FLYOUT_BODY_HEIGHT))
                .child(highlight_band)
                .child(columns_row);

            let separator = view()
                .w_full()
                .h(px(STROKE_THIN))
                .bg(FluentColors::divider_stroke());

            let commit = {
                let on_change = Rc::clone(&on_change_for_flyout);
                Rc::new(move || {
                    on_change(draft.get_untracked());
                    open.set(false);
                })
            };
            let commit_btn = Rc::clone(&commit);
            let commit_key = Rc::clone(&commit);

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
                    move || open.set(false),
                ));

            let surface = view()
                .element_ref(&popup_ref)
                .focusable(true)
                .p(px(STROKE_THIN))
                .rounded(px(OVERLAY_CORNER_RADIUS))
                .style_with(|s| s.shadow(elevation_shadows(THEME_SHADOW_32)))
                .on_key_down(move |ev: &KeyEvent| {
                    if !ev.repeat
                        && !ev.modifiers.ctrl
                        && !ev.modifiers.alt
                        && !ev.modifiers.cmd
                        && ev.key.as_ref() == "Enter"
                    {
                        commit_key();
                    }
                })
                .child(
                    acrylic_in_app_surface(
                        OVERLAY_CORNER_RADIUS,
                        FluentColors::surface_stroke_flyout(),
                    )
                    .role(AccessibilityRole::Dialog)
                    .w(px(TIME_PICKER_MIN_WIDTH))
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
                .offset(px(4.0))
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
        // 24h wrapping across 0 and 23 over 7 visible rows (-3..=+3).
        assert_eq!(
            visible_column_slots(24, 0, true),
            [
                Some(21),
                Some(22),
                Some(23),
                Some(0),
                Some(1),
                Some(2),
                Some(3)
            ]
        );
        assert_eq!(
            visible_column_slots(24, 23, true),
            [
                Some(20),
                Some(21),
                Some(22),
                Some(23),
                Some(0),
                Some(1),
                Some(2)
            ]
        );
        // 12h wrapping (indices 0..12 representing hours 1..=12).
        assert_eq!(
            visible_column_slots(12, 1, true),
            [
                Some(10),
                Some(11),
                Some(0),
                Some(1),
                Some(2),
                Some(3),
                Some(4)
            ]
        );
        // Continuous looping for MinuteIncrement = 15 (4 stops: [00, 15, 30, 45]) with 30 (idx 2)
        // selected: displays 45, 00, 15, [30], 45, 00, 15 with zero blank slots.
        assert_eq!(
            visible_column_slots(4, 2, true),
            [
                Some(3),
                Some(0),
                Some(1),
                Some(2),
                Some(3),
                Some(0),
                Some(1)
            ]
        );
        // Non-looping 2-item AM/PM column never duplicates items.
        assert_eq!(
            visible_column_slots(2, 0, false),
            [None, None, None, Some(0), Some(1), None, None]
        );
        assert_eq!(
            visible_column_slots(2, 1, false),
            [None, None, Some(0), Some(1), None, None, None]
        );
    }

    #[test]
    fn hour_display_omits_leading_zero_and_flyout_metrics_match_winui3() {
        assert_eq!(format_hour_display(0).as_ref(), "0");
        assert_eq!(format_hour_display(2).as_ref(), "2");
        assert_eq!(format_hour_display(9).as_ref(), "9");
        assert_eq!(format_hour_display(12).as_ref(), "12");
        assert_eq!(format_hour_display(23).as_ref(), "23");

        assert_eq!(TIME_PICKER_MIN_WIDTH, 242.0);
        assert_eq!(VISIBLE_ROWS, 7);
        assert_eq!(FLYOUT_BODY_HEIGHT, 280.0);
        assert_eq!(HIGHLIGHT_BAND_TOP, 120.0);
        assert_eq!(ACCEPT_GLYPH_SIZE, 16.0);
        assert_eq!(CANCEL_GLYPH_SIZE, 16.0);
    }
}
