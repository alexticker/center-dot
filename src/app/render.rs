//! Logical viewport metrics, paint passes and theme-dependent window resources.
use super::{App, accessibility, repaint};
use crate::{
    platform::icon,
    ui::{self, Field, MENU, WindowRuntime},
};
use center_dot::config;
use mica_core::{
    Frame, Surface, draw::DamageSet, draw::WindowTarget, draw::apply_win11_backdrop, draw::rect_f,
    motion, theme,
};
use windows::Win32::{
    Foundation::{HWND, LPARAM, RECT, WPARAM},
    Graphics::Gdi::HDC,
    UI::{
        HiDpi::{GetDpiForWindow, GetSystemMetricsForDpi},
        WindowsAndMessaging::{
            DestroyIcon, GetClientRect, ICON_BIG, ICON_SMALL, SM_CXSMICON, SendMessageW, WM_SETICON,
        },
    },
};

pub(super) fn palette(mode: config::ThemeMode) -> theme::ThemePalette {
    use config::ThemeMode::*;
    mica_fluent::theme::current_palette(match mode {
        System => !theme::system_apps_light_theme(),
        Dark => true,
        Light => false,
    })
}

pub(super) fn dip(hwnd: HWND) -> u32 {
    unsafe { GetDpiForWindow(hwnd).max(96) }
}

fn client(hwnd: HWND) -> RECT {
    let mut r = RECT::default();
    unsafe {
        let _ = GetClientRect(hwnd, &mut r);
    }
    r
}

pub(crate) fn invalidate_field(runtime: &WindowRuntime, field: Field) -> bool {
    runtime.invalidate_keys([field.key(), ui::PREVIEW])
}

impl App {
    pub(super) fn draw_dpi(&self, h: HWND) -> u32 {
        let r = client(h);
        if h == self.menu {
            return dip(h)
                .min(((r.right * 96 + MENU.width / 2) / MENU.width).max(1) as u32)
                .min(((r.bottom * 96 + MENU.height / 2) / MENU.height).max(1) as u32);
        }
        // Only scale down on displays too narrow for the minimum layout.
        dip(h).min(((r.right * 96 + ui::MIN_WIDTH / 2) / ui::MIN_WIDTH).max(1) as u32)
    }

    pub(super) fn viewport(&self) -> (f32, f32) {
        let r = client(self.main);
        let scale = self.draw_dpi(self.main) as f32 / 96.;
        (r.right as f32 / scale, r.bottom as f32 / scale)
    }

    pub(super) fn resize(&mut self) {
        self.settings_runtime.mouse_leave();
        repaint(self.main);
    }

    pub(super) fn repaint_status(&self) {
        let (_, height) = self.viewport();
        self.settings_runtime
            .invalidate(rect_f(0., height - 72., ui::LEFT, 72.));
    }

    pub(super) fn repaint_editor(&self, field: Field) {
        if !self.settings_runtime.invalidate_keys([field.key()]) {
            repaint(self.main);
        }
    }

    pub(super) fn set_field(&mut self, field: Field, value: i32) {
        let old = field.get(&self.cfg);
        field.set(&mut self.cfg, value);
        let new = field.get(&self.cfg);
        if new == old {
            return;
        }
        self.apply_config();
        if !invalidate_field(&self.settings_runtime, field) {
            repaint(self.main);
        }
    }

    pub(super) fn scroll_to(&mut self, offset: f32) {
        let (width, height) = self.viewport();
        let bar = self.settings_runtime.scrollbar(height, self.view.scroll);
        let next = offset.clamp(0., bar.limit);
        if next == self.view.scroll {
            return;
        }
        self.view.scroll = next;
        if !self.settings_runtime.scrolling() {
            if self
                .settings_runtime
                .hover
                .is_some_and(|action| action.fixed())
                && let Some(node) = self.settings_runtime.hovered_node()
            {
                self.settings_runtime.invalidate_node(node);
            }
            self.settings_runtime.mouse_leave();
        }
        let top = self.settings_runtime.clip_top;
        self.settings_runtime.invalidate(rect_f(
            ui::LEFT - 4.,
            top,
            width - ui::LEFT + 4.,
            height - top,
        ));
    }

    pub(super) fn paint(&mut self, h: HWND, dc: HDC, dirty: DamageSet) {
        let r = client(h);
        if r.right < 1 || r.bottom < 1 {
            return;
        }
        let is_menu = h == self.menu;
        let dpi = self.draw_dpi(h);
        let runtime = if is_menu {
            &mut self.menu_runtime
        } else {
            &mut self.settings_runtime
        };
        let p = &self.palette;
        self.canvas
            .set_locale(if self.cfg.english { "en-US" } else { "zh-CN" });
        let presented = self.canvas.render_window(
            WindowTarget {
                hwnd: (!is_menu).then_some(h),
                dc,
                size: (r.right, r.bottom),
                dpi,
                background: (p.high_contrast || !self.backdrop).then_some(p.window_bg),
            },
            dirty,
            |rt, dw, _, width, height, regions| {
                runtime.begin_paint_regions(h, dpi, regions);
                let frame = Frame::new(
                    Surface { rt, dw, pal: p },
                    runtime,
                    width,
                    height,
                    dpi as f32 / 96.,
                )
                .margins(ui::LEFT, 24.);
                if is_menu {
                    frame.show(0., |_| true, |_| ui::menu(&self.cfg, &self.view));
                } else {
                    frame.show(self.view.scroll, ui::Action::fixed, |env| {
                        ui::settings(env, &self.cfg, &self.view, &self.screens)
                    });
                    self.view.scroll = runtime.scroll_position();
                }
            },
        );
        if !presented {
            if self.canvas.take_recovery_redraw() {
                repaint(h);
            }
            return;
        }
        accessibility::publish(h, dpi, runtime, &self.cfg);
        if !is_menu {
            self.canvas.record_work(runtime.frame_stats());
            runtime.schedule_frame(&self.frames);
            self.ime.set_caret(h, runtime.text_caret());
        }
    }

    pub(super) fn theme(&mut self) {
        self.settings_runtime.motion.enabled = motion::enabled();
        self.palette = palette(self.cfg.theme);
        self.backdrop = apply_win11_backdrop(self.main, self.palette.is_dark, false);
        apply_win11_backdrop(self.menu, self.palette.is_dark, true);
        self.refresh_icon();
        repaint(self.main);
        repaint(self.menu);
    }

    pub(super) fn refresh_icon(&mut self) {
        let dpi = dip(self.main);
        let small = unsafe { GetSystemMetricsForDpi(SM_CXSMICON, dpi) }.clamp(16, 64);
        let task = ((24 * dpi + 48) / 96) as i32;
        for (kind, px, light, slot) in [
            (
                ICON_SMALL,
                small,
                !self.palette.is_dark,
                &mut self.caption_icon,
            ),
            (
                ICON_BIG,
                task,
                theme::system_taskbar_light_theme(),
                &mut self.task_icon,
            ),
        ] {
            if let Ok(icon) = icon::load(px, light, true) {
                unsafe {
                    SendMessageW(
                        self.main,
                        WM_SETICON,
                        Some(WPARAM(kind as usize)),
                        Some(LPARAM(icon.0 as isize)),
                    );
                    if let Some(old) = slot.replace(icon) {
                        let _ = DestroyIcon(old);
                    }
                }
            }
        }
    }
}
