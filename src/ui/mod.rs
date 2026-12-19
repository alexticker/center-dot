//! Pure NSH WinUI 3 `NavigationView` settings shell for CenterDot.
mod controls;
mod crosshair;
mod display;
mod general;
mod presets;
mod preview;
pub mod store;

use crate::{OPEN_ON_LAUNCH, platform::overlay_service::OverlayService, update};
use center_dot::config::{Shortcut, ThemeMode};
use fluent_tray::{MenuItem, Theme as TrayTheme, Tray, TrayConfig, TrayEvent, TrayIcon};
use fluent_ui::{
    ColorPickerLabels, FluentColors, FluentIcon, NavItemSpec, accent_button, color_picker_dialog,
    content_dialog_host, content_surface, navigation_pane, page_container,
    theme::geometry::{TYPE_CAPTION, TYPE_SMALL_CAPTION, TYPE_TITLE},
    title_bar, toggle_switch,
};
use nsh_core::{
    KeyEvent,
    desktop::{
        Backdrop, QuitMode, TitleBarControls, TitleBarOptions, TitleBarStyle, WindowAttributes,
        WindowKind, WindowPosition,
    },
    element::{AdaptiveColor, FontWeight, desktop, set_color_scheme, spawn},
    geometry::{Size, px},
    platform::Appearance,
    prelude::*,
};
use presets::PresetModal;
use preview::{PreviewScale, StageBackdrop};
use std::sync::atomic::Ordering;
use store::{AppStore, ColorTarget};

pub const WIDTH: i32 = 900;
pub const HEIGHT: i32 = 680;
pub const MIN_WIDTH: i32 = 720;
pub const MIN_HEIGHT: i32 = 500;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Mark,
    Presets,
    Display,
    General,
}

fn to_appearance(mode: ThemeMode) -> Appearance {
    match mode {
        ThemeMode::System => Appearance::System,
        ThemeMode::Dark => Appearance::Dark,
        ThemeMode::Light => Appearance::Light,
    }
}

fn to_tray_theme(mode: ThemeMode) -> TrayTheme {
    match mode {
        ThemeMode::System => TrayTheme::System,
        ThemeMode::Dark => TrayTheme::Dark,
        ThemeMode::Light => TrayTheme::Light,
    }
}

fn build_tray_config(
    english: bool,
    visible: bool,
    shortcut: Option<Shortcut>,
    theme: ThemeMode,
) -> TrayConfig {
    let tr = |zh: &'static str, en: &'static str| if english { en } else { zh };
    let tooltip = if visible {
        tr("CenterDot · 准星已显示", "CenterDot · Visible")
    } else {
        tr("CenterDot · 准星已隐藏", "CenterDot · Hidden")
    };
    let mut toggle = MenuItem::action(
        "toggle",
        if visible {
            tr("隐藏准星", "Hide crosshair")
        } else {
            tr("显示准星", "Show crosshair")
        },
    )
    .icon(if visible { "\u{ED1A}" } else { "\u{E7B3}" });
    if let Some(sc) = shortcut {
        toggle = toggle.shortcut(sc.label().replace(" + ", "+"));
    }
    let icon = if visible {
        TrayIcon::AdaptiveResource { light: 1, dark: 2 }
    } else {
        TrayIcon::AdaptiveResource { light: 3, dark: 4 }
    };
    TrayConfig {
        tooltip: tooltip.to_owned(),
        icon,
        theme: to_tray_theme(theme),
        items: vec![
            toggle,
            MenuItem::action("settings", tr("打开设置", "Open settings")).icon("\u{E713}"),
            MenuItem::separator(),
            MenuItem::action("quit", tr("退出", "Quit")).icon("\u{E7E8}"),
        ],
    }
}

