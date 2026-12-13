#![windows_subsystem = "windows"]

mod app;
mod autostart;
mod desktop;
mod icon;
mod presets;
mod ui;
mod update;

use center_dot::{config, mark};
use windows::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MessageBoxW};
use windows_core::{HSTRING, w};

fn main() {
    if let Err(err) = app::run() {
        unsafe {
            MessageBoxW(
                None,
                &HSTRING::from(format!("CenterDot 启动失败\n{err}")),
                w!("CenterDot"),
                MB_ICONERROR,
            );
        }
    }
}
