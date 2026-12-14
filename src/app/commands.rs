//! Apply user commands from controls, hotkeys, the tray and UI Automation.
use super::{
    APP, App, DELETE_PRESET, EDIT_PRESET, PICK, STARTUP_ERROR, hide, notify, repaint, reveal,
};
use crate::{
    platform::autostart,
    ui::{self, Action},
    update,
};
use center_dot::{
    config::{self, Config},
    mark::presets,
};
use mica_core::{color_dialog, text::NumberEdit};
use windows::Win32::{
    Foundation::HWND,
    UI::{Input::KeyboardAndMouse::UnregisterHotKey, WindowsAndMessaging::PostQuitMessage},
};

impl App {
    pub(super) fn action(&mut self, a: Action) {
        use Action::*;
        hide(self.menu);
        if self.view.recording && a != Record {
            self.sync_key();
        }
        let old = self.cfg.clone();
        match a {
            Show => {
                self.view.visible = !self.view.visible;
                self.overlay();
                self.tray(false);
            }
            Page(page) => {
                self.view.page = page;
                self.view.scroll = 0.;
                self.settings_runtime.clear_focus();
                self.settings_runtime.mouse_leave();
            }
            Zoom => self.view.zoom = !self.view.zoom,
            Background => self.view.light = !self.view.light,
            Shape(s) if self.cfg.style.shape == s => {}
            Shape(s) => {
                self.cfg.style.shape = s;
                if s == config::Shape::Bullseye && self.cfg.style.size < 8 {
                    self.cfg.style.size = 10;
                }
                if s == config::Shape::Ring && self.cfg.style.size < 6 {
                    self.cfg.style.size = 8;
                }
            }
            Color(rgb) => self.cfg.style.color = rgb,
            Picker(target) => notify(self.main, PICK, target as usize),
            ToggleT => self.cfg.style.cross.tee = !self.cfg.style.cross.tee,
            ToggleDot => self.cfg.style.cross.dot = !self.cfg.style.cross.dot,
            ToggleOutline => self.cfg.style.outline_enabled = !self.cfg.style.outline_enabled,
            LinkColor => {
                let s = &mut self.cfg.style;
                s.cross.dot_color = s.cross.dot_color.is_none().then_some(s.color);
            }
            SavePreset => notify(self.main, EDIT_PRESET, 0),
            RenamePreset(i) => notify(self.main, EDIT_PRESET, i + 1),
            DeletePreset(i) => notify(self.main, DELETE_PRESET, i),
            UsePreset(i) => {
                let builtins = presets::builtins(&self.cfg);
                if let Some(p) = self.cfg.presets.iter().chain(&builtins).nth(i) {
                    self.cfg.style = p.style.clone();
                }
            }
            Slide(_) => {}
            Number(f) => {
                self.settings_runtime.focus_action(a);
                self.view.number = Some((f, NumberEdit::new(f.get(&self.cfg))));
            }
            Reset => self.cfg.style = Default::default(),
            Monitor(delta) => {
                let index = self
                    .screens
                    .iter()
                    .position(|m| m.name == self.cfg.monitor)
                    .unwrap_or(0);
                let index = (index as i32 + delta).rem_euclid(self.screens.len() as i32);
                self.cfg.monitor = self.screens[index as usize].name.clone();
            }
            Center => {
                self.cfg.x = 0;
                self.cfg.y = 0;
            }
            Setting(ui::ToggleSetting::Launch) => {
                if autostart::set_enabled(!self.view.launch) {
                    self.view.launch = !self.view.launch;
                } else {
                    notify(self.main, STARTUP_ERROR, 0);
                }
            }
            Setting(ui::ToggleSetting::AutoCheck) => {
                self.cfg.auto_check_updates = !self.cfg.auto_check_updates
            }
            CheckUpdate | InstallUpdate => {
                if (a == InstallUpdate) != matches!(self.view.update, update::State::Available(_)) {
                    return;
                }
                self.save();
                self.updates.start(self.main, &mut self.view.update, false);
            }
            Setting(ui::ToggleSetting::StartShown) => {
                self.cfg.show_at_launch = !self.cfg.show_at_launch
            }
            Theme(mode) => {
                self.cfg.theme = mode;
                self.theme();
            }
            English(e) => {
                self.cfg.english = e;
                self.tray(false);
            }
            Record => {
                if self.view.recording {
                    self.sync_key();
                } else {
                    unsafe {
                        let _ = UnregisterHotKey(Some(self.main), 1);
                    }
                    self.view.recording = true;
                }
            }
            ClearKey | ResetKey => {
                self.cfg.shortcut = if a == ResetKey {
                    Config::default().shortcut
                } else {
                    None
                };
                self.sync_key();
            }
            Open => reveal(self.main),
            Exit => unsafe {
                PostQuitMessage(0);
            },
        }
        if self.cfg != old {
            match a {
                ToggleOutline if self.cfg.style.outline_enabled => {
                    self.settings_runtime.request_reveal(ui::OUTLINE_GROUP)
                }
                ToggleDot if self.cfg.style.cross.dot => {
                    self.settings_runtime.request_reveal(ui::CENTER_GROUP)
                }
                LinkColor if self.cfg.style.cross.dot_color.is_some() => {
                    self.settings_runtime.request_reveal(ui::CENTER_GROUP)
                }
                _ => {}
            }
            self.changed();
        } else {
            repaint(self.main);
        }
    }
}

pub(super) fn pick_color(owner: HWND, target: ui::ColorTarget) {
    use ui::ColorTarget::*;
    let Some((current, palette)) = APP.with_borrow(|app| {
        let app = app.as_ref().filter(|app| app.main == owner)?;
        let style = &app.cfg.style;
        let current = match target {
            Main => style.color,
            Outline => style.outline_color,
            Center => style.cross.dot_color.unwrap_or(style.color),
        };
        Some((current, app.cfg.custom_colors))
    }) else {
        return;
    };
    let Some((selected, palette)) = color_dialog::choose(owner, current, palette) else {
        return;
    };
    APP.with_borrow_mut(|state| {
        if let Some(app) = state {
            let style = &mut app.cfg.style;
            let old = style.clone();
            match target {
                Main => style.color = selected,
                Outline => style.outline_color = selected,
                Center => style.cross.dot_color = Some(selected),
            }
            if old != *style || app.cfg.custom_colors != palette {
                app.cfg.custom_colors = palette;
                app.changed();
            }
        }
    });
}
