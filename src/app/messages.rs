//! Win32 routing. Handle reentrant messages before borrowing the application.
use super::{
    APP, App, DELETE_PRESET, EDIT_PRESET, OPEN, PICK, RELOAD, SAVE_TIMER, SHELL_TIMER,
    STARTUP_ERROR, commands::pick_color, hide, notify, preset_dialogs, render::dip, repaint,
    startup::settings_bounds,
};
use crate::{
    platform::{monitors, tray},
    ui::{self, Action, MENU, WindowRuntime},
    update,
};
use mica_fluent::uia;
use windows::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
    Graphics::Gdi::{
        BeginPaint, EndPaint, GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO,
        MonitorFromWindow, PAINTSTRUCT,
    },
    UI::{
        Controls::WM_MOUSELEAVE, Input::KeyboardAndMouse::IsWindowEnabled, Shell::NIN_SELECT,
        WindowsAndMessaging::*,
    },
};
use windows_core::w;

const KEY_SELECT: u32 = NIN_SELECT | 1;

fn point(value: isize) -> POINT {
    POINT {
        x: value as i16 as i32,
        y: (value >> 16) as i16 as i32,
    }
}

impl App {
    fn event(&mut self, h: HWND, msg: u32, w: WPARAM, l: LPARAM) -> bool {
        if msg == self.taskbar && msg != 0 && h == self.main {
            self.tray(true);
            return true;
        }
        match msg {
            uia::ACTION => self.access(h),
            update::MESSAGE if h == self.main => {
                if self.updates.receive(&mut self.view.update) {
                    unsafe {
                        PostQuitMessage(0);
                    }
                }
                repaint(h);
            }
            tray::MESSAGE => match l.0 as u16 as u32 {
                NIN_SELECT | KEY_SELECT => self.action(Action::Open),
                WM_CONTEXTMENU => {
                    self.menu_runtime = WindowRuntime::default();
                    self.slide = MENU.show(
                        self.menu,
                        self.main,
                        point(w.0 as isize),
                        self.palette.is_dark,
                    );
                }
                _ => {}
            },
            OPEN => self.action(Action::Open),
            WM_SIZE if h == self.main && w.0 != SIZE_MINIMIZED as usize => self.resize(),
            WM_MOUSEWHEEL if h == self.main && self.settings_runtime.top_layer().is_some() => {
                self.key(h, if (w.0 >> 16) as i16 > 0 { 38 } else { 40 });
            }
            WM_MOUSEWHEEL if h == self.main && !self.settings_runtime.captured() => {
                let delta = (w.0 >> 16) as i16 as f32;
                let rest = self.settings_runtime.wheel_message(
                    h,
                    l,
                    self.draw_dpi(h),
                    -delta * 48. / WHEEL_DELTA as f32,
                );
                self.scroll_to(self.view.scroll + rest);
            }
            RELOAD => {
                if !unsafe { IsIconic(self.main).as_bool() } {
                    self.resize();
                }
                self.screens = monitors();
                self.refresh_icon();
                self.overlay();
                self.tray(false);
            }
            WM_DISPLAYCHANGE if h == self.main => notify(h, RELOAD, 0),
            WM_SYSCOLORCHANGE
            | WM_SETTINGCHANGE
            | WM_THEMECHANGED
            | WM_DWMCOLORIZATIONCOLORCHANGED
                if h == self.main =>
            {
                self.theme();
                self.tray(false);
            }
            WM_FONTCHANGE => {
                self.canvas.clear_resources();
                repaint(h);
            }
            WM_HOTKEY if w.0 == 1 => self.action(Action::Show),
            WM_TIMER if h == self.menu && w.0 == MENU.timer => MENU.tick(h, &mut self.slide),
            WM_TIMER if w.0 == SAVE_TIMER => self.save(),
            WM_TIMER if w.0 == SHELL_TIMER => self.tray(true),
            WM_CLOSE => {
                if h == self.main {
                    self.finish_number(true);
                }
                hide(h);
                self.canvas.release_bitmap();
                self.canvas.clear_resources();
                self.save();
                if self.view.recording {
                    self.sync_key();
                }
            }
            WM_ENDSESSION if w.0 != 0 => self.save(),
            WM_ACTIVATE if w.0 as u16 == 0 => {
                if h == self.menu {
                    hide(h);
                } else if self.view.recording {
                    self.sync_key();
                }
                if h == self.main && self.view.number.is_some() {
                    self.finish_number(true);
                    self.settings_runtime.clear_focus();
                    repaint(h);
                }
                self.runtime(h).dismiss_layers();
                self.runtime(h).cancel_capture();
                return false;
            }
            WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_LBUTTONUP => self.mouse(h, msg, l),
            WM_MOUSELEAVE => {
                self.runtime(h).mouse_leave();
                repaint(h);
            }
            WM_CAPTURECHANGED => {
                self.runtime(h).cancel_capture();
                repaint(h);
            }
            WM_IME_STARTCOMPOSITION | WM_IME_COMPOSITION | WM_IME_ENDCOMPOSITION
                if h == self.main && self.view.number.is_some() =>
            {
                let Some(events) = self.ime.message(h, msg, w, l) else {
                    return false;
                };
                if let Some((field, edit)) = &mut self.view.number {
                    for event in events {
                        edit.composition(&event, field.bounds());
                    }
                    let field = *field;
                    self.repaint_editor(field);
                }
            }
            WM_KILLFOCUS if h == self.main => {
                self.cancel_composition();
                self.ime.set_caret(h, None);
                return false;
            }
            WM_SETFOCUS if h == self.main => {
                repaint(h);
                return false;
            }
            WM_KEYDOWN if h == self.main && self.ime.composing() => return false,
            WM_CHAR if h == self.main && self.view.number.is_some() => {
                if let Some(ch) = char::from_u32(w.0 as u32)
                    && !ch.is_control()
                {
                    self.type_text(&ch.to_string());
                }
            }
            WM_KEYDOWN | WM_SYSKEYDOWN => {
                if msg == WM_SYSKEYDOWN && (!self.view.recording || w.0 == 0x73) {
                    return false;
                }
                return self.key(h, w.0 as u32);
            }
            _ => return false,
        }
        true
    }
}

