//! Presets page with fine-grained reactivity & animated WinUI 3 `ContentDialog`.
use super::{preview::render_preset_thumbnail, store::AppStore};
use crate::platform::overlay_service::ScreenInfo;
use center_dot::{
    config::{Config, Preset, Shape, Style},
    mark::presets as builtin_presets,
};
use fluent_ui::{
    ButtonVariant, FluentColors, content_dialog, content_dialog_host, fluent_button,
    fluent_button_stretch, fluent_text_box,
    motion::{DURATION_FASTER_MS, FAST_OUT_SLOW_IN},
    section_header, settings_group, settings_stack, subtle_button,
    theme::geometry::{CONTROL_CORNER_RADIUS, CONTROL_HEIGHT, TYPE_BODY, TYPE_CAPTION},
};
use nsh_base::button;
use nsh_core::{
    element::{AdaptiveColor, FontWeight, dark as is_app_dark},
    geometry::px,
    prelude::*,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PresetModal {
    Edit {
        index: Option<usize>,
        initial: String,
    },
    Delete {
        index: usize,
        name: String,
    },
}

fn style_summary(style: &Style, english: bool) -> String {
    let shape = match style.shape {
        Shape::Dot => format!("{} {}px", if english { "Dot" } else { "圆点" }, style.size),
        Shape::Ring => format!(
            "{} {}px",
            if english { "Ring" } else { "空心圆" },
            style.size
        ),
        Shape::Bullseye => format!(
            "{} {}px",
            if english {
                "Ring + dot"
            } else {
                "圆环加点"
            },
            style.size
        ),
        Shape::Cross => {
            let c = &style.cross;
            let kind = if c.tee {
                "T"
            } else if english {
                "Cross"
            } else {
                "十字"
            };
            format!(
                "{kind} · {}×{} · {} {}",
                c.arm,
                c.thickness,
                if english { "gap" } else { "间隙" },
                c.gap
            )
        }
    };
    if style.outline_enabled {
        format!("{shape} · #{:06X}", style.color)
    } else {
        format!(
            "{shape} · {} · #{:06X}",
            if english { "no outline" } else { "无描边" },
            style.color
        )
    }
}

pub fn presets_page(store: AppStore, modal_state: Signal<Option<PresetModal>>) -> impl IntoElement {
    dynamic(move || {
        let user_presets = store.presets.get();
        let current_style = store.style.get();
        let english = store.english.get();
        let dark = is_app_dark();
        let screen = store.selected_screen();
        let tr = |zh: &'static str, en: &'static str| if english { en } else { zh };
        let builtins = builtin_presets::builtins(&Config {
            english,
            ..Default::default()
        });

        let mut root = view().gap(px(8.0));

        if !user_presets.is_empty() {
            let mut my_group = settings_stack();
            for (i, preset) in user_presets.iter().enumerate() {
                let is_active = current_style == preset.style;
                my_group = my_group.child(settings_group().child(preset_row(
                    dark,
                    i,
                    preset,
                    true,
                    is_active,
                    english,
                    &screen,
                    store,
                    modal_state,
                )));
            }
            root = root.child(
                view()
                    .child(section_header(SharedString::from(tr(
                        "我的预设",
                        "My presets",
                    ))))
                    .child(my_group),
            );
        }

        let offset = user_presets.len();
        let mut builtin_group = settings_stack();
        for (j, preset) in builtins.iter().enumerate() {
            let is_active = current_style == preset.style;
            builtin_group = builtin_group.child(settings_group().child(preset_row(
                dark,
                offset + j,
                preset,
                false,
                is_active,
                english,
                &screen,
                store,
                modal_state,
            )));
        }

        root.child(
            view()
                .child(section_header(SharedString::from(tr(
                    "内置预设",
                    "Built-in presets",
                ))))
                .child(builtin_group),
        )
    })
}

#[allow(clippy::too_many_arguments)]
fn preset_row(
    dark: bool,
    index: usize,
    preset: &Preset,
    custom: bool,
    active: bool,
    english: bool,
    screen: &ScreenInfo,
    store: AppStore,
    modal_state: Signal<Option<PresetModal>>,
) -> impl IntoElement {
    let (x1, y1, x2, y2) = FAST_OUT_SLOW_IN;
    let tr = |zh: &'static str, en: &'static str| if english { en } else { zh };
    let thumb = render_preset_thumbnail(&preset.style, screen, dark);
    let name = SharedString::from(preset.name.clone());
    let summary = SharedString::from(style_summary(&preset.style, english));
    let name_for_rename = preset.name.clone();
    let name_for_delete = preset.name.clone();
    let rename_label = SharedString::from(tr("重命名", "Rename"));
    let delete_label = SharedString::from(tr("删除", "Delete"));
    let apply_label = SharedString::from(tr("应用", "Apply"));
    let active_label = SharedString::from(tr("使用中", "In use"));

    let mut trailing = view()
        .flex_row()
        .items_center()
        .gap(px(6.0))
        .flex_shrink(0.0);
    if custom {
        trailing = trailing
            .child(subtle_button(rename_label, false, move || {
                modal_state.set(Some(PresetModal::Edit {
                    index: Some(index),
                    initial: name_for_rename.clone(),
                }));
            }))
            .child(
                button()
                    .group()
                    .h(px(CONTROL_HEIGHT))
                    .px(px(10.0))
                    .rounded(px(CONTROL_CORNER_RADIUS))
                    .bg(AdaptiveColor::TRANSPARENT)
                    .items_center()
                    .justify_center()
                    .transition_colors()
                    .duration(DURATION_FASTER_MS)
                    .ease_bezier(x1, y1, x2, y2)
                    .hover(|s| s.bg(FluentColors::critical_subtle()))
                    .active(|s| s.bg(FluentColors::critical_bg()))
                    .focus_visible(|s| {
                        s.ring(px(2.0))
                            .ring_color(FluentColors::focus_stroke_outer())
                            .ring_offset(px(1.0))
                            .ring_offset_color(FluentColors::focus_stroke_inner())
                    })
                    .on_press(move |_: &()| {
                        modal_state.set(Some(PresetModal::Delete {
                            index,
                            name: name_for_delete.clone(),
                        }));
                    })
                    .child(
                        text(delete_label)
                            .text_size(px(TYPE_BODY - 0.5))
                            .text_color(FluentColors::critical())
                            .group_active(|s| s.opacity(0.72)),
                    ),
            );
    }

    if active {
        trailing = trailing.child(
            view()
                .h(px(26.0))
                .px(px(10.0))
                .rounded(px(CONTROL_CORNER_RADIUS))
                .bg(FluentColors::accent_subtle())
                .items_center()
                .justify_center()
                .child(
                    text(active_label)
                        .text_size(px(TYPE_CAPTION))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(FluentColors::accent_default),
                ),
        );
    } else {
        trailing = trailing.child(fluent_button(
            ButtonVariant::Standard,
            apply_label,
            false,
            move || store.use_preset(index),
        ));
    }

    let mut row = view()
        .flex_row()
        .items_center()
        .justify_between()
        .px(px(16.0))
        .py(px(10.0))
        .transition_colors()
        .duration(DURATION_FASTER_MS)
        .ease_bezier(x1, y1, x2, y2);
    if active {
        row = row
            .bg(FluentColors::subtle_secondary())
            .hover(|s| s.bg(FluentColors::subtle_tertiary()));
    } else {
        row = row
            .bg(AdaptiveColor::TRANSPARENT)
            .hover(|s| s.bg(FluentColors::subtle_secondary()))
            .active(|s| s.bg(FluentColors::subtle_tertiary()));
    }

    row.child(
        button()
            .group()
            .flex_1()
            .flex_row()
            .items_center()
            .gap(px(14.0))
            .min_w(px(0.0))
            .pr(px(12.0))
            .rounded(px(CONTROL_CORNER_RADIUS))
            .focus_visible(|s| {
                s.ring(px(2.0))
                    .ring_color(FluentColors::focus_stroke_outer())
                    .ring_offset(px(1.0))
                    .ring_offset_color(FluentColors::focus_stroke_inner())
            })
            .on_press(move |_: &()| store.use_preset(index))
            .child(
                view()
                    .size(px(36.0))
                    .rounded(px(CONTROL_CORNER_RADIUS))
                    .border(px(1.0))
                    .border_color(FluentColors::card_stroke())
                    .overflow_hidden()
                    .flex_shrink(0.0)
                    .items_center()
                    .justify_center()
                    .bg(FluentColors::surface_preview())
                    .child(image(thumb).size(px(36.0))),
            )
            .child(
                view()
                    .flex_1()
                    .min_w(px(0.0))
                    .justify_center()
                    .child(
                        text(name)
                            .text_size(px(TYPE_BODY))
                            .font_weight(FontWeight::NORMAL)
                            .text_color(FluentColors::text_primary())
                            .group_active(|s| s.text_color(FluentColors::text_secondary()))
                            .truncate(),
                    )
                    .child(
                        text(summary)
                            .text_size(px(TYPE_CAPTION))
                            .text_color(FluentColors::text_secondary())
                            .truncate()
                            .mt(px(2.0)),
                    ),
            ),
    )
    .child(trailing)
}

pub fn preset_modal_overlay(
    store: AppStore,
    modal_state: Signal<Option<PresetModal>>,
    on_saved_new: impl Fn() + Clone + 'static,
) -> impl IntoElement {
    content_dialog_host(
        move || modal_state.get(),
        move |kind| {
            let english = store.english.get_untracked();
            let tr = |zh: &'static str, en: &'static str| if english { en } else { zh };
            let on_saved_new = on_saved_new.clone();

            match kind {
                PresetModal::Edit { index, initial } => {
                    let draft = signal(initial);
                    let error = signal(Option::<SharedString>::None);

                    let title = SharedString::from(if index.is_some() {
                        tr("重命名预设", "Rename preset")
                    } else {
                        tr("保存当前准星", "Save current crosshair")
                    });
                    let placeholder = tr("输入预设名称…", "Enter preset name…").to_owned();
                    let save_label = SharedString::from(tr("保存", "Save"));
                    let cancel_label = SharedString::from(tr("取消", "Cancel"));
                    let dup_err = SharedString::from(tr(
                        "请输入不重复的预设名称",
                        "Enter a unique preset name",
                    ));

                    let submit = move || {
                        let candidate = draft.get_untracked();
                        let trimmed = candidate.trim();
                        let presets = store.presets.get_untracked();
                        let valid = !trimmed.is_empty()
                            && !presets.iter().enumerate().any(|(i, p)| {
                                Some(i) != index && p.name.eq_ignore_ascii_case(trimmed)
                            });
                        if !valid {
                            error.set(Some(dup_err.clone()));
                            return;
                        }
                        store.save_preset(index, trimmed);
                        modal_state.set(None);
                        if index.is_none() {
                            on_saved_new();
                        }
                    };
                    let submit_enter = submit.clone();

                    let body = view()
                        .gap(px(8.0))
                        .child(fluent_text_box(
                            None,
                            24,
                            true,
                            Some(SharedString::from(placeholder)),
                            move || draft.get(),
                            move |v| {
                                draft.set(v.to_owned());
                                if error.get_untracked().is_some() {
                                    error.set(None);
                                }
                            },
                            Some(Box::new(move |_: &str| submit_enter())),
                        ))
                        .child(when(
                            move || error.get().is_some(),
                            move || {
                                text(move || error.get().unwrap_or_default())
                                    .text_size(px(TYPE_CAPTION))
                                    .text_color(FluentColors::critical())
                            },
                        ));

                    content_dialog(
                        title,
                        body,
                        fluent_button_stretch(ButtonVariant::Accent, save_label, false, submit),
                        fluent_button_stretch(
                            ButtonVariant::Standard,
                            cancel_label,
                            false,
                            move || modal_state.set(None),
                        ),
                    )
                    .into_element()
                }
                PresetModal::Delete { index, name } => {
                    let title = SharedString::from(tr("删除预设", "Delete preset"));
                    let body_text = SharedString::from(if english {
                        format!("Delete preset “{name}”?")
                    } else {
                        format!("确定删除预设「{name}」？")
                    });
                    let cancel_label = SharedString::from(tr("取消", "Cancel"));
                    let delete_label = SharedString::from(tr("删除", "Delete"));

                    content_dialog(
                        title,
                        text(body_text)
                            .text_size(px(TYPE_BODY))
                            .text_color(FluentColors::text_secondary()),
                        fluent_button_stretch(
                            ButtonVariant::Destructive,
                            delete_label,
                            false,
                            move || {
                                store.delete_preset(index);
                                modal_state.set(None);
                            },
                        ),
                        fluent_button_stretch(
                            ButtonVariant::Standard,
                            cancel_label,
                            false,
                            move || modal_state.set(None),
                        ),
                    )
                    .into_element()
                }
            }
        },
    )
}
