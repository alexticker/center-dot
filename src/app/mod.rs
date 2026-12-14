//! Shared state for the settings window, tray menu and overlay.
mod accessibility;
mod commands;
mod input;
mod messages;
mod preset_dialogs;
mod render;
mod startup;

#[cfg(test)]
pub(crate) use render::invalidate_field;
pub(super) use startup::run;

use crate::{
    platform::{Screen, overlay, selected, tray},
    ui::{SettingsState, WindowRuntime},
    update,
};
use center_dot::config::Config;
use mica_fluent::{draw::D2dCanvas, popup, theme};
use std::cell::RefCell;
use windows::Win32::{
    Foundation::{HWND, LPARAM, WPARAM},
    Graphics::Gdi::InvalidateRect,
    UI::WindowsAndMessaging::{
        HICON, IsIconic, KillTimer, PostMessageW, SW_HIDE, SW_RESTORE, SW_SHOW,
        SetForegroundWindow, SetTimer, ShowWindow, WM_APP,
    },
};

const OPEN: u32 = WM_APP + 2;
const PICK: u32 = WM_APP + 3;
const RELOAD: u32 = WM_APP + 4;
const STARTUP_ERROR: u32 = WM_APP + 5;
const EDIT_PRESET: u32 = WM_APP + 7;
const DELETE_PRESET: u32 = WM_APP + 8;
const SAVE_TIMER: usize = 1;
const SHELL_TIMER: usize = 2;

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

struct App {
    main: HWND,
    menu: HWND,
    dot: HWND,
    settings_runtime: WindowRuntime,
    frames: mica_fluent::motion::FrameQueue,
    ime: mica_fluent::ime::Ime,
    menu_runtime: WindowRuntime,
    slide: Option<popup::Slide>,
    view: SettingsState,
    updates: update::Updates,
    cfg: Config,
    screens: Vec<Screen>,
    palette: theme::ThemePalette,
    backdrop: bool,
    canvas: D2dCanvas,
    caption_icon: Option<HICON>,
    task_icon: Option<HICON>,
    taskbar: u32,
    dirty: bool,
}

fn repaint(hwnd: HWND) {
    unsafe {
        let _ = InvalidateRect(Some(hwnd), None, false);
    }
}

fn hide(hwnd: HWND) {
    unsafe {
        let _ = ShowWindow(hwnd, SW_HIDE);
    }
}

fn reveal(hwnd: HWND) {
    unsafe {
        let _ = ShowWindow(
            hwnd,
            if IsIconic(hwnd).as_bool() {
                SW_RESTORE
            } else {
                SW_SHOW
            },
        );
        let _ = SetForegroundWindow(hwnd);
    }
    repaint(hwnd);
}

pub(super) fn notify(target: HWND, msg: u32, value: usize) {
    unsafe {
        let _ = PostMessageW(Some(target), msg, WPARAM(value), LPARAM(0));
    }
}

impl App {
    fn runtime(&mut self, h: HWND) -> &mut WindowRuntime {
        if h == self.menu {
            &mut self.menu_runtime
        } else {
            &mut self.settings_runtime
        }
    }

    fn tray(&self, add: bool) {
        let ok = tray::update(self.main, self.view.visible, &self.cfg, add).is_ok();
        unsafe {
            if ok {
                let _ = KillTimer(Some(self.main), SHELL_TIMER);
            } else {
                SetTimer(Some(self.main), SHELL_TIMER, 3000, None);
            }
        }
    }

    fn overlay(&mut self) {
        let ok = overlay::update(
            self.dot,
            selected(&self.screens, &self.cfg),
            &self.cfg,
            self.view.visible,
        )
        .is_ok();
        if self.view.overlay_ok != ok {
            self.view.overlay_ok = ok;
            self.repaint_status();
        }
    }

    fn save(&mut self) {
        unsafe {
            let _ = KillTimer(Some(self.main), SAVE_TIMER);
        }
        if self.dirty {
            let saved = self.cfg.save().is_ok();
            self.dirty = !saved;
            if self.view.saved != saved {
                self.view.saved = saved;
                self.repaint_status();
            }
        }
    }

    fn changed(&mut self) {
        self.apply_config();
        repaint(self.main);
    }

    fn apply_config(&mut self) {
        self.dirty = true;
        unsafe {
            SetTimer(Some(self.main), SAVE_TIMER, 250, None);
        }
        self.overlay();
    }
}
