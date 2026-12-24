//! Crosshair settings page wired to fine-grained `AppStore` signals.
use super::{
    controls::{color_chip_button, field_slider_row, field_slider_sub_row},
    icons::CenterDotIcon,
    store::{AppStore, ColorTarget, Field},
};
use center_dot::config::{COLORS, Shape};
use fluent_ui::{
    ButtonVariant, FluentColors, accent_button, divider, fluent_button, section_header, segmented,
    settings_card, settings_card_standalone, settings_group, settings_stack, settings_sub_row,
    toggle_switch,
    tokens::{DURATION_FASTER_MS, FAST_OUT_SLOW_IN},
};
use nsh_base::button;
use nsh_core::{color::rgb, element::AdaptiveColor, geometry::px, prelude::*};

pub fn crosshair_page(
    store: AppStore,
    on_open_save_preset: impl Fn() + Clone + 'static,
) -> impl IntoElement {
    let (x1, y1, x2, y2) = FAST_OUT_SLOW_IN;
    let shape_memo = computed(move || store.style.get().shape);
    let outline_on = computed(move || store.style.get().outline_enabled);
    let cross_dot_on = computed(move || store.style.get().cross.dot);
    let dot_custom_color = computed(move || store.style.get().cross.dot_color.is_some());

    let shape_row = settings_card_standalone(
        CenterDotIcon::Shapes,
        move || SharedString::from(store.t().label_style),
        None::<SharedString>,
        dynamic(move || {
            let s = store.t();
            let items = vec![
                (SharedString::from(s.shape_dot), Shape::Dot),
                (SharedString::from(s.shape_ring), Shape::Ring),
                (SharedString::from(s.shape_cross), Shape::Cross),
                (SharedString::from(s.shape_bullseye), Shape::Bullseye),
            ];
            segmented(items, move || shape_memo.get(), move |s| store.set_shape(s))
        }),
    );

    let main_color = computed(move || store.style.get().color);
    let mut color_controls = view().flex_row().items_center().gap(px(6.0));
    for &c in &COLORS {
        let active = move || main_color.get() == c;
        color_controls = color_controls.child(
            button()
                .accessibility_label(SharedString::from(format!("#{c:06X}")))
                .size(px(24.0))
                .rounded_full()
                .items_center()
                .justify_center()
                .p(px(2.0))
                .border(px(2.0))
                .border_color(move || {
                    if active() {
                        FluentColors::text_primary()
                    } else {
                        AdaptiveColor::TRANSPARENT
                    }
                })
                .transition()
                .duration(DURATION_FASTER_MS)
                .ease_bezier(x1, y1, x2, y2)
                .hover(|s| s.scale(1.12))
                .active(|s| s.scale(0.92))
                .focus_visible(|s| {
                    s.ring(px(2.0))
                        .ring_color(FluentColors::focus_stroke_outer())
                        .ring_offset(px(1.0))
                        .ring_offset_color(FluentColors::focus_stroke_inner())
                })
                .on_press(move |_: &()| store.set_color(ColorTarget::Main, c))
                .child(
                    view()
                        .size(px(16.0))
                        .rounded_full()
                        .border(px(1.0))
                        .border_color(FluentColors::control_stroke_secondary())
                        .bg(rgb(c)),
                ),
        );
    }
    color_controls = color_controls.child(view().ml(px(4.0)).child(fluent_button(
        ButtonVariant::Standard,
        move || SharedString::from(store.t().custom),
        false,
        move || store.open_color_picker(ColorTarget::Main),
    )));

    let color_row = settings_card_standalone(
        CenterDotIcon::Color,
        move || SharedString::from(store.t().label_main_color),
        None::<SharedString>,
        color_controls,
    );

    let appearance_group = settings_stack()
        .child(shape_row)
        .child(color_row)
        .child(field_slider_row(
            store,
            CenterDotIcon::Contrast,
            Field::Opacity,
        ))
        .child(when(
            move || shape_memo.get() != Shape::Cross,
            move || field_slider_row(store, CenterDotIcon::Length, Field::Size),
        ));

    let cross_sections = when(
        move || shape_memo.get() == Shape::Cross,
        move || {
            let geometry_group = settings_stack()
                .child(field_slider_row(store, CenterDotIcon::Length, Field::Arm))
                .child(field_slider_row(
                    store,
                    CenterDotIcon::LineWeight,
                    Field::Thickness,
                ))
                .child(field_slider_row(store, CenterDotIcon::Gap, Field::Gap))
                .child(settings_card_standalone(
                    CenterDotIcon::Tee,
                    move || SharedString::from(store.t().label_t_shape),
                    Some(move || SharedString::from(store.t().desc_t_shape)),
                    toggle_switch(
                        move || store.style.get().cross.tee,
                        move || SharedString::from(store.t().label_t_shape),
                        Some(move || {
                            SharedString::from(store.t().on_off(store.style.get().cross.tee))
                        }),
                        move |_| store.mutate_style(|s| s.cross.tee = !s.cross.tee),
                    ),
                ));

            let center_dot_group = settings_group()
                .child(settings_card(
                    CenterDotIcon::Bullseye,
                    move || SharedString::from(store.t().label_center_dot),
                    Some(move || SharedString::from(store.t().desc_center_dot)),
                    toggle_switch(
                        move || cross_dot_on.get(),
                        move || SharedString::from(store.t().label_center_dot),
                        Some(move || SharedString::from(store.t().on_off(cross_dot_on.get()))),
                        move |_| store.mutate_style(|s| s.cross.dot = !s.cross.dot),
                    ),
                ))
                .child(when(
                    move || cross_dot_on.get(),
                    move || {
                        view()
                            .child(divider())
                            .child(field_slider_sub_row(store, Field::Diameter))
                            .child(divider())
                            .child(settings_sub_row(
                                move || SharedString::from(store.t().label_match_main_color),
                                None::<SharedString>,
                                toggle_switch(
                                    move || !dot_custom_color.get(),
                                    move || SharedString::from(store.t().label_match_main_color),
                                    Some(move || {
                                        SharedString::from(
                                            store.t().on_off(!dot_custom_color.get()),
                                        )
                                    }),
                                    move |_| {
                                        store.mutate_style(|s| {
                                            if s.cross.dot_color.is_some() {
                                                s.cross.dot_color = None;
                                            } else {
                                                s.cross.dot_color = Some(s.color);
                                            }
                                        });
                                    },
                                ),
                            ))
                            .child(when(
                                move || dot_custom_color.get(),
                                move || {
                                    view().child(divider()).child(settings_sub_row(
                                        move || {
                                            SharedString::from(store.t().label_center_dot_color)
                                        },
                                        None::<SharedString>,
                                        color_chip_button(
                                            move || {
                                                let s = store.style.get();
                                                s.cross.dot_color.unwrap_or(s.color)
                                            },
                                            move || {
                                                SharedString::from(store.t().label_center_dot_color)
                                            },
                                            move || store.open_color_picker(ColorTarget::Center),
                                        ),
                                    ))
                                },
                            ))
                    },
                ));

            view()
                .gap(px(8.0))
                .child(
                    view()
                        .child(section_header(move || {
                            SharedString::from(store.t().section_cross_geometry)
                        }))
                        .child(geometry_group),
                )
                .child(
                    view()
                        .child(section_header(move || {
                            SharedString::from(store.t().section_center_dot)
                        }))
                        .child(center_dot_group),
                )
        },
    );

    let outline_group = settings_group()
        .child(settings_card(
            CenterDotIcon::Border,
            move || SharedString::from(store.t().label_outline),
            Some(move || SharedString::from(store.t().desc_outline)),
            toggle_switch(
                move || outline_on.get(),
                move || SharedString::from(store.t().label_outline),
                Some(move || SharedString::from(store.t().on_off(outline_on.get()))),
                move |_| store.mutate_style(|s| s.outline_enabled = !s.outline_enabled),
            ),
        ))
        .child(when(
            move || outline_on.get(),
            move || {
                view()
                    .child(divider())
                    .child(field_slider_sub_row(store, Field::Outline))
                    .child(divider())
                    .child(settings_sub_row(
                        move || SharedString::from(store.t().label_outline_color),
                        None::<SharedString>,
                        color_chip_button(
                            move || store.style.get().outline_color,
                            move || SharedString::from(store.t().label_outline_color),
                            move || store.open_color_picker(ColorTarget::Outline),
                        ),
                    ))
            },
        ));

    let actions = view()
        .flex_row()
        .items_center()
        .justify_end()
        .gap(px(8.0))
        .pt(px(12.0))
        .child(fluent_button(
            ButtonVariant::Standard,
            move || SharedString::from(store.t().action_reset_style),
            false,
            move || store.reset_style(),
        ))
        .child(accent_button(
            move || SharedString::from(store.t().action_save_preset),
            false,
            on_open_save_preset,
        ));

    view()
        .gap(px(8.0))
        .child(
            view()
                .child(section_header(move || {
                    SharedString::from(store.t().section_appearance)
                }))
                .child(appearance_group),
        )
        .child(cross_sections)
        .child(
            view()
                .child(section_header(move || {
                    SharedString::from(store.t().section_outline)
                }))
                .child(outline_group),
        )
        .child(actions)
}
