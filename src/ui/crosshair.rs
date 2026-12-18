//! Crosshair settings page wired to fine-grained `AppStore` signals.
use super::{
    controls::{color_chip_button, field_slider_row, field_slider_sub_row},
    store::{AppStore, ColorTarget, Field},
};
use center_dot::config::{COLORS, Shape};
use fluent_ui::{
    ButtonVariant, FluentColors, FluentIcon, accent_button, divider, fluent_button,
    motion::{DURATION_FASTER_MS, FAST_OUT_SLOW_IN},
    section_header, segmented, settings_card, settings_card_standalone, settings_group,
    settings_stack, settings_sub_row, toggle_switch,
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
        FluentIcon::Shapes,
        move || SharedString::from(store.tr("样式", "Style")),
        None::<SharedString>,
        dynamic(move || {
            let english = store.english.get();
            let items = if english {
                vec![
                    (SharedString::from("Dot"), Shape::Dot),
                    (SharedString::from("Ring"), Shape::Ring),
                    (SharedString::from("Cross"), Shape::Cross),
                    (SharedString::from("Ring + dot"), Shape::Bullseye),
                ]
            } else {
                vec![
                    (SharedString::from("圆点"), Shape::Dot),
                    (SharedString::from("空心圆"), Shape::Ring),
                    (SharedString::from("十字"), Shape::Cross),
                    (SharedString::from("圆环加点"), Shape::Bullseye),
                ]
            };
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
        move || SharedString::from(store.tr("自定义", "Custom")),
        false,
        move || store.open_color_picker(ColorTarget::Main),
    )));

    let color_row = settings_card_standalone(
        FluentIcon::Color,
        move || SharedString::from(store.tr("主色", "Color")),
        None::<SharedString>,
        color_controls,
    );

    let appearance_group = settings_stack()
        .child(shape_row)
        .child(color_row)
        .child(field_slider_row(
            store,
            FluentIcon::Contrast,
            Field::Opacity,
        ))
        .child(when(
            move || shape_memo.get() != Shape::Cross,
            move || field_slider_row(store, FluentIcon::Length, Field::Size),
        ));

    let cross_sections = when(
        move || shape_memo.get() == Shape::Cross,
        move || {
            let geometry_group = settings_stack()
                .child(field_slider_row(store, FluentIcon::Length, Field::Arm))
                .child(field_slider_row(
                    store,
                    FluentIcon::LineWeight,
                    Field::Thickness,
                ))
                .child(field_slider_row(store, FluentIcon::Gap, Field::Gap))
                .child(settings_card_standalone(
                    FluentIcon::Tee,
                    move || SharedString::from(store.tr("T 形", "T shape")),
                    Some(move || {
                        SharedString::from(store.tr("隐藏顶部准星臂", "Hide the top crosshair arm"))
                    }),
                    toggle_switch(
                        move || store.style.get().cross.tee,
                        move || SharedString::from(store.tr("T 形", "T shape")),
                        Some(move || {
                            SharedString::from(if store.style.get().cross.tee {
                                store.tr("开", "On")
                            } else {
                                store.tr("关", "Off")
                            })
                        }),
                        move |_| store.mutate_style(|s| s.cross.tee = !s.cross.tee),
                    ),
                ));

            let center_dot_group = settings_group()
                .child(settings_card(
                    FluentIcon::Bullseye,
                    move || SharedString::from(store.tr("中心点", "Center dot")),
                    Some(move || {
                        SharedString::from(
                            store.tr("在十字中心叠加圆点", "Add a dot at the center of the cross"),
                        )
                    }),
                    toggle_switch(
                        move || cross_dot_on.get(),
                        move || SharedString::from(store.tr("中心点", "Center dot")),
                        Some(move || {
                            SharedString::from(if cross_dot_on.get() {
                                store.tr("开", "On")
                            } else {
                                store.tr("关", "Off")
                            })
                        }),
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
                                move || {
                                    SharedString::from(store.tr("跟随主色", "Match main color"))
                                },
                                None::<SharedString>,
                                toggle_switch(
                                    move || !dot_custom_color.get(),
                                    move || {
                                        SharedString::from(store.tr("跟随主色", "Match main color"))
                                    },
                                    Some(move || {
                                        SharedString::from(if !dot_custom_color.get() {
                                            store.tr("开", "On")
                                        } else {
                                            store.tr("关", "Off")
                                        })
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
                                            SharedString::from(
                                                store.tr("中心点颜色", "Center dot color"),
                                            )
                                        },
                                        None::<SharedString>,
                                        color_chip_button(
                                            move || {
                                                let s = store.style.get();
                                                s.cross.dot_color.unwrap_or(s.color)
                                            },
                                            move || {
                                                SharedString::from(
                                                    store.tr("中心点颜色", "Center dot color"),
                                                )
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
                            SharedString::from(store.tr("十字几何", "Crosshair geometry"))
                        }))
                        .child(geometry_group),
                )
                .child(
                    view()
                        .child(section_header(move || {
                            SharedString::from(store.tr("中心点", "Center dot"))
                        }))
                        .child(center_dot_group),
                )
        },
    );

    let outline_group = settings_group()
        .child(settings_card(
            FluentIcon::Border,
            move || SharedString::from(store.tr("描边", "Outline")),
            Some(move || {
                SharedString::from(store.tr(
                    "提高在亮/暗画面下的对比度",
                    "Improves contrast over bright or dark scenes",
                ))
            }),
            toggle_switch(
                move || outline_on.get(),
                move || SharedString::from(store.tr("描边", "Outline")),
                Some(move || {
                    SharedString::from(if outline_on.get() {
                        store.tr("开", "On")
                    } else {
                        store.tr("关", "Off")
                    })
                }),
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
                        move || SharedString::from(store.tr("描边颜色", "Outline color")),
                        None::<SharedString>,
                        color_chip_button(
                            move || store.style.get().outline_color,
                            move || SharedString::from(store.tr("描边颜色", "Outline color")),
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
            move || SharedString::from(store.tr("恢复默认", "Reset style")),
            false,
            move || store.reset_style(),
        ))
        .child(accent_button(
            move || SharedString::from(store.tr("保存为预设", "Save preset")),
            false,
            on_open_save_preset,
        ));

    view()
        .gap(px(8.0))
        .child(
            view()
                .child(section_header(move || {
                    SharedString::from(store.tr("外观", "Appearance"))
                }))
                .child(appearance_group),
        )
        .child(cross_sections)
        .child(
            view()
                .child(section_header(move || {
                    SharedString::from(store.tr("描边", "Outline"))
                }))
                .child(outline_group),
        )
        .child(actions)
}