#[component]
pub fn CenterDotApp() -> impl IntoElement {
    let open_on_launch = OPEN_ON_LAUNCH.swap(false, Ordering::Relaxed);
    let store = AppStore::init(open_on_launch);

    desktop::set_quit_mode(QuitMode::Explicit);

    desktop::on_reopen(move || {
        store.reveal_window();
    });

    desktop::on_app_quit(move || async move {
        store.flush_save();
        if let Some(svc) = Tray::global() {
            svc.stop();
        }
        if let Some(svc) = OverlayService::global() {
            svc.stop();
        }
    });

    // Native Windows 11 system tray icon + WinUI 3 Acrylic `MenuFlyout` (`fluent-tray`).
    let init_tray = build_tray_config(
        store.english.get_untracked(),
        store.visible.get_untracked(),
        store.shortcut.get_untracked(),
        store.theme.get_untracked(),
    );
    let (tray_svc, tray_rx) = Tray::start(init_tray);
    spawn(async move {
        while let Some(ev) = tray_rx.next().await {
            match ev {
                TrayEvent::Click => store.reveal_window(),
                TrayEvent::MenuAction(id) => match id.as_str() {
                    "toggle" => store.toggle_visible(),
                    "settings" => store.reveal_window(),
                    "quit" => store.quit(),
                    _ => {}
                },
            }
        }
    });

    // Each side-effect subscribes strictly to its own fine-grained signal.
    effect(move || {
        set_color_scheme(to_appearance(store.theme.get()));
    });

    effect(move || {
        let shortcut = store.shortcut.get();
        desktop::unregister_all_global_shortcuts();
        if let Some(sc) = shortcut {
            let ks = sc.nsh_keystroke();
            let ans = desktop::register_global_shortcut(&ks, move || {
                store.toggle_visible();
            });
            spawn(async move {
                let ok = ans.await;
                store.key_ok.set(ok);
            });
        } else {
            store.key_ok.set(true);
        }
    });

    effect(move || {
        tray_svc.sync(build_tray_config(
            store.english.get(),
            store.visible.get(),
            store.shortcut.get(),
            store.theme.get(),
        ));
    });

    let mut tb = TitleBarOptions::default();
    tb.style = TitleBarStyle::Hidden;
    tb.controls = TitleBarControls::System;
    tb.height = Some(px(fluent_ui::theme::geometry::TITLE_BAR_HEIGHT));

    let mut attrs = WindowAttributes::default();
    attrs.title_bar = Some(tb);
    attrs.backdrop = Some(Backdrop::Window);
    attrs.min_size = Some(Some(Size::new(px(MIN_WIDTH as f32), px(MIN_HEIGHT as f32))));
    attrs.close_on_press = Some(false);

    desktop::window()
        .id("settings.winui")
        .kind(WindowKind::Normal)
        .title("CenterDot")
        .default_size(Size::new(px(WIDTH as f32), px(HEIGHT as f32)))
        .default_position(WindowPosition::Center)
        .restore_bounds(true)
        .attributes(attrs)
        .open(move || store.window_open.get())
        .on_close_press(move |_| store.hide_window())
        .content(move || {
            let win = desktop::current_window();
            let last_seq = stored(store.reveal_seq.get_untracked());
            let win_reveal = win.clone();
            effect(move || {
                let seq = store.reveal_seq.get();
                if last_seq.replace(seq) != seq {
                    win_reveal.show();
                    win_reveal.focus();
                }
            });

            win.on_focus_change(move |focused| {
                if !focused && store.recording.get_untracked() {
                    store.recording.set(false);
                }
            });

            render_fluent_shell(store)
        })
}

