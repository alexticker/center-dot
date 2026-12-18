//! Official Microsoft WinUI 3 `ComboBox` (`ComboBox_themeresources.xaml`) built on `nsh_base::select`.
//!
//! Pixel-aligned with `ComboBox_themeresources.xaml`:
//! - Trigger: `32px` height (`ComboBoxMinHeight`), `12px` left padding (`ComboBoxPadding`),
//!   `4px` corner radius (`ControlCornerRadius`), `ControlElevationBorderBrush` bottom bevel.
//! - Popup: `7px` radius (`ComboBoxHiglightBorderCornerRadius`), `4px` inner padding,
//!   `SurfaceStrokeColorDefault` 1px border, `250ms` open / `167ms` close `ControlFastOutSlowIn`
//!   opacity & vertical slide entrance.
//! - Item row (`32px`, `3px` `ComboBoxItemCornerRadius`, `11px` `ComboBoxItemThemePadding`):
//!   - Single unified background layer (zero double-layered nested gray boxes!).
//!   - Official `ComboBoxItemPill`: `3px × 16px` (`1.5px` radius) flush on the left edge (`left: 0`),
//!     shrinking to `scale_y(0.625)` (`ComboBoxItemPillMinScale`) on press over `167ms`.

use crate::{
    icons::{FluentIcon, icon_sized},
    motion::{DURATION_FAST_MS, DURATION_FASTER_MS, DURATION_NORMAL_MS, FAST_OUT_SLOW_IN},
    theme::{
        FluentColors,
        geometry::{CONTROL_CORNER_RADIUS, CONTROL_HEIGHT, TYPE_BODY},
    },
};
use nsh_base::{SelectEntry, SelectItem, SelectValue, select};
use nsh_core::{
    element::{AdaptiveColor, FontWeight},
    geometry::px,
    prelude::*,
};

const COMBO_ITEM_CORNER_RADIUS: f32 = 3.0;
const COMBO_POPUP_CORNER_RADIUS: f32 = 7.0;
const COMBO_PILL_WIDTH: f32 = 3.0;
const COMBO_PILL_HEIGHT: f32 = 16.0;
const COMBO_PILL_RADIUS: f32 = 1.5;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ComboBoxOption {
    pub value: SharedString,
    pub label: SharedString,
}

impl ComboBoxOption {
    pub fn new(value: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            value: value.into(),
            label: label.into(),
        }
    }
}

/// Official WinUI 3 dropdown `ComboBox` (`210px` default min width).
pub fn combo_box(
    options: impl Fn() -> Vec<ComboBoxOption> + Copy + 'static,
    current: impl Fn() -> SharedString + Copy + 'static,
    a11y_label: impl Fn() -> SharedString + 'static,
    on_open: impl Fn() + 'static,
    on_change: impl Fn(SharedString) + 'static,
) -> impl IntoElement {
    combo_box_sized(210.0, options, current, a11y_label, on_open, on_change)
}

