//! General preferences page wired to fine-grained `AppStore` signals.
use super::{icons::CenterDotIcon, store::AppStore};
use crate::update::{ARCH, Error, State, VERSION};
use center_dot::{
    config::{Shortcut, ThemeMode},
    i18n::Locale,
};
use fluent_ui::{
    ButtonVariant, ComboBoxOption, FluentColors, InfoSeverity, accent_button, combo_box_sized,
    fluent_button, info_bar, section_header, segmented, settings_card_standalone, settings_stack,
    shortcut_keys, toggle_switch,
    tokens::{
        CONTROL_CORNER_RADIUS, CONTROL_HEIGHT, DURATION_FASTER_MS, FAST_OUT_SLOW_IN, TYPE_BODY,
    },
};
use nsh_base::button;
use nsh_core::{element::FontWeight, geometry::px, prelude::*};

pub fn general_page(store: AppStore) -> impl IntoElement {
    let (x1, y1, x2, y2) = FAST_OUT_SLOW_IN;

    let language_combo = combo_box_sized(
        148.0,
        move || {
            Locale::ALL
                .iter()
                .map(|loc| ComboBoxOption::new(loc.code(), loc.native_name()))
                .collect()
        },
        move || SharedString::from(store.locale.get().code()),
        move || SharedString::from(store.t().label_language),
        || {},
        move |code| {
            if let Some(loc) = Locale::from_code(code.as_ref()) {
                store.set_locale(loc);
            }
        },
    );

    let appearance_group = settings_stack()
        .child(settings_card_standalone(
            CenterDotIcon::Theme,
            move || SharedString::from(store.t().label_app_theme),
            Some(move || SharedString::from(store.t().desc_app_theme)),
            dynamic(move || {
                let s = store.t();
                let items = vec![
                    (SharedString::from(s.theme_light), ThemeMode::Light),
                    (SharedString::from(s.theme_dark), ThemeMode::Dark),
                    (SharedString::from(s.theme_system), ThemeMode::System),
                ];
                segmented(
                    items,
                    move || store.theme.get(),
                    move |m| store.set_theme(m),
                )
            }),
        ))
        .child(settings_card_standalone(
            CenterDotIcon::Globe,
            move || SharedString::from(store.t().label_language),
            None::<SharedString>,
            language_combo,
        ));

    let startup_group = settings_stack()
        .child(settings_card_standalone(
            CenterDotIcon::Power,
            move || SharedString::from(store.t().label_launch_at_signin),
            None::<SharedString>,
            toggle_switch(
                move || store.launch.get(),
                move || SharedString::from(store.t().label_launch_at_signin),
                Some(move || SharedString::from(store.t().on_off(store.launch.get()))),
                move |_| store.toggle_launch(),
            ),
        ))
        .child(settings_card_standalone(
            CenterDotIcon::Eye,
            move || SharedString::from(store.t().label_show_on_startup),
            None::<SharedString>,
            toggle_switch(
                move || store.show_at_launch.get(),
                move || SharedString::from(store.t().label_show_on_startup),
                Some(move || SharedString::from(store.t().on_off(store.show_at_launch.get()))),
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
                    let s = store.t();
                    Some(SharedString::from(format!(
                        "{} {}",
                        s.label_toggle_overlay,
                        if store.recording.get() {
                            s.shortcut_press_keys_a11y.to_owned()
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
                .border_t_color(move || {
                    if recording() {
                        FluentColors::accent_default()
                    } else {
                        FluentColors::elevation_border_top()
                    }
                })
                .border_b_color(move || {
                    if recording() {
                        FluentColors::accent_default()
                    } else {
                        FluentColors::elevation_border_bottom()
                    }
                })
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
                .on_press(move |_: &()| store.recording.set(!store.recording.get_untracked()))
                .child(dynamic(move || {
                    let s = store.t();
                    if store.recording.get() {
                        text(SharedString::from(s.shortcut_press_keys))
                            .text_size(px(TYPE_BODY - 1.0))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(FluentColors::accent_default)
                            .into_element()
                    } else if let Some(sc) = store.shortcut.get() {
                        shortcut_keys(sc.label()).into_element()
                    } else {
                        text(SharedString::from(s.shortcut_set))
                            .text_size(px(TYPE_BODY - 1.0))
                            .text_color(FluentColors::text_secondary())
                            .px(px(4.0))
                            .into_element()
                    }
                })),
        )
        .child(fluent_button(
            ButtonVariant::Standard,
            move || SharedString::from(store.t().clear),
            false,
            move || store.set_shortcut(None),
        ))
        .child(fluent_button(
            ButtonVariant::Standard,
            move || SharedString::from(store.t().reset),
            false,
            move || store.set_shortcut(Some(Shortcut::default())),
        ));

    let shortcut_group = settings_card_standalone(
        CenterDotIcon::Keyboard,
        move || SharedString::from(store.t().label_toggle_overlay),
        None::<SharedString>,
        shortcut_controls,
    );

    let update_group = settings_stack()
        .child(settings_card_standalone(
            CenterDotIcon::Sync,
            move || SharedString::from(store.t().label_check_at_launch),
            Some(move || SharedString::from(store.t().desc_check_at_launch)),
            toggle_switch(
                move || store.auto_check_updates.get(),
                move || SharedString::from(store.t().label_check_at_launch),
                Some(move || SharedString::from(store.t().on_off(store.auto_check_updates.get()))),
                move |_| store.toggle_auto_check_updates(),
            ),
        ))
        .child(update_card(store, move |install| {
            store.run_update(install, false)
        }));

    let quit_row = view()
        .flex_row()
        .items_center()
        .justify_end()
        .pt(px(8.0))
        .child(fluent_button(
            ButtonVariant::Standard,
            move || SharedString::from(store.t().action_quit_app),
            false,
            move || store.quit(),
        ));

    view()
        .gap(px(8.0))
        .child(
            view()
                .child(section_header(move || {
                    SharedString::from(store.t().section_theme_and_language)
                }))
                .child(appearance_group),
        )
        .child(
            view()
                .child(section_header(move || {
                    SharedString::from(store.t().section_startup)
                }))
                .child(startup_group),
        )
        .child(
            view()
                .child(section_header(move || {
                    SharedString::from(store.t().section_shortcut)
                }))
                .child(shortcut_group),
        )
        .child(when(
            move || !store.key_ok.get(),
            move || {
                info_bar(InfoSeverity::Warning, move || {
                    SharedString::from(store.t().warning_shortcut_unavailable)
                })
            },
        ))
        .child(
            view()
                .child(section_header(move || {
                    SharedString::from(store.t().section_updates)
                }))
                .child(update_group),
        )
        .child(quit_row)
}

pub(super) fn update_card(
    store: AppStore,
    run_update: impl Fn(bool) + Copy + 'static,
) -> impl IntoElement {
    // Progress changes only the subtitle. Rebuild the button on action changes.
    let action = computed(move || {
        let st = store.update_state.get();
        (
            matches!(st, State::Checking | State::Downloading(_)),
            matches!(st, State::Available(_)),
        )
    });
    settings_card_standalone(
        CenterDotIcon::Info,
        SharedString::from(format!("CenterDot v{VERSION} ({ARCH})")),
        Some(move || {
            let s = store.t();
            let st = store.update_state.get();
            let msg = match &st {
                State::Idle => s.update_idle.into(),
                State::Unpublished => s.update_unpublished.into(),
                State::Checking => s.update_checking.into(),
                State::Current => s.update_current.into(),
                State::Available(pkg) => s.format_update_available(&pkg.display_tag()),
                State::Downloading(percent) => s.format_downloading(*percent),
                State::Failed(e) => match e {
                    Error::Network => s.update_err_network,
                    Error::RateLimit => s.update_err_rate_limit,
                    Error::Missing => s.update_err_missing,
                    Error::Invalid => s.update_err_invalid,
                    Error::Checksum => s.update_err_checksum,
                    Error::Install => s.update_err_install,
                }
                .into(),
            };
            SharedString::from(msg)
        }),
        dynamic(move || {
            let s = store.t();
            let (busy, available) = action.get();
            let label = SharedString::from(if available {
                s.action_update_and_restart
            } else if busy {
                s.action_please_wait
            } else {
                s.action_check_updates
            });
            if available {
                accent_button(label, busy, move || run_update(true)).into_element()
            } else {
                fluent_button(ButtonVariant::Standard, label, busy, move || {
                    run_update(false)
                })
                .into_element()
            }
        }),
    )
}