fn render_fluent_shell(store: AppStore) -> impl IntoElement {
    let page = signal(Page::Mark);
    let backdrop = signal(StageBackdrop::Dark);
    let scale = signal(PreviewScale::X2);
    let modal_state = signal(Option::<PresetModal>::None);

    on_key("Escape", move |_| {
        if store.recording.get_untracked() {
            store.recording.set(false);
        } else if store.color_modal.get_untracked().is_some() {
            store.color_modal.set(None);
        } else if modal_state.get_untracked().is_some() {
            modal_state.set(None);
        } else {
            store.hide_window();
        }
    });

    for (keys, target) in [
        (["Ctrl+1", "Alt+1"], Page::Mark),
        (["Ctrl+2", "Alt+2"], Page::Presets),
        (["Ctrl+3", "Alt+3"], Page::Display),
        (["Ctrl+4", "Alt+4"], Page::General),
    ] {
        for k in keys {
            on_key(k, move |_| {
                if !store.recording.get_untracked() {
                    page.set(target);
                }
            });
        }
    }

    let nav_items = vec![
        NavItemSpec {
            value: Page::Mark,
            test_id: "nav-mark",
            icon: FluentIcon::Crosshair,
            label: Box::new(move || SharedString::from(store.tr("准星", "Crosshair"))),
            badge: None,
        },
        NavItemSpec {
            value: Page::Presets,
            test_id: "nav-presets",
            icon: FluentIcon::Star,
            label: Box::new(move || SharedString::from(store.tr("预设", "Presets"))),
            badge: None,
        },
        NavItemSpec {
            value: Page::Display,
            test_id: "nav-display",
            icon: FluentIcon::Monitor,
            label: Box::new(move || SharedString::from(store.tr("显示器", "Display"))),
            badge: None,
        },
        NavItemSpec {
            value: Page::General,
            test_id: "nav-general",
            icon: FluentIcon::Settings,
            label: Box::new(move || SharedString::from(store.tr("常规", "General"))),
            badge: Some(Box::new(move || {
                matches!(store.update_state.get(), update::State::Available(_))
            })),
        },
    ];

    let pane_footer = view()
        .px(px(16.0))
        .py(px(14.0))
        .gap(px(4.0))
        .child(
            view()
                .flex_row()
                .items_center()
                .gap(px(8.0))
                .child(
                    view()
                        .size(px(7.0))
                        .rounded_full()
                        .flex_shrink(0.0)
                        .bg(move || {
                            if !store.saved.get() || !store.key_ok.get() || !store.overlay_ok.get()
                            {
                                FluentColors::caution()
                            } else if store.visible.get() {
                                FluentColors::success()
                            } else {
                                FluentColors::text_tertiary()
                            }
                        }),
                )
                .child(
                    text(move || {
                        SharedString::from(if !store.saved.get() {
                            store.tr("保存失败", "Save failed")
                        } else if !store.overlay_ok.get() {
                            store.tr("显示失败", "Display error")
                        } else if !store.key_ok.get() {
                            store.tr("快捷键不可用", "Key unavailable")
                        } else if store.visible.get() {
                            store.tr("准星已显示", "Visible")
                        } else {
                            store.tr("准星已隐藏", "Hidden")
                        })
                    })
                    .text_size(px(TYPE_CAPTION))
                    .text_color(FluentColors::text_primary()),
                ),
        )
        .child(dynamic(move || {
            if let Some(sc) = store.shortcut.get() {
                text(SharedString::from(sc.label()))
                    .text_size(px(TYPE_SMALL_CAPTION))
                    .text_color(FluentColors::text_secondary())
                    .pl(px(15.0))
                    .into_element()
            } else {
                view().into_element()
            }
        }));

    let nav = navigation_pane(
        nav_items,
        move || page.get(),
        move |p| page.set(p),
        pane_footer,
    );

    let page_header = view()
        .px(px(28.0))
        .pt(px(20.0))
        .pb(px(14.0))
        .flex_row()
        .items_center()
        .justify_between()
        .flex_shrink(0.0)
        .child(
            text(move || {
                SharedString::from(match page.get() {
                    Page::Mark => store.tr("准星", "Crosshair"),
                    Page::Presets => store.tr("预设", "Presets"),
                    Page::Display => store.tr("显示器", "Display"),
                    Page::General => store.tr("常规", "General"),
                })
            })
            .text_size(px(TYPE_TITLE))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(FluentColors::text_primary()),
        )
        .child(dynamic(move || match page.get() {
            Page::Mark => toggle_switch(
                move || store.visible.get(),
                move || {
                    SharedString::from(if store.visible.get() {
                        store.tr("隐藏准星", "Hide crosshair")
                    } else {
                        store.tr("显示准星", "Show crosshair")
                    })
                },
                Some(move || {
                    SharedString::from(if store.visible.get() {
                        store.tr("显示准星", "Showing")
                    } else {
                        store.tr("已隐藏", "Hidden")
                    })
                }),
                move |_| store.toggle_visible(),
            )
            .into_element(),
            Page::Presets => accent_button(
                move || SharedString::from(store.tr("保存当前准星", "Save current")),
                false,
                move || {
                    modal_state.set(Some(PresetModal::Edit {
                        index: None,
                        initial: String::new(),
                    }));
                },
            )
            .into_element(),
            Page::Display | Page::General => view().into_element(),
        }));

    let content_area = content_surface()
        .child(page_header)
        .child(when(
            move || page.get() == Page::Mark,
            move || {
                page_container(
                    view()
                        .px(px(28.0))
                        .pb(px(14.0))
                        .child(preview::live_preview_card(store, backdrop, scale)),
                )
            },
        ))
        .child(
            scroll()
                .flex_1()
                .min_h(px(0.0))
                .child(view().px(px(28.0)).pb(px(28.0)).child(dynamic(move || {
                    match page.get() {
                        Page::Mark => page_container(crosshair::crosshair_page(store, move || {
                            modal_state.set(Some(PresetModal::Edit {
                                index: None,
                                initial: String::new(),
                            }));
                        }))
                        .into_element(),
                        Page::Presets => {
                            page_container(presets::presets_page(store, modal_state)).into_element()
                        }
                        Page::Display => {
                            page_container(display::display_page(store)).into_element()
                        }
                        Page::General => {
                            page_container(general::general_page(store)).into_element()
                        }
                    }
                }))),
        );

    let color_picker_overlay = content_dialog_host(
        move || store.color_modal.get(),
        move |(target, initial)| {
            let english = store.english.get_untracked();
            let tr = |zh: &'static str, en: &'static str| if english { en } else { zh };
            let title = SharedString::from(match target {
                ColorTarget::Main => tr("选择主色", "Choose main color"),
                ColorTarget::Outline => tr("选择描边颜色", "Choose outline color"),
                ColorTarget::Center => tr("选择中心点颜色", "Choose center dot color"),
            });
            let apply_label = SharedString::from(tr("应用", "Apply"));
            let cancel_label = SharedString::from(tr("取消", "Cancel"));
            let labels = if english {
                ColorPickerLabels::en()
            } else {
                ColorPickerLabels::zh_cn()
            };
            color_picker_dialog(
                title,
                initial,
                apply_label,
                cancel_label,
                labels,
                move |picked| {
                    store.set_color(target, picked);
                    store.color_modal.set(None);
                },
                move || store.color_modal.set(None),
            )
            .into_element()
        },
    );

    view()
        .test_id("centerdot-root")
        .relative()
        .flex_1()
        .flex_col()
        .bg(AdaptiveColor::TRANSPARENT)
        .on_key_down(move |e: &KeyEvent| {
            if !store.recording.get_untracked() || e.repeat {
                return;
            }
            if e.key == "Escape" {
                store.recording.set(false);
                return;
            }
            if matches!(
                e.key.as_str(),
                "Control" | "Alt" | "Shift" | "Meta" | "AltGraph"
            ) {
                return;
            }
            if let Some(sc) = Shortcut::from_nsh_key(
                &e.key,
                &e.code,
                e.modifiers.ctrl,
                e.modifiers.alt,
                e.modifiers.shift,
            ) {
                store.set_shortcut(Some(sc));
            }
        })
        .child(title_bar("CenterDot"))
        .child(
            view()
                .flex_1()
                .min_h(px(0.0))
                .flex_row()
                .bg(AdaptiveColor::TRANSPARENT)
                .child(nav)
                .child(content_area),
        )
        .child(presets::preset_modal_overlay(
            store,
            modal_state,
            move || {
                page.set(Page::Presets);
            },
        ))
        .child(color_picker_overlay)
}

#[cfg(test)]
mod tests;