/// Official WinUI 3 dropdown `ComboBox` with an explicit minimum trigger width.
pub fn combo_box_sized(
    min_width: f32,
    options: impl Fn() -> Vec<ComboBoxOption> + Copy + 'static,
    current: impl Fn() -> SharedString + Copy + 'static,
    a11y_label: impl Fn() -> SharedString + 'static,
    on_open: impl Fn() + 'static,
    on_change: impl Fn(SharedString) + 'static,
) -> impl IntoElement {
    let (x1, y1, x2, y2) = FAST_OUT_SLOW_IN;

    let items = move || {
        options()
            .into_iter()
            .map(|o| SelectItem::new(o.value, o.label))
            .collect::<Vec<_>>()
    };

    let current_label = move || {
        let cur = current();
        let opts = options();
        opts.into_iter()
            .find(|o| o.value == cur)
            .map(|o| o.label)
            .unwrap_or(cur)
    };

    let trigger = view()
        .group()
        .h(px(CONTROL_HEIGHT))
        .min_w(px(min_width))
        .pl(px(12.0))
        .pr(px(10.0))
        .rounded(px(CONTROL_CORNER_RADIUS))
        .flex_row()
        .items_center()
        .justify_between()
        .gap(px(12.0))
        .bg(FluentColors::control_default())
        .border(px(1.0))
        .border_color(FluentColors::control_stroke_default())
        .border_b_color(FluentColors::control_stroke_secondary())
        .transition_colors()
        .duration(DURATION_FASTER_MS)
        .ease_bezier(x1, y1, x2, y2)
        .hover(|s| s.bg(FluentColors::control_secondary()))
        .active(|s| {
            s.bg(FluentColors::control_tertiary())
                .border_b_color(FluentColors::control_stroke_default())
        })
        .focus_visible(|s| {
            s.ring(px(2.0))
                .ring_color(FluentColors::focus_stroke_outer())
                .ring_offset(px(1.0))
                .ring_offset_color(FluentColors::focus_stroke_inner())
        })
        .child(
            text(current_label)
                .text_size(px(TYPE_BODY - 0.5))
                .text_color(FluentColors::text_primary())
                .group_active(|s| s.text_color(FluentColors::text_secondary())),
        )
        // Official `ComboBox_themeresources.xaml`: `DropDownGlyph` stays pointing down (never flips).
        .child(icon_sized(
            FluentIcon::ChevronDown,
            14.0,
            FluentColors::text_secondary(),
        ));

    select()
        .items(items)
        .value(move || SelectValue::Controlled(Some(current())))
        .accessibility_label(move || Some(a11y_label()))
        .offset(px(4.0))
        .popup_style(|s| {
            s.bg(FluentColors::dialog_surface())
                .border(px(1.0))
                .border_color(FluentColors::surface_stroke())
                .rounded(px(COMBO_POPUP_CORNER_RADIUS))
                .p(px(4.0))
                .shadow_md()
                .transition()
                .duration(DURATION_NORMAL_MS)
                .ease_bezier(x1, y1, x2, y2)
        })
        .popup_starting_style(|s| s.opacity(0.0).translate_y(px(-4.0)))
        .popup_ending_style(|s| {
            s.opacity(0.0)
                .translate_y(px(-2.0))
                .duration(DURATION_FAST_MS)
        })
        .list_style(|s| s.flex_col().gap(px(2.0)))
        // Keep `item_style` completely transparent so `render_item` owns ONE single 32px row
        // surface (eliminates double-layered nested gray boxes).
        .item_style(|s| s.bg(AdaptiveColor::TRANSPARENT).p(px(0.0)))
        .render_item(move |entry: &SelectEntry| {
            let val = entry.value.clone();
            let title = entry.title.clone();
            let is_selected = computed(move || current() == val);
            view()
                .relative()
                .group()
                .h(px(32.0))
                .w_full()
                .pl(px(11.0))
                .pr(px(11.0))
                .rounded(px(COMBO_ITEM_CORNER_RADIUS))
                .flex_row()
                .items_center()
                .bg(move || {
                    if is_selected.get() {
                        FluentColors::subtle_secondary()
                    } else {
                        AdaptiveColor::TRANSPARENT
                    }
                })
                .transition_colors()
                .duration(DURATION_FASTER_MS)
                .ease_bezier(x1, y1, x2, y2)
                .hover(move |s| {
                    s.bg(move || {
                        if is_selected.get() {
                            FluentColors::subtle_tertiary()
                        } else {
                            FluentColors::subtle_secondary()
                        }
                    })
                })
                .active(move |s| {
                    s.bg(move || {
                        if is_selected.get() {
                            FluentColors::subtle_secondary()
                        } else {
                            FluentColors::subtle_tertiary()
                        }
                    })
                })
                // Official `ComboBoxItemPill`: 3×16px flush left edge, scales to 0.625 on press.
                .child(
                    view()
                        .absolute()
                        .left(px(0.0))
                        .top(px((32.0 - COMBO_PILL_HEIGHT) * 0.5))
                        .w(px(COMBO_PILL_WIDTH))
                        .h(px(COMBO_PILL_HEIGHT))
                        .rounded(px(COMBO_PILL_RADIUS))
                        .bg(FluentColors::accent_default)
                        .opacity(0.0)
                        .transition()
                        .duration(DURATION_FAST_MS)
                        .ease_bezier(x1, y1, x2, y2)
                        .style_when(move || is_selected.get(), |s| s.opacity(1.0))
                        .group_active(|s| s.scale_y(0.625)),
                )
                .child(
                    text(title)
                        .text_size(px(TYPE_BODY - 0.5))
                        .font_weight(FontWeight::NORMAL)
                        .text_color(FluentColors::text_primary())
                        .group_active(|s| s.text_color(FluentColors::text_secondary())),
                )
        })
        .trigger(trigger)
        .on_open(move |_: &()| on_open())
        .on_change(move |picked: &Option<SharedString>| {
            if let Some(val) = picked {
                on_change(val.clone());
            }
        })
}
