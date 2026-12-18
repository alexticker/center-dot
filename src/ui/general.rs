//! General preferences page wired to fine-grained `AppStore` signals.
use super::store::AppStore;
use crate::update::{ARCH, Error, State, VERSION};
use center_dot::config::{Shortcut, ThemeMode};
use fluent_ui::{
    ButtonVariant, FluentColors, FluentIcon, InfoSeverity, accent_button, fluent_button, info_bar,
    motion::{DURATION_FASTER_MS, FAST_OUT_SLOW_IN},
    section_header, segmented, settings_card_standalone, settings_stack, shortcut_keys,
    theme::geometry::{CONTROL_CORNER_RADIUS, CONTROL_HEIGHT, TYPE_BODY},
    toggle_switch,
};
use nsh_base::button;
use nsh_core::{element::FontWeight, geometry::px, prelude::*};

pub fn general_page(store: AppStore) -> impl IntoElement {
    let (x1, y1, x2, y2) = FAST_OUT_SLOW_IN;

    let appearance_group = settings_stack()
        .child(settings_card_standalone(
            FluentIcon::Theme,
            move || SharedString::from(store.tr("应用主题", "App theme")),
            Some(move || {
                SharedString::from(store.tr(
                    "选择浅色、深色或跟随 Windows 设置",
                    "Choose light, dark, or match Windows",
                ))
            }),
            dynamic(move || {
                let english = store.english.get();
                let items = if english {
                    vec![
                        (SharedString::from("Light"), ThemeMode::Light),
                        (SharedString::from("Dark"), ThemeMode::Dark),
                        (SharedString::from("System"), ThemeMode::System),
                    ]
                } else {
                    vec![
                        (SharedString::from("浅色"), ThemeMode::Light),
                        (SharedString::from("深色"), ThemeMode::Dark),
                        (SharedString::from("跟随系统"), ThemeMode::System),
                    ]
                };
                segmented(
                    items,
                    move || store.theme.get(),
                    move |m| store.set_theme(m),
                )
            }),
        ))
        .child(settings_card_standalone(
            FluentIcon::Globe,
            move || SharedString::from(store.tr("语言", "Language")),
            None::<SharedString>,
            segmented(
                vec![
                    (SharedString::from("简体中文"), false),
                    (SharedString::from("English"), true),
                ],
                move || store.english.get(),
                move |en| store.set_english(en),
            ),
        ));

    let startup_group = settings_stack()
        .child(settings_card_standalone(
            FluentIcon::Power,
            move || SharedString::from(store.tr("开机自动启动", "Launch at sign-in")),
            None::<SharedString>,
            toggle_switch(
                move || store.launch.get(),
                move || SharedString::from(store.tr("开机自动启动", "Launch at sign-in")),
                Some(move || {
                    SharedString::from(if store.launch.get() {
                        store.tr("开", "On")
                    } else {
                        store.tr("关", "Off")
                    })
                }),
                move |_| store.toggle_launch(),
            ),
        ))
        .child(settings_card_standalone(
            FluentIcon::Eye,
            move || SharedString::from(store.tr("启动时显示准星", "Show on startup")),
            None::<SharedString>,
            toggle_switch(
                move || store.show_at_launch.get(),
                move || SharedString::from(store.tr("启动时显示准星", "Show on startup")),
                Some(move || {
                    SharedString::from(if store.show_at_launch.get() {
                        store.tr("开", "On")
                    } else {
                        store.tr("关", "Off")
                    })
                }),
                move |_| store.toggle_show_at_launch(),
            ),
        ));

    let recording = move || store.recording.get();
    let shortcut_controls = view()
        .flex_row()
        .items_center()
        .gap(px(6.0))
        .child(
            button()
                .accessibility_label(move || {
                    Some(SharedString::from(format!(
                        "{} {}",
                        store.tr("显示 / 隐藏准星", "Toggle overlay"),
                        if store.recording.get() {
                            store.tr("请按快捷键", "Press keys").to_owned()
                        } else {
                            store
                                .shortcut
                                .get()
                                .map(Shortcut::label)
                                .unwrap_or_default()
                        }
                    )))
                })
                .h(px(CONTROL_HEIGHT))
                .px(px(8.0))
                .rounded(px(CONTROL_CORNER_RADIUS))
                .items_center()
                .justify_center()
                .border(px(1.0))
                .bg(move || {
                    if recording() {
                        FluentColors::accent_subtle()
                    } else {
                        FluentColors::control_default()
                    }
                })
                .border_color(move || {
                    if recording() {
                        FluentColors::accent_default()
                    } else {
                        FluentColors::control_stroke_default()
                    }
                })
                .border_b_color(move || {
                    if recording() {
                        FluentColors::accent_default()
                    } else {
                        FluentColors::control_stroke_secondary()
                    }
                })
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
                .on_press(move |_: &()| store.recording.set(!store.recording.get_untracked()))
                .child(dynamic(move || {
                    if store.recording.get() {
                        text(SharedString::from(store.tr("请按快捷键…", "Press keys…")))
                            .text_size(px(TYPE_BODY - 1.0))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(FluentColors::accent_default)
                            .into_element()
                    } else if let Some(sc) = store.shortcut.get() {
                        shortcut_keys(sc.label()).into_element()
                    } else {
                        text(SharedString::from(store.tr("设置快捷键", "Set shortcut")))
                            .text_size(px(TYPE_BODY - 1.0))
                            .text_color(FluentColors::text_secondary())
                            .px(px(4.0))
                            .into_element()
                    }
                })),
        )
        .child(fluent_button(
            ButtonVariant::Standard,
            move || SharedString::from(store.tr("清除", "Clear")),
            false,
            move || store.set_shortcut(None),
        ))
        .child(fluent_button(
            ButtonVariant::Standard,
            move || SharedString::from(store.tr("恢复默认", "Reset")),
            false,
            move || store.set_shortcut(Some(Shortcut::default())),
        ));

    let shortcut_group = settings_card_standalone(
        FluentIcon::Keyboard,
        move || SharedString::from(store.tr("显示 / 隐藏准星", "Toggle overlay")),
        None::<SharedString>,
        shortcut_controls,
    );

    let update_group = settings_stack()
        .child(settings_card_standalone(
            FluentIcon::Sync,
            move || SharedString::from(store.tr("启动时检查更新", "Check at launch")),
            Some(move || {
                SharedString::from(store.tr(
                    "仅检查正式版本，安装前会先询问",
                    "Check for stable releases. You choose when to install.",
                ))
            }),
            toggle_switch(
                move || store.auto_check_updates.get(),
                move || SharedString::from(store.tr("启动时检查更新", "Check at launch")),
                Some(move || {
                    SharedString::from(if store.auto_check_updates.get() {
                        store.tr("开", "On")
                    } else {
                        store.tr("关", "Off")
                    })
                }),
                move |_| store.toggle_auto_check_updates(),
            ),
        ))
        .child(settings_card_standalone(
            FluentIcon::Info,
            SharedString::from(format!("CenterDot v{VERSION} ({ARCH})")),
            Some(move || {
                let st = store.update_state.get();
                let msg = match &st {
                    State::Idle => store
                        .tr("从 GitHub 获取正式版本", "Stable releases on GitHub")
                        .into(),
                    State::Unpublished => store.tr("暂无正式版本", "No stable releases yet").into(),
                    State::Checking => store.tr("正在检查更新…", "Checking for updates…").into(),
                    State::Current => store.tr("已是最新版本", "You're up to date").into(),
                    State::Available(pkg) => {
                        format!(
                            "{} {}",
                            store.tr("发现新版本", "Update available"),
                            pkg.display_tag()
                        )
                    }
                    State::Downloading(percent) => {
                        format!("{} {percent}%", store.tr("正在下载", "Downloading"))
                    }
                    State::Failed(e) => match e {
                        Error::Network => {
                            store.tr("网络连接失败，请重试", "Connection failed. Try again.")
                        }
                        Error::RateLimit => store.tr(
                            "GitHub 请求过多，请稍后重试",
                            "GitHub rate limit reached. Try later.",
                        ),
                        Error::Missing => store.tr(
                            "缺少适用于此系统的安装文件",
                            "No compatible download found.",
                        ),
                        Error::Invalid => store.tr("版本信息无效", "Invalid release data."),
                        Error::Checksum => store.tr(
                            "无法验证文件，已停止更新",
                            "Verification failed. Update stopped.",
                        ),
                        Error::Install => store.tr(
                            "更新失败，请检查目录写入权限",
                            "Update failed. Check folder permissions.",
                        ),
                    }
                    .into(),
                };
                SharedString::from(msg)
            }),
            dynamic(move || {
                let st = store.update_state.get();
                let busy = matches!(st, State::Checking | State::Downloading(_));
                let available = matches!(st, State::Available(_));
                let label = SharedString::from(if available {
                    store.tr("更新并重启", "Update & restart")
                } else if busy {
                    store.tr("请稍候…", "Please wait…")
                } else {
                    store.tr("检查更新", "Check for updates")
                });
                if available {
                    accent_button(label, busy, move || store.run_update(true, false)).into_element()
                } else {
                    fluent_button(ButtonVariant::Standard, label, busy, move || {
                        store.run_update(false, false);
                    })
                    .into_element()
                }
            }),
        ));

    let quit_row = view()
        .flex_row()
        .items_center()
        .justify_end()
        .pt(px(8.0))
        .child(fluent_button(
            ButtonVariant::Standard,
            move || SharedString::from(store.tr("退出 CenterDot", "Quit CenterDot")),
            false,
            move || store.quit(),
        ));

    view()
        .gap(px(8.0))
        .child(
            view()
                .child(section_header(move || {
                    SharedString::from(store.tr("主题与语言", "Theme and language"))
                }))
                .child(appearance_group),
        )
        .child(
            view()
                .child(section_header(move || {
                    SharedString::from(store.tr("启动", "Startup"))
                }))
                .child(startup_group),
        )
        .child(
            view()
                .child(section_header(move || {
                    SharedString::from(store.tr("快捷键", "Shortcut"))
                }))
                .child(shortcut_group),
        )
        .child(when(
            move || !store.key_ok.get(),
            move || {
                info_bar(InfoSeverity::Warning, move || {
                    SharedString::from(store.tr(
                        "快捷键已被占用或不受支持，请重新设置。",
                        "Shortcut unavailable. Choose another one.",
                    ))
                })
            },
        ))
        .child(
            view()
                .child(section_header(move || {
                    SharedString::from(store.tr("关于与更新", "Updates"))
                }))
                .child(update_group),
        )
        .child(quit_row)
}
