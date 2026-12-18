//! Flicker-free Win11 Settings-style Display selection & interactive pixel offset positioning page.
//!
//! - Target display uses an official WinUI 3 `ComboBox` (`fluent_ui::combo_box`) that refreshes
//!   connected displays automatically on open (zero extra refresh button clutter).
//! - Preview renders the currently selected monitor at its true aspect ratio with mathematically
//!   exact 1:1 drag-to-offset positioning, unified Direct2D guide + marker rendering (zero dot
//!   clipping or border-offset drift), and a clean footer bar.
//! - Recenter button uses reactive `disabled` (zero `dynamic` teardown stutter on click).

use super::{
    controls::monitor_offset_slider_row,
    store::{AppStore, Field},
};
use crate::platform::overlay_service::ScreenInfo;
use fluent_ui::{
    ButtonVariant, ComboBoxOption, FluentColors, FluentIcon, InfoSeverity, combo_box, divider,
    fluent_button, info_bar, section_header, settings_card_standalone, settings_stack,
    theme::geometry::{OVERLAY_CORNER_RADIUS, TYPE_CAPTION},
};
use nsh_core::{
    color::{rgb, rgba},
    element::{
        AdaptiveColor, ClaimRequest, Painter, ResponderEvent, TouchClaim, canvas,
        dark as is_app_dark,
    },
    geometry::{Bounds, Points, px},
    prelude::*,
};
use std::f32::consts::TAU;

/// Padding inside the monitor bezel so the marker circle stays fully visible even at max offset.
pub(crate) const MONITOR_DOT_PAD: f32 = 7.0;

/// Maps an in-bounds pixel offset `(ox, oy)` into exact bezel-interior canvas coordinates `(mx, my)`.
pub(crate) fn offset_to_canvas_point(
    ox: i32,
    oy: i32,
    max_x: i32,
    max_y: i32,
    w: f32,
    h: f32,
    pad: f32,
) -> (f32, f32) {
    let half_span_x = (w * 0.5 - pad).max(1.0);
    let half_span_y = (h * 0.5 - pad).max(1.0);
    let nx = (ox as f32 / max_x.max(1) as f32).clamp(-1.0, 1.0);
    let ny = (oy as f32 / max_y.max(1) as f32).clamp(-1.0, 1.0);
    (w * 0.5 + nx * half_span_x, h * 0.5 + ny * half_span_y)
}

/// Exact inverse of [`offset_to_canvas_point`]: maps pointer coordinates inside the monitor bezel
/// to integer pixel offsets strictly within `[-max_x..=max_x] × [-max_y..=max_y]`.
pub(crate) fn canvas_point_to_offset(
    local_x: f32,
    local_y: f32,
    max_x: i32,
    max_y: i32,
    w: f32,
    h: f32,
    pad: f32,
) -> (i32, i32) {
    let half_span_x = (w * 0.5 - pad).max(1.0);
    let half_span_y = (h * 0.5 - pad).max(1.0);
    let nx = ((local_x - w * 0.5) / half_span_x).clamp(-1.0, 1.0);
    let ny = ((local_y - h * 0.5) / half_span_y).clamp(-1.0, 1.0);
    let ox = (nx * max_x as f32).round() as i32;
    let oy = (ny * max_y as f32).round() as i32;
    (ox.clamp(-max_x, max_x), oy.clamp(-max_y, max_y))
}

/// Formats an integer pixel offset cleanly without a redundant `+` on zero.
pub(crate) fn format_signed_offset(value: i32) -> String {
    if value > 0 {
        format!("+{value}")
    } else {
        value.to_string()
    }
}

/// Formats a monitor entry for the WinUI 3 ComboBox dropdown.
pub(crate) fn format_monitor_option(index: usize, screen: &ScreenInfo, english: bool) -> String {
    let kind = if screen.primary {
        if english { "Primary" } else { "主屏" }
    } else if english {
        "Display"
    } else {
        "屏幕"
    };
    format!(
        "{kind} {}  ·  {} × {}",
        index + 1,
        screen.width,
        screen.height
    )
}