pub(super) unsafe extern "system" fn window_proc(
    h: HWND,
    msg: u32,
    w: WPARAM,
    l: LPARAM,
) -> LRESULT {
    if let Some(result) = uia::message(h, msg, w, l) {
        return result;
    }
    unsafe {
        match msg {
            WM_GETMINMAXINFO
                if GetWindowLongPtrW(h, GWL_EXSTYLE) & WS_EX_TOOLWINDOW.0 as isize == 0 =>
            {
                let result = DefWindowProcW(h, msg, w, l);
                if let Ok(mut size) = settings_bounds(ui::MIN_WIDTH, ui::MIN_HEIGHT, dip(h)) {
                    let mut info = MONITORINFO {
                        cbSize: size_of::<MONITORINFO>() as u32,
                        ..Default::default()
                    };
                    if GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut info)
                        .as_bool()
                    {
                        size.x = size.x.min(info.rcWork.right - info.rcWork.left);
                        size.y = size.y.min(info.rcWork.bottom - info.rcWork.top);
                    }
                    (*(l.0 as *mut MINMAXINFO)).ptMinTrackSize = size;
                }
                return result;
            }
            WM_ERASEBKGND => return LRESULT(1),
            WM_IME_SETCONTEXT => {
                return DefWindowProcW(h, msg, w, mica_fluent::ime::set_context_lparam(l));
            }
            WM_PAINT => {
                let mut paint = PAINTSTRUCT::default();
                let pending = mica_fluent::draw::DamageSet::pending(h);
                let dc = BeginPaint(h, &mut paint);
                APP.with(|state| {
                    if let Ok(mut a) = state.try_borrow_mut() {
                        if let Some(app) = a.as_mut() {
                            app.paint(h, dc, pending.validated(paint.rcPaint));
                        }
                    } else {
                        repaint(h);
                    }
                });
                let _ = EndPaint(h, &paint);
                return LRESULT(0);
            }
            WM_DPICHANGED => {
                // Popup bounds have already been scaled for the target monitor.
                if GetWindowLongPtrW(h, GWL_EXSTYLE) & WS_EX_TOOLWINDOW.0 as isize != 0 {
                    repaint(h);
                    return LRESULT(0);
                }
                let r = *(l.0 as *const RECT);
                let _ = SetWindowPos(
                    h,
                    None,
                    r.left,
                    r.top,
                    r.right - r.left,
                    r.bottom - r.top,
                    SWP_NOACTIVATE | SWP_NOZORDER,
                );
                repaint(h);
                notify(h, RELOAD, 0);
                return LRESULT(0);
            }
            PICK => {
                // ChooseColorW pumps messages, so never hold the App borrow across it.
                if IsWindowEnabled(h).as_bool() {
                    use ui::ColorTarget::*;
                    pick_color(
                        h,
                        match w.0 {
                            x if x == Outline as usize => Outline,
                            x if x == Center as usize => Center,
                            _ => Main,
                        },
                    );
                }
                return LRESULT(0);
            }
            EDIT_PRESET | DELETE_PRESET => {
                if IsWindowEnabled(h).as_bool()
                    && APP.with_borrow(|a| a.as_ref().is_some_and(|a| a.main == h))
                {
                    if msg == EDIT_PRESET {
                        preset_dialogs::edit(h, w.0.checked_sub(1));
                    } else {
                        preset_dialogs::delete(h, w.0);
                    }
                }
                return LRESULT(0);
            }
            STARTUP_ERROR => {
                let english = APP.with_borrow(|app| app.as_ref().is_some_and(|a| a.cfg.english));
                MessageBoxW(
                    Some(h),
                    if english {
                        w!("Could not change the startup setting.")
                    } else {
                        w!("无法更新开机启动设置。")
                    },
                    w!("CenterDot"),
                    MB_ICONWARNING,
                );
                return LRESULT(0);
            }
            _ => {}
        }
        let handled = APP.with(|state| {
            if let Ok(mut a) = state.try_borrow_mut() {
                a.as_mut().is_some_and(|app| app.event(h, msg, w, l))
            } else {
                false
            }
        });
        if handled {
            LRESULT(0)
        } else {
            DefWindowProcW(h, msg, w, l)
        }
    }
}

pub(super) unsafe extern "system" fn overlay_proc(
    h: HWND,
    msg: u32,
    w: WPARAM,
    l: LPARAM,
) -> LRESULT {
    match msg {
        WM_NCHITTEST => LRESULT(HTTRANSPARENT as isize),
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        WM_CLOSE => LRESULT(0),
        _ => unsafe { DefWindowProcW(h, msg, w, l) },
    }
}
