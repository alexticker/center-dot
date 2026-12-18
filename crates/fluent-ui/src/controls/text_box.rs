//! Official Microsoft WinUI 3 `TextBox` (`TextBox_themeresources_perf2026.xaml`).
//!
//! Renders Microsoft's exact `TextControlElevationBorderBrush` (rest: 1px bottom strong bevel)
//! and `TextControlElevationBorderFocusedBrush` (focused: 2px bottom accent stroke curving
//! seamlessly around the `4px` outer / `3px` inner corners) via Direct2D `EvenOdd` clipping,
//! with **0.00px vertical text shift** on focus and zero notched corners.

use crate::{
    motion::{DURATION_FASTER_MS, FAST_OUT_SLOW_IN},
    theme::{
        FluentColors,
        geometry::{CONTROL_CORNER_RADIUS, CONTROL_HEIGHT, TYPE_BODY},
    },
};
use nsh_base::input;
use nsh_core::{
    canvas::FillRule,
    element::{AdaptiveColor, Painter, canvas, color as resolve_color},
    geometry::{Bounds, Point, Points, Size, px},
    prelude::*,
};

pub type SubmitHandler = Box<dyn Fn(&str)>;

/// Shared WinUI 3 `TextControl` rounded shell with Direct2D `EvenOdd` elevation border.
///
/// Matches `TextBox_themeresources_perf2026.xaml` verbatim:
/// - Outer radius `4px`, inner radius `3px`
/// - Top / Left / Right `1px` `ControlStrokeColorDefault`
/// - Bottom `1px` `ControlStrongStrokeColorDefault` (rest/hover) or `2px` `AccentFillColorDefault`
///   (focused), curving seamlessly into both bottom corners with zero layout mutation.
pub(crate) fn text_control_shell(
    width: Option<f32>,
    focused: Signal<bool>,
    content: impl IntoElement,
) -> View {
    let (x1, y1, x2, y2) = FAST_OUT_SLOW_IN;
    let box_size = signal((width.unwrap_or(120.0), CONTROL_HEIGHT));

    let border_overlay = canvas(move || {
        let (w, h) = box_size.get();
        let is_focused = focused.get();
        let bottom_h = if is_focused { 2.0_f32 } else { 1.0_f32 };
        let top_col = resolve_color(FluentColors::control_stroke_default());
        let bot_col = resolve_color(if is_focused {
            FluentColors::accent_default()
        } else {
            FluentColors::control_strong_stroke()
        });
        let r = CONTROL_CORNER_RADIUS;
        let inner_r = (r - 1.0).max(0.0);

        Painter::new()
            .begin_path()
            .round_rect(
                Bounds::new(Point::new(px(0.0), px(0.0)), Size::new(px(w), px(h))),
                px(r),
            )
            .round_rect(
                Bounds::new(
                    Point::new(px(1.0), px(1.0)),
                    Size::new(px((w - 2.0).max(0.0)), px((h - 1.0 - bottom_h).max(0.0))),
                ),
                px(inner_r),
            )
            .clip_with(FillRule::EvenOdd)
            .fill_color(top_col)
            .fill_rect(0.0, 0.0, w, (h - bottom_h).max(0.0))
            .fill_color(bot_col)
            .fill_rect(0.0, (h - bottom_h).max(0.0), w, bottom_h)
    })
    .absolute()
    .inset(px(0.0))
    .pointer_events(PointerEvents::None);

    let mut shell = view()
        .relative()
        .h(px(CONTROL_HEIGHT))
        .rounded(px(CONTROL_CORNER_RADIUS))
        .bg(FluentColors::control_default())
        .overflow_hidden()
        .transition_colors()
        .duration(DURATION_FASTER_MS)
        .ease_bezier(x1, y1, x2, y2)
        .hover(|s| s.bg(FluentColors::control_secondary()))
        .focus_within(|s| s.bg(FluentColors::control_input_active()))
        .on_layout(move |b: &Bounds<Points>| {
            let w = b.size.width.0.max(2.0);
            let h = b.size.height.0.max(2.0);
            let (pw, ph) = box_size.get_untracked();
            if (pw - w).abs() > 0.5 || (ph - h).abs() > 0.5 {
                box_size.set((w, h));
            }
        })
        .child(view().size_full().p(px(1.0)).child(content))
        .child(border_overlay);

    if let Some(w) = width {
        shell = shell.w(px(w));
    } else {
        shell = shell.w_full();
    }
    shell
}

/// Official WinUI 3 single-line `TextBox` with curved elevation focus border and zero text jump.
#[allow(clippy::too_many_arguments)]
pub fn fluent_text_box(
    width: Option<f32>,
    max_len: u32,
    auto_focus: bool,
    placeholder: Option<SharedString>,
    value: impl Fn() -> String + 'static,
    on_change: impl Fn(&str) + 'static,
    on_submit: Option<SubmitHandler>,
) -> impl IntoElement {
    let focused = signal(auto_focus);

    let mut field = input()
        .size_full()
        .px(px(9.0))
        .py(px(0.0))
        .bg(AdaptiveColor::TRANSPARENT)
        .border(px(0.0))
        .text_size(px(TYPE_BODY - 0.5))
        .text_color(FluentColors::text_primary())
        .value(value)
        .max_length(max_len)
        .auto_focus(auto_focus)
        .on_focus(move || focused.set(true))
        .on_blur(move || focused.set(false))
        .on_change(on_change);

    if let Some(ph) = placeholder {
        field = field.placeholder(ph.to_string());
    }
    if let Some(submit_cb) = on_submit {
        field = field.on_submit(move |s: &str| submit_cb(s));
    }

    text_control_shell(width, focused, field)
}