fn active_monitor_internals(
    store: AppStore,
    inner_w: f32,
    inner_h: f32,
    screen: ScreenInfo,
) -> impl IntoElement {
    let screen_bounds = stored(Bounds::<Points>::default());
    let drag_start = stored((0.0_f32, 0.0_f32));
    let sw_i32 = screen.width.max(1);
    let sh_i32 = screen.height.max(1);
    let (_, max_x) = Field::X.slider_bounds(&screen);
    let (_, max_y) = Field::Y.slider_bounds(&screen);

    let apply_point = move |local_x: f32, local_y: f32| {
        let b = screen_bounds.get();
        let w = if b.size.width.0 > 1.0 {
            b.size.width.0
        } else {
            inner_w
        };
        let h = if b.size.height.0 > 1.0 {
            b.size.height.0
        } else {
            inner_h
        };
        let (ox, oy) =
            canvas_point_to_offset(local_x, local_y, max_x, max_y, w, h, MONITOR_DOT_PAD);
        store.set_field(Field::X, ox);
        store.set_field(Field::Y, oy);
    };

    // Render thirds grid, center axes, orthogonal offset guides, center origin dot, AND the
    // draggable crosshair dot in ONE synchronous Direct2D canvas so guides and dot share the
    // exact same coordinate space with zero border drift or edge clipping.
    let monitor_canvas = canvas(move || {
        let (ox, oy) = store.offset.get();
        let color = store.style.get().color;
        let dark = is_app_dark();
        let cx = inner_w * 0.5;
        let cy = inner_h * 0.5;

        let axis_col = if dark {
            rgba(0xFFFFFF18)
        } else {
            rgba(0x00000014)
        };
        let grid_col = if dark {
            rgba(0xFFFFFF0C)
        } else {
            rgba(0x0000000A)
        };
        let origin_col = if dark {
            rgba(0xFFFFFF66)
        } else {
            rgba(0x00000055)
        };

        let mut p = Painter::new()
            .fill_color(grid_col)
            .fill_rect(inner_w / 3.0, 0.0, 1.0, inner_h)
            .fill_rect(inner_w * 2.0 / 3.0, 0.0, 1.0, inner_h)
            .fill_rect(0.0, inner_h / 3.0, inner_w, 1.0)
            .fill_rect(0.0, inner_h * 2.0 / 3.0, inner_w, 1.0)
            .fill_color(axis_col)
            .fill_rect(0.0, cy.floor(), inner_w, 1.0)
            .fill_rect(cx.floor(), 0.0, 1.0, inner_h);

        let in_bounds = (-sw_i32 / 2..(sw_i32 + 1) / 2).contains(&ox)
            && (-sh_i32 / 2..(sh_i32 + 1) / 2).contains(&oy);

        if in_bounds {
            let (mx, my) =
                offset_to_canvas_point(ox, oy, max_x, max_y, inner_w, inner_h, MONITOR_DOT_PAD);
            if ox != 0 || oy != 0 {
                let guide_tint = if dark {
                    rgba(0x60CDFF58)
                } else {
                    rgba(0x005FB858)
                };
                p = p
                    .stroke_color(guide_tint)
                    .line_width(1.0)
                    .begin_path()
                    .move_to(cx, my)
                    .line_to(mx, my)
                    .move_to(mx, cy)
                    .line_to(mx, my)
                    .stroke();
            }

            // Center origin anchor dot
            p = p
                .fill_color(origin_col)
                .begin_path()
                .arc(cx, cy, 2.2, 0.0, TAU)
                .fill();

            // Crisp crosshair marker dot centered dead-on (mx, my)
            let ring_col = if dark { rgb(0xFFFFFF) } else { rgb(0x1B1B1B) };
            p = p
                .fill_color(rgb(color))
                .stroke_color(ring_col)
                .line_width(1.75)
                .begin_path()
                .arc(mx, my, 4.8, 0.0, TAU)
                .fill()
                .stroke();
        } else {
            p = p
                .fill_color(origin_col)
                .begin_path()
                .arc(cx, cy, 2.2, 0.0, TAU)
                .fill();
        }
        p
    })
    .size_full()
    .pointer_events(PointerEvents::None);

    view()
        .relative()
        .size_full()
        .on_layout(move |b: &Bounds<Points>| {
            screen_bounds.replace(*b);
        })
        .claim_touches(TouchClaim::on_start().ask(|req: &ClaimRequest| req.claim()))
        .keep_touches(true)
        .on_responder_grant(move |e: &ResponderEvent| {
            drag_start.replace((e.location.x.0, e.location.y.0));
            apply_point(e.location.x.0, e.location.y.0);
        })
        .on_responder_move(move |e: &ResponderEvent| {
            let (sx, sy) = drag_start.get();
            apply_point(sx + e.gesture.delta.x.0, sy + e.gesture.delta.y.0);
        })
        .child(monitor_canvas)
}

