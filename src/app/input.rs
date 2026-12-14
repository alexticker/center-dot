//! Pointer, keyboard, hotkey registration and numeric editing.
use super::{App, hide, repaint};
use crate::ui::{self, Action};
use center_dot::config::Shortcut;
use mica_core::Pointer;
use mica_core::text::EditResult;
use windows::Win32::{
    Foundation::{HWND, LPARAM},
    UI::{
        Input::KeyboardAndMouse::{
            GetKeyState, HOT_KEY_MODIFIERS, MOD_NOREPEAT, RegisterHotKey, UnregisterHotKey,
            VIRTUAL_KEY, VK_CONTROL, VK_MENU, VK_SHIFT,
        },
        WindowsAndMessaging::WM_LBUTTONDOWN,
    },
};

fn pressed(vk: VIRTUAL_KEY) -> bool {
    unsafe { GetKeyState(vk.0 as i32) < 0 }
}

fn shortcut(key: u32) -> Shortcut {
    let mods =
        pressed(VK_MENU) as u32 + 2 * pressed(VK_CONTROL) as u32 + 4 * pressed(VK_SHIFT) as u32;
    Shortcut { mods, key }
}

impl App {
    pub(super) fn sync_key(&mut self) {
        self.view.recording = false;
        unsafe {
            let _ = UnregisterHotKey(Some(self.main), 1);
            self.view.key_ok = self.cfg.shortcut.is_none_or(|s| {
                RegisterHotKey(
                    Some(self.main),
                    1,
                    HOT_KEY_MODIFIERS(s.mods) | MOD_NOREPEAT,
                    s.key,
                )
                .is_ok()
            });
        }
        repaint(self.main);
    }

    pub(super) fn mouse(&mut self, h: HWND, msg: u32, l: LPARAM) {
        let scale = self.draw_dpi(h) as f32 / 96.;
        let x = l.0 as i16 as f32 / scale;
        let y = (l.0 >> 16) as i16 as f32 / scale;
        let scroll = (h == self.main).then(|| {
            let (width, height) = self.viewport();
            (
                self.settings_runtime.scrollbar(height, self.view.scroll),
                width,
            )
        });
        if h == self.main && msg == WM_LBUTTONDOWN {
            self.cancel_composition();
            if let Some((field, edit)) = &mut self.view.number
                && self
                    .settings_runtime
                    .at(x, y, Action::fixed)
                    .is_some_and(|hit| hit.action == Action::Number(*field))
                && edit.place_caret(x, pressed(VK_SHIFT))
            {
                let field = *field;
                self.repaint_editor(field);
                return;
            }
        }
        let event = self.runtime(h).mouse(h, msg, (x, y), scroll, Action::fixed);
        if h == self.main && msg == WM_LBUTTONDOWN && !matches!(event, Pointer::Scroll(_)) {
            self.finish_number(true);
        }
        match event {
            Pointer::Scroll(offset) => self.scroll_to(offset),
            Pointer::Activate(a) => {
                if !self.runtime(h).activate_control(a) {
                    self.action(a);
                }
            }
            Pointer::Set(Action::Slide(field), value) => self.set_field(field, value),
            _ => {}
        }
    }

    pub(super) fn cancel_composition(&mut self) {
        if self.ime.cancel(self.main)
            && let Some((field, draft)) = &mut self.view.number
        {
            draft.composition(&mica_core::text::Composition::Cancel, field.bounds());
            let field = *field;
            self.repaint_editor(field);
        }
    }

    pub(super) fn finish_number(&mut self, apply: bool) {
        self.cancel_composition();
        self.ime.set_caret(self.main, None);
        let Some((field, draft)) = self.view.number.take() else {
            return;
        };
        let current = field.get(&self.cfg);
        let value = draft.finish(current, field.bounds(), apply);
        if value != current {
            self.set_field(field, value);
        } else {
            self.repaint_editor(field);
        }
    }

    pub(super) fn type_text(&mut self, text: &str) {
        if let Some((field, e)) = &mut self.view.number {
            e.number(text, field.bounds());
            let field = *field;
            self.repaint_editor(field);
        }
    }

    fn edit_key(&mut self, key: u32) -> bool {
        let Some((f, e)) = &mut self.view.number else {
            return false;
        };
        let result = e.handle_key_modifiers(
            key,
            pressed(VK_CONTROL),
            pressed(VK_SHIFT),
            f.get(&self.cfg),
            f.bounds(),
        );
        if result == EditResult::Editing {
            let field = *f;
            self.repaint_editor(field);
        }
        result.dispatch(|apply| self.finish_number(apply))
    }

    pub(super) fn reveal_hit(&mut self, hit: ui::Hit) {
        if !hit.action.fixed() {
            let (_, height) = self.viewport();
            let bar = self.settings_runtime.scrollbar(height, self.view.scroll);
            let offset = bar.reveal(
                self.view.scroll,
                height,
                self.settings_runtime.reveal_nested(hit),
            );
            if offset != self.view.scroll {
                self.scroll_to(offset);
            }
        }
    }

    pub(super) fn key(&mut self, h: HWND, key: u32) -> bool {
        if h == self.main && self.edit_key(key) {
            return true;
        }
        if self.view.recording && h == self.main {
            match key {
                0x1b => self.sync_key(),
                0x10..=0x12 | 0x5b | 0x5c => {}
                _ => {
                    let s = shortcut(key);
                    if s.valid() {
                        self.cfg.shortcut = Some(s);
                        self.sync_key();
                        self.changed();
                    } else {
                        self.view.key_ok = false;
                        repaint(h);
                    }
                }
            }
            return true;
        }
        use mica_core::input::Navigation;
        let menu = h == self.menu;
        let result = self.runtime(h).navigate(key, pressed(VK_SHIFT));
        match result {
            Navigation::Handled => {}
            Navigation::Activate(a) => {
                if !self.runtime(h).activate_control(a) {
                    self.action(a)
                }
            }
            Navigation::Select(a) => {
                self.action(a);
                if !menu && let Some(hit) = self.settings_runtime.focused() {
                    self.reveal_hit(hit)
                }
            }
            Navigation::Set(Action::Slide(f), v) => {
                self.set_field(f, v);
                return true;
            }
            Navigation::Focus(focus) => {
                let target = self.runtime(h).focused();
                if !menu && let Some(hit) = target {
                    self.reveal_hit(hit);
                }
                if let Some(a @ Action::Number(_)) = focus {
                    self.action(a);
                }
            }
            Navigation::Page(dir) if !menu => {
                let (_, height) = self.viewport();
                let step = self
                    .settings_runtime
                    .scrollbar(height, self.view.scroll)
                    .page_step();
                self.scroll_to(self.view.scroll + dir as f32 * step);
                return true;
            }
            Navigation::Start | Navigation::End if !menu => {
                self.scroll_to(if matches!(result, Navigation::Start) {
                    0.
                } else {
                    f32::INFINITY
                });
                return true;
            }
            Navigation::Pass if key == 27 => {
                hide(h);
                self.save();
            }
            Navigation::Pass if menu && matches!(key, 38 | 40) => {
                self.runtime(h).advance(if key == 38 { -1 } else { 1 })
            }
            _ => return false,
        }
        repaint(h);
        true
    }
}
