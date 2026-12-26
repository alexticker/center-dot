//! Official Microsoft WinUI 3 `TextBox` (`TextBox_themeresources_perf2026.xaml`) shared shell
//! with `BackgroundSizing="InnerBorderEdge"` compositing, exact `TextControlElevationBorderBrush`
//! (`2px` bottom-up gradient from `ControlStrongStrokeColorDefault` to `ControlStrokeColorDefault`)
//! at rest/hover, razor-sharp `2px` `TextControlElevationBorderFocusedBrush` accent bottom bevel
//! curving around the corners on focus (`0.00px` vertical text jump), and mutually exclusive
//! WinUI 3 `CommonStates` (`Normal` / `PointerOver` / `Focused`) interior fills.

use crate::{
    primitives::surface::{
        paint_text_control_elevation_border, paint_text_control_elevation_border_corners,
        paint_text_control_inner_fill, paint_text_control_inner_fill_corners,
    },
    tokens::{CONTROL_CORNER_RADIUS, CONTROL_HEIGHT, FluentColors, STROKE_THIN, TYPE_BODY},
};
use nsh_base::input;
use nsh_core::{
    MouseEvent,
    element::{AdaptiveColor, Painter, canvas, color as resolve_color, dark},
    geometry::{Bounds, Corners, Points, px},
    prelude::*,
};
use std::rc::Rc;

/// Submit callback for [`fluent_text_box`].
pub type SubmitHandler = Box<dyn Fn(&str)>;

/// Shared WinUI 3 `TextControl` rounded shell with explicit height, `BackgroundSizing="InnerBorderEdge"`
/// interior fill, and Direct2D `EvenOdd` elevation focus border.
///
/// Mirrors WinUI 3's mutually exclusive `CommonStates` (`Normal`, `PointerOver`, `Focused`):
/// - Unfocused rest: `TextControlBackground` (`ControlFillColorDefault`)
/// - Unfocused hover: `TextControlBackgroundPointerOver` (`ControlFillColorSecondary`)
/// - Focused (even while hovered): `TextControlBackgroundFocused` (`ControlFillColorInputActive`)
///
/// Because both the interior fill and the `EvenOdd` border ring share identical Direct2D `Bounds`
/// and concentric radii (`4px` outer / `3px` inner), the `1px`/`2px` elevation border composites
/// directly over the parent surface (`InnerBorderEdge`) with zero border/fill double-compositing
/// and zero fractional-DPI rounding seams.
pub(crate) fn text_control_shell_sized(
    width: Option<f32>,
    height: f32,
    focused: Signal<bool>,
    content: impl IntoElement,
) -> View {
    let hovered = signal(false);
    let box_size = signal((width.unwrap_or(120.0), height));

    let bg_fill = canvas(move || {
        let (w, h) = box_size.get();
        if w <= 2.0 || h <= 2.0 {
            return Painter::new();
        }
        let is_focused = focused.get();
        let fill = resolve_color(if is_focused {
            FluentColors::control_input_active()
        } else if hovered.get() {
            FluentColors::control_secondary()
        } else {
            FluentColors::control_default()
        });
        paint_text_control_inner_fill(
            Painter::new(),
            w,
            h,
            CONTROL_CORNER_RADIUS,
            is_focused,
            fill,
        )
    })
    .absolute()
    .inset(px(0.0))
    .pointer_events(PointerEvents::None);

    let border_overlay = canvas(move || {
        let (w, h) = box_size.get();
        if w <= 2.0 || h <= 2.0 {
            return Painter::new();
        }
        paint_text_control_elevation_border(
            Painter::new(),
            w,
            h,
            CONTROL_CORNER_RADIUS,
            focused.get(),
            dark(),
        )
    })
    .absolute()
    .inset(px(0.0))
    .pointer_events(PointerEvents::None);

    let mut shell = view()
        .relative()
        .h(px(height))
        .rounded(px(CONTROL_CORNER_RADIUS))
        .overflow_hidden()
        .on_mouse_enter(move |_: &MouseEvent| hovered.set(true))
        .on_mouse_leave(move |_: &MouseEvent| hovered.set(false))
        .on_layout(move |b: &Bounds<Points>| {
            let w = b.size.width.0.max(2.0);
            let h = b.size.height.0.max(2.0);
            let (pw, ph) = box_size.get_untracked();
            if (pw - w).abs() > 0.5 || (ph - h).abs() > 0.5 {
                box_size.set((w, h));
            }
        })
        .child(bg_fill)
        .child(view().size_full().p(px(STROKE_THIN)).child(content))
        .child(border_overlay);

    if let Some(w) = width {
        shell = shell.w(px(w));
    } else {
        shell = shell.w_full();
    }
    shell
}

pub(crate) fn text_control_shell(
    width: Option<f32>,
    focused: Signal<bool>,
    content: impl IntoElement,
) -> View {
    text_control_shell_sized(width, CONTROL_HEIGHT, focused, content)
}

/// Computes outer corner radii for a `TextControl` shell: `(4, 4, 0, 0)` when `square_bottom`
/// is `true` (e.g. `AutoSuggestBox` with dropdown flush below) and `(4, 4, 4, 4)` otherwise.
#[inline]
#[allow(dead_code)]
fn text_control_outer_corners(square_bottom: bool) -> Corners<Points> {
    let bottom_r = if square_bottom {
        0.0
    } else {
        CONTROL_CORNER_RADIUS
    };
    Corners {
        top_left: px(CONTROL_CORNER_RADIUS),
        top_right: px(CONTROL_CORNER_RADIUS),
        bottom_right: px(bottom_r),
        bottom_left: px(bottom_r),
    }
}

