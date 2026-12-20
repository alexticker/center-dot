use super::{
    display::{
        MONITOR_DOT_PAD, canvas_point_to_offset, format_monitor_option, format_signed_offset,
        offset_to_canvas_point,
    },
    preview::render_preset_thumbnail,
    store::Field,
};
use crate::platform::overlay_service::ScreenInfo;
use center_dot::{
    config::{Config, MAX_OFFSET, Shortcut, Style},
    i18n::Locale,
};

#[nsh_core::prelude::component]
fn UpdateHarness() -> impl nsh_core::prelude::IntoElement {
    use crate::update::{self, State, UpdateEvent};
    use nsh_core::prelude::*;
    let store = super::AppStore::from_config(
        Config {
            auto_check_updates: false,
            locale: Locale::EnUs,
            ..Default::default()
        },
        true,
    );
    // Deliver each event only after the previous UI transition has committed.
    let (check, close_check, check_rx) = update::async_channel();
    let (download, close_download, download_rx) = update::async_channel();
    let check_rx = stored(Some(check_rx));
    let download_rx = stored(Some(download_rx));
    let close_check = stored(Some(close_check));
    let close_download = stored(Some(close_download));
    view()
        .child(super::general::update_card(store, move |install| {
            store.run_update_with(install, |pkg| {
                let rx = if pkg.is_some() { download_rx } else { check_rx };
                rx.replace(None).unwrap()
            });
        }))
        .child(fluent_ui::accent_button(
            "Advance",
            false,
            move || match store.update_state.get_untracked() {
                State::Checking => {
                    check(UpdateEvent::State(State::Available(update::test_package())));
                    close_check.replace(None).unwrap()();
                }
                State::Downloading(0) => download(UpdateEvent::State(State::Downloading(42))),
                State::Downloading(42) => {
                    download(UpdateEvent::State(State::Failed(update::Error::Network)));
                    close_download.replace(None).unwrap()();
                }
                other => panic!("unexpected state {other:?}"),
            },
        ))
}

#[test]
fn manual_update_survives_button_replacement() -> Result<(), String> {
    let root = nsh_testing::windowed_root::<UpdateHarness>();
    let mut app = nsh_testing::Headless::start(nsh_engine::EngineConfig::new(root)).unwrap();
    app.wait_for("Check for updates")?;
    app.press("Check for updates")?;
    app.wait_for("Checking for updates…")?;
    app.press("Advance")?;
    app.wait_for("Update & restart")?;
    app.press("Update & restart")?;
    app.wait_for("Downloading 0%")?;
    app.press("Advance")?;
    app.wait_for("Downloading 42%")?;
    app.press("Advance")?;
    app.wait_for("Connection failed. Try again.")?;
    app.wait_for("Check for updates")
}

#[test]
fn fluent_theme_parses_cleanly() {
    let parsed: serde_json::Value =
        serde_json::from_str(fluent_ui::FLUENT_THEME_JSON).expect("valid FLUENT_THEME_JSON");
    assert!(parsed.get("cssVars").is_some());
}

#[test]
fn field_bounds_and_monitor_adaptive_slider_ranges_match_spec() {
    let mut cfg = Config::default();
    Field::Size.set(&mut cfg, 999);
    assert_eq!(Field::Size.get(&cfg), 48);
    Field::Opacity.set(&mut cfg, 0);
    assert_eq!(Field::Opacity.get(&cfg), 10);
    Field::Outline.set(&mut cfg, 99);
    assert_eq!(Field::Outline.get(&cfg), 10);
    Field::Arm.set(&mut cfg, 100);
    assert_eq!(Field::Arm.get(&cfg), 48);
    Field::Thickness.set(&mut cfg, 99);
    assert_eq!(Field::Thickness.get(&cfg), 10);
    Field::Gap.set(&mut cfg, 100);
    assert_eq!(Field::Gap.get(&cfg), 48);
    Field::Diameter.set(&mut cfg, 100);
    assert_eq!(Field::Diameter.get(&cfg), 16);
    Field::X.set(&mut cfg, MAX_OFFSET + 500);
    assert_eq!(Field::X.get(&cfg), MAX_OFFSET);

    let hi_dpi = ScreenInfo {
        name: "DISPLAY1".into(),
        left: 0,
        top: 0,
        width: 3024,
        height: 1898,
        primary: true,
    };
    assert_eq!(Field::X.slider_bounds(&hi_dpi), (-1511, 1511));
    assert_eq!(Field::Y.slider_bounds(&hi_dpi), (-948, 948));

    let uhd = ScreenInfo {
        name: "DISPLAY2".into(),
        left: 0,
        top: 0,
        width: 3840,
        height: 2160,
        primary: true,
    };
    let (xmin, xmax) = Field::X.slider_bounds(&uhd);
    let (ymin, ymax) = Field::Y.slider_bounds(&uhd);
    assert_eq!((xmin, xmax), (-1919, 1919));
    assert_eq!((ymin, ymax), (-1079, 1079));
    // Every slider extreme must remain strictly within monitor bounds.
    let valid_x = -uhd.width / 2..(uhd.width + 1) / 2;
    let valid_y = -uhd.height / 2..(uhd.height + 1) / 2;
    assert!(valid_x.contains(&xmin) && valid_x.contains(&xmax));
    assert!(valid_y.contains(&ymin) && valid_y.contains(&ymax));
}