fn interactive_monitor_preview(store: AppStore) -> impl IntoElement {
    let screen_memo = computed(move || store.selected_screen());
    let displaced_memo = computed(move || store.offset.get() != (0, 0));
    let stage_h = 166.0_f32;
    let inner_r = (OVERLAY_CORNER_RADIUS - 1.0).max(0.0);

    let stage_content = dynamic(move || {
        let scr = screen_memo.get();
        let sw = scr.width.max(1) as f32;
        let sh = scr.height.max(1) as f32;
        let h = 116.0_f32;
        let w = (h * sw / sh).clamp(84.0, 294.0);
        let h = (w * sh / sw).min(116.0);
        let inner_w = w.round();
        let inner_h = h.round();
        let border_w = 1.5_f32;

        let bezel = view()
            .relative()
            .w(px(inner_w + border_w * 2.0))
            .h(px(inner_h + border_w * 2.0))
            .rounded(px(6.0))
            .border(px(border_w))
            .border_color(FluentColors::control_strong_stroke())
            .bg(AdaptiveColor::new(rgb(0xFFFFFF), rgb(0x23272F)))
            .shadow_sm()
            .overflow_hidden()
            .child(active_monitor_internals(store, inner_w, inner_h, scr));

        let stand = view()
            .flex_col()
            .items_center()
            .child(
                view()
                    .w(px(18.0))
                    .h(px(8.0))
                    .bg(FluentColors::control_stroke_secondary()),
            )
            .child(
                view()
                    .w(px(54.0))
                    .h(px(3.0))
                    .rounded_full()
                    .bg(FluentColors::control_strong_stroke()),
            );

        view()
            .size_full()
            .flex_col()
            .items_center()
            .justify_center()
            .child(bezel)
            .child(stand)
    });

    let footer = view()
        .h(px(44.0))
        .px(px(14.0))
        .rounded_bl(px(inner_r))
        .rounded_br(px(inner_r))
        .flex_row()
        .items_center()
        .justify_between()
        .bg(FluentColors::card_secondary())
        .child(
            text(move || {
                let (x, y) = store.offset.get();
                let english = store.english.get();
                if x == 0 && y == 0 {
                    SharedString::from(if english {
                        "Centered  ·  Drag preview to adjust"
                    } else {
                        "已居中  ·  拖动画面可微调"
                    })
                } else {
                    let fx = format_signed_offset(x);
                    let fy = format_signed_offset(y);
                    SharedString::from(if english {
                        format!("Offset  X {fx}, Y {fy} px")
                    } else {
                        format!("偏移  X {fx}, Y {fy} px")
                    })
                }
            })
            .text_size(px(TYPE_CAPTION))
            .text_color(FluentColors::text_secondary()),
        )
        // Reactive `disabled` without `dynamic(...)`: zero teardown/stutter when clicked.
        .child(fluent_button(
            ButtonVariant::Standard,
            move || SharedString::from(store.tr("重新居中", "Recenter")),
            move || !displaced_memo.get(),
            move || store.recenter(),
        ));

    view()
        .w_full()
        .rounded(px(OVERLAY_CORNER_RADIUS))
        .border(px(1.0))
        .border_color(FluentColors::card_stroke())
        .bg(FluentColors::card_default())
        .overflow_hidden()
        .child(
            view()
                .h(px(stage_h))
                .w_full()
                .rounded_tl(px(inner_r))
                .rounded_tr(px(inner_r))
                .bg(FluentColors::surface_preview())
                .overflow_hidden()
                .child(stage_content),
        )
        .child(divider())
        .child(footer)
}

pub fn display_page(store: AppStore) -> impl IntoElement {
    let monitor_combo = combo_box(
        move || {
            let screens = store.screens.get();
            let english = store.english.get();
            screens
                .iter()
                .enumerate()
                .map(|(i, s)| {
                    ComboBoxOption::new(i.to_string(), format_monitor_option(i, s, english))
                })
                .collect()
        },
        move || SharedString::from(store.selected_screen_index().to_string()),
        move || SharedString::from(store.tr("目标显示器", "Target display")),
        move || store.refresh_screens(),
        move |val| {
            if let Ok(idx) = val.as_ref().parse::<usize>() {
                store.select_monitor(idx);
            }
        },
    );

    let monitor_group = settings_card_standalone(
        FluentIcon::Monitor,
        move || SharedString::from(store.tr("目标显示器", "Target display")),
        Some(move || {
            SharedString::from(store.tr(
                "选择准星显示所在的屏幕",
                "Choose which monitor displays the reticle",
            ))
        }),
        monitor_combo,
    );

    let offsets_group = settings_stack()
        .child(monitor_offset_slider_row(
            store,
            FluentIcon::MoveHorizontal,
            Field::X,
        ))
        .child(monitor_offset_slider_row(
            store,
            FluentIcon::MoveVertical,
            Field::Y,
        ));

    let is_off_screen = computed(move || {
        let (x, y) = store.offset.get();
        let cur = store.selected_screen();
        let in_x = (-cur.width / 2..(cur.width + 1) / 2).contains(&x);
        let in_y = (-cur.height / 2..(cur.height + 1) / 2).contains(&y);
        !(in_x && in_y)
    });

    view()
        .gap(px(10.0))
        .child(
            view()
                .child(section_header(move || {
                    SharedString::from(store.tr("显示器", "Display"))
                }))
                .child(monitor_group),
        )
        .child(interactive_monitor_preview(store))
        .child(
            view()
                .child(section_header(move || {
                    SharedString::from(store.tr("像素偏移", "Pixel offset"))
                }))
                .child(offsets_group),
        )
        .child(when(
            move || is_off_screen.get(),
            move || {
                info_bar(InfoSeverity::Warning, move || {
                    SharedString::from(store.tr(
                        "准星已移出目标显示器，可点击重新居中恢复显示。",
                        "Marker is outside the selected display. Recenter to bring it back.",
                    ))
                })
            },
        ))
}
