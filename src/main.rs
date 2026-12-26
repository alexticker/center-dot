#![windows_subsystem = "windows"]

mod platform;
mod ui;
mod update;

use center_dot::config::{Config, ThemeMode};
use nsh_platform_windows::{AppOptions, AppSource, Appearance, Limits, Root, run_app};
use platform::overlay_service::OverlayService;
use std::sync::atomic::{AtomicBool, Ordering};

pub(crate) static OPEN_ON_LAUNCH: AtomicBool = AtomicBool::new(false);

fn appearance_of(mode: ThemeMode) -> Appearance {
    match mode {
        ThemeMode::System => Appearance::System,
        ThemeMode::Dark => Appearance::Dark,
        ThemeMode::Light => Appearance::Light,
    }
}

fn main() -> std::process::ExitCode {
    let previous = std::env::args_os()
        .nth(1)
        .filter(|s| s == "--updated")
        .and_then(|_| std::env::args_os().nth(2)?.to_str()?.parse::<u32>().ok());
    if let Some(pid) = previous {
        update::clean_previous(pid);
    }
    update::clean_leftovers(update::APP_ID);

    let first_launch = !Config::path().exists();
    let cfg = Config::load();
    if first_launch {
        let _ = cfg.save();
    }
    OPEN_ON_LAUNCH.store(first_launch || previous.is_some(), Ordering::Relaxed);

    let overlay = OverlayService::start(cfg.clone(), cfg.show_at_launch);

    let options = AppOptions {
        app_id: update::APP_ID.to_owned(),
        title: "CenterDot".to_owned(),
        size: (ui::WIDTH, ui::HEIGHT),
        appearance: appearance_of(cfg.theme),
        limits: Limits::standalone(),
        single_instance: true,
        login_item: true,
        ..AppOptions::default()
    };

    let code = run_app(
        AppSource::Rust(Root::of::<ui::CenterDotApp>().tokens(fluent_ui::fluent_tokens())),
        options,
    );
    overlay.stop();
    code
}
