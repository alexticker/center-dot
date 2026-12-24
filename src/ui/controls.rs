//! Reusable domain-specific control rows wired to fine-grained `AppStore` signals.
use super::{
    icons::CenterDotIcon,
    store::{AppStore, Field},
};
use fluent_ui::{
    FluentColors, fluent_number_box, fluent_slider, settings_card_standalone, settings_sub_row,
    tokens::{
        CONTROL_CORNER_RADIUS, CONTROL_HEIGHT, DURATION_FASTER_MS, FAST_OUT_SLOW_IN, TYPE_CAPTION,
    },
};
use nsh_base::button;
use nsh_core::{color::rgb, geometry::px, prelude::*};

fn field_label(field: Field, store: AppStore) -> SharedString {
    SharedString::from(format!("{} ({})", field.name(store.t()), field.unit()))
}

fn style_slider_and_number(field: Field, store: AppStore, slider_width: f32) -> impl IntoElement {
    let (min, max) = field.bounds();

    view()
        .flex_row()
        .items_center()
        .gap(px(12.0))
        .child(fluent_slider(
            min as f64,
            max as f64,
            1.0,
            slider_width,
            move || SharedString::from(field.name(store.t())),
            move || field.get_style(&store.style.get(), (0, 0)) as f64,
            move |v| store.set_field(field, v.round() as i32),
        ))
        .child(fluent_number_box(
            100.0,
            min as f64,
            max as f64,
            1.0,
            move || SharedString::from(field.name(store.t())),
            move || field.get_style(&store.style.get(), (0, 0)) as f64,
            move |v| store.set_field(field, v.round() as i32),
            move || {
                let cur = field.get_style(&store.style.get_untracked(), (0, 0));
                store.set_field(field, cur - 1);
            },
            move || {
                let cur = field.get_style(&store.style.get_untracked(), (0, 0));
                store.set_field(field, cur + 1);
            },
        ))
}

/// Top-level standalone WinUI 3 `SettingsCard` row with a fluent double-ring slider + number box.
pub fn field_slider_row(
    store: AppStore,
    icon_kind: CenterDotIcon,
    field: Field,
) -> impl IntoElement {
    settings_card_standalone(
        icon_kind,
        move || field_label(field, store),
        None::<SharedString>,
        style_slider_and_number(field, store, 160.0),
    )
}

/// Monitor-adaptive X/Y offset standalone `SettingsCard` row that ONLY rebuilds when display
/// dimensions change (never when dragging X/Y offsets!).
pub fn monitor_offset_slider_row(
    store: AppStore,
    icon_kind: CenterDotIcon,
    field: Field,
) -> impl IntoElement {
    let range_memo = computed(move || {
        let screen = store.selected_screen();
        field.slider_bounds(&screen)
    });

    settings_card_standalone(
        icon_kind,
        move || field_label(field, store),
        None::<SharedString>,
        dynamic(move || {
            let (s_min, s_max) = range_memo.get();
            let (min, max) = field.bounds();
            view()
                .flex_row()
                .items_center()
                .gap(px(12.0))
                .child(fluent_slider(
                    s_min as f64,
                    s_max as f64,
                    1.0,
                    156.0,
                    move || SharedString::from(field.name(store.t())),
                    move || {
                        let off = store.offset.get();
                        let val = if field == Field::X { off.0 } else { off.1 };
                        val.clamp(s_min, s_max) as f64
                    },
                    move |v| store.set_field(field, v.round() as i32),
                ))
                .child(fluent_number_box(
                    112.0,
                    min as f64,
                    max as f64,
                    1.0,
                    move || SharedString::from(field.name(store.t())),
                    move || {
                        let off = store.offset.get();
                        (if field == Field::X { off.0 } else { off.1 }) as f64
                    },
                    move |v| store.set_field(field, v.round() as i32),
                    move || {
                        let off = store.offset.get_untracked();
                        let cur = if field == Field::X { off.0 } else { off.1 };
                        store.set_field(field, cur - 1);
                    },
                    move || {
                        let off = store.offset.get_untracked();
                        let cur = if field == Field::X { off.0 } else { off.1 };
                        store.set_field(field, cur + 1);
                    },
                ))
        }),
    )
}

/// Indented `SettingsExpander`-style sub-row with a fluent double-ring slider + number box.
pub fn field_slider_sub_row(store: AppStore, field: Field) -> impl IntoElement {
    settings_sub_row(
        move || field_label(field, store),
        None::<SharedString>,
        style_slider_and_number(field, store, 148.0),
    )
}

/// WinUI 3 color chip button (`ControlFillColorDefault`, swatch + hex code) opening Fluent ColorPicker.
pub fn color_chip_button(
    color_rgb: impl Fn() -> u32 + Copy + 'static,
    a11y: impl Fn() -> SharedString + 'static,
    on_press: impl Fn() + 'static,
) -> impl IntoElement {
    let (x1, y1, x2, y2) = FAST_OUT_SLOW_IN;
    button()
        .group()
        .accessibility_label(move || Some(a11y()))
        .h(px(CONTROL_HEIGHT))
        .px(px(10.0))
        .rounded(px(CONTROL_CORNER_RADIUS))
        .flex_row()
        .items_center()
        .gap(px(8.0))
        .bg(FluentColors::control_default())
        .border(px(1.0))
        .border_color(FluentColors::control_stroke_default())
        .border_t_color(FluentColors::elevation_border_top())
        .border_b_color(FluentColors::elevation_border_bottom())
        .transition_colors()
        .duration(DURATION_FASTER_MS)
        .ease_bezier(x1, y1, x2, y2)
        .hover(|s| s.bg(FluentColors::control_secondary()))
        .active(|s| {
            s.bg(FluentColors::control_tertiary())
                .border_t_color(FluentColors::control_stroke_default())
                .border_b_color(FluentColors::control_stroke_default())
        })
        .focus_visible(|s| {
            s.ring(px(2.0))
                .ring_color(FluentColors::focus_stroke_outer())
                .ring_offset(px(1.0))
                .ring_offset_color(FluentColors::focus_stroke_inner())
        })
        .on_press(move |_: &()| on_press())
        .child(
            view()
                .size(px(14.0))
                .rounded(px(3.0))
                .border(px(1.0))
                .border_color(FluentColors::control_stroke_secondary())
                .bg(move || rgb(color_rgb())),
        )
        .child(
            text(move || SharedString::from(format!("#{:06X}", color_rgb())))
                .text_size(px(TYPE_CAPTION))
                .text_color(FluentColors::text_primary())
                .group_active(|s| s.text_color(FluentColors::text_secondary())),
        )
}