#[test]
fn shortcut_nsh_roundtrip_and_key_event_parsing() {
    let def = Shortcut::default();
    assert_eq!(def.nsh_keystroke(), "ctrl+alt+f8");
    let parsed = Shortcut::from_nsh_key("F8", "F8", true, true, false).unwrap();
    assert_eq!(parsed, def);
    let letter = Shortcut::from_nsh_key("k", "KeyK", true, false, true).unwrap();
    assert_eq!(letter.nsh_keystroke(), "ctrl+shift+k");
    assert!(Shortcut::from_nsh_key("a", "KeyA", false, false, false).is_none());
}

#[test]
fn display_formatting_helpers_produce_clean_labels() {
    assert_eq!(format_signed_offset(0), "0");
    assert_eq!(format_signed_offset(12), "+12");
    assert_eq!(format_signed_offset(-8), "-8");

    let primary = ScreenInfo {
        name: "DISPLAY1".into(),
        left: 0,
        top: 0,
        width: 2560,
        height: 1440,
        primary: true,
    };
    let secondary = ScreenInfo {
        name: "DISPLAY2".into(),
        left: 2560,
        top: 0,
        width: 1920,
        height: 1080,
        primary: false,
    };
    assert_eq!(
        format_monitor_option(0, &primary, Locale::ZhCn),
        "主屏 1  ·  2560 × 1440"
    );
    assert_eq!(
        format_monitor_option(1, &secondary, Locale::EnUs),
        "Display 2  ·  1920 × 1080"
    );
}

#[test]
fn monitor_preview_coordinate_mapping_roundtrips_and_stays_inside_bezel() {
    let (w, h) = (206.0, 116.0);
    let (max_x, max_y) = (1919, 1079);

    // Center maps to exact center.
    let (cx, cy) = offset_to_canvas_point(0, 0, max_x, max_y, w, h, MONITOR_DOT_PAD);
    assert!((cx - w * 0.5).abs() < 1e-4);
    assert!((cy - h * 0.5).abs() < 1e-4);
    assert_eq!(
        canvas_point_to_offset(cx, cy, max_x, max_y, w, h, MONITOR_DOT_PAD),
        (0, 0)
    );

    // Extreme offsets stay strictly inside [pad .. w - pad] × [pad .. h - pad] (never half-clipped).
    let (lx, ty) = offset_to_canvas_point(-max_x, -max_y, max_x, max_y, w, h, MONITOR_DOT_PAD);
    assert!((lx - MONITOR_DOT_PAD).abs() < 1e-4);
    assert!((ty - MONITOR_DOT_PAD).abs() < 1e-4);
    let (rx, by) = offset_to_canvas_point(max_x, max_y, max_x, max_y, w, h, MONITOR_DOT_PAD);
    assert!((rx - (w - MONITOR_DOT_PAD)).abs() < 1e-4);
    assert!((by - (h - MONITOR_DOT_PAD)).abs() < 1e-4);

    // Dragging beyond bezel edges clamps cleanly within valid in-screen slider bounds.
    assert_eq!(
        canvas_point_to_offset(-50.0, 500.0, max_x, max_y, w, h, MONITOR_DOT_PAD),
        (-max_x, max_y)
    );
}

#[test]
fn preset_thumbnail_renderer_produces_valid_buffer() {
    let screen = ScreenInfo {
        name: "DISPLAY1".into(),
        left: 0,
        top: 0,
        width: 2560,
        height: 1440,
        primary: true,
    };
    let style = Style::default();
    let _thumb = render_preset_thumbnail(&style, &screen, true);
}