/// Shared WinUI 3 `TextControl` rounded shell supporting reactive `KeepInteriorCornersSquare`
/// (`(4, 4, 0, 0)` corners when `square_bottom()` is `true`, e.g. `AutoSuggestBox` with its
/// suggestion dropdown open flush below, reverting to `(4, 4, 4, 4)` when `false`).
///
/// Both the Direct2D `InnerBorderEdge` interior fill, the `EvenOdd` elevation/focus border, and
/// the outer clipping `View` switch bottom corners in lockstep. A positive finite `width` fixes
/// the shell width; otherwise it stretches to `w_full()`.
#[allow(dead_code)]
pub(crate) fn text_control_shell_with_square_bottom(
    focused: Signal<bool>,
    width: f32,
    square_bottom: impl Fn() -> bool + 'static,
    body: impl IntoElement,
) -> View {
    let explicit_width = (width.is_finite() && width > 0.0).then_some(width);
    let hovered = signal(false);
    let box_size = signal((explicit_width.unwrap_or(120.0), CONTROL_HEIGHT));
    let square_bottom: Rc<dyn Fn() -> bool> = Rc::new(square_bottom);
    let square_bg = Rc::clone(&square_bottom);
    let square_border = Rc::clone(&square_bottom);
    let square_shell = Rc::clone(&square_bottom);

    let bg_fill = canvas(move || {
        let (w, h) = box_size.get();
        if w <= 2.0 || h <= 2.0 {
            return Painter::new();
        }
        let is_focused = focused.get();
        let fill = resolve_color(if is_focused {
            FluentColors::control_input_active()
        } else if hovered.get() {
            FluentColors::control_secondary()
        } else {
            FluentColors::control_default()
        });
        paint_text_control_inner_fill_corners(
            Painter::new(),
            w,
            h,
            text_control_outer_corners(square_bg()),
            is_focused,
            fill,
        )
    })
    .absolute()
    .inset(px(0.0))
    .pointer_events(PointerEvents::None);

    let border_overlay = canvas(move || {
        let (w, h) = box_size.get();
        if w <= 2.0 || h <= 2.0 {
            return Painter::new();
        }
        paint_text_control_elevation_border_corners(
            Painter::new(),
            w,
            h,
            text_control_outer_corners(square_border()),
            focused.get(),
            dark(),
        )
    })
    .absolute()
    .inset(px(0.0))
    .pointer_events(PointerEvents::None);

    let mut shell = view()
        .relative()
        .h(px(CONTROL_HEIGHT))
        .rounded_tl(px(CONTROL_CORNER_RADIUS))
        .rounded_tr(px(CONTROL_CORNER_RADIUS))
        .style_with(move |s| {
            let bottom_r = if square_shell() {
                0.0
            } else {
                CONTROL_CORNER_RADIUS
            };
            s.rounded_bl(px(bottom_r)).rounded_br(px(bottom_r))
        })
        .overflow_hidden()
        .on_mouse_enter(move |_: &MouseEvent| hovered.set(true))
        .on_mouse_leave(move |_: &MouseEvent| hovered.set(false))
        .on_layout(move |b: &Bounds<Points>| {
            let w = b.size.width.0.max(2.0);
            let h = b.size.height.0.max(2.0);
            let (pw, ph) = box_size.get_untracked();
            if (pw - w).abs() > 0.5 || (ph - h).abs() > 0.5 {
                box_size.set((w, h));
            }
        })
        .child(bg_fill)
        .child(view().size_full().p(px(STROKE_THIN)).child(body))
        .child(border_overlay);

    if let Some(w) = explicit_width {
        shell = shell.w(px(w));
    } else {
        shell = shell.w_full();
    }
    shell
}

/// Official WinUI 3 single-line `TextBox` with `InnerBorderEdge`, curved elevation focus border,
/// reactive system accent text selection, and zero vertical text jump.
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
        .px(px(10.0))
        .py(px(0.0))
        .bg(AdaptiveColor::TRANSPARENT)
        .border(px(0.0))
        .text_size(px(TYPE_BODY))
        .text_color(FluentColors::text_primary())
        .selection_color(move || resolve_color(FluentColors::accent_default()))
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_control_square_bottom_corners_match_winui3_spec() {
        let normal = text_control_outer_corners(false);
        assert_eq!(normal.top_left.0, CONTROL_CORNER_RADIUS);
        assert_eq!(normal.top_right.0, CONTROL_CORNER_RADIUS);
        assert_eq!(normal.bottom_right.0, CONTROL_CORNER_RADIUS);
        assert_eq!(normal.bottom_left.0, CONTROL_CORNER_RADIUS);

        let squared = text_control_outer_corners(true);
        assert_eq!(squared.top_left.0, CONTROL_CORNER_RADIUS);
        assert_eq!(squared.top_right.0, CONTROL_CORNER_RADIUS);
        assert_eq!(squared.bottom_right.0, 0.0);
        assert_eq!(squared.bottom_left.0, 0.0);

        let _typecheck = |focused: Signal<bool>, open: Signal<bool>| -> View {
            text_control_shell_with_square_bottom(focused, 240.0, move || open.get(), view())
        };
    }
}
