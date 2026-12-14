//! Logical viewport metrics, paint passes and theme-dependent window resources.
use super::{App, accessibility, repaint};
use crate::{
    icon,
    ui::{self, Action, Field, Input, MENU},
};
use center_dot::config;
use fluent_ui::{
    Frame, ScrollBar, Surface,
    draw::{apply_win11_backdrop, rect_f},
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
    theme::current_palette(match mode {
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

// The last input projection already includes scroll offsets and viewport
// translations. Input::invalidate applies the frame's actual raster DPI.
fn target(input: &Input, action: Action) -> Option<ui::Hit> {
    (0..)
        .map_while(|i| input.get(i))
        .find(|hit| hit.action == action)
}

pub(crate) fn invalidate_field(
    input: &Input,
    field: Field,
    width: f32,
    monitor: &super::Screen,
    old: i32,
    new: i32,
) -> Option<()> {
    let slider = target(input, Action::Slide(field))?;
    let number = target(input, Action::Number(field))?;
    // The Mark preview is pinned. The display preview scrolls with the
    // offsets, immediately above the first slider.
    let bottom = match field {
        Field::X | Field::Y => {
            let extent = if field == Field::X {
                monitor.width()
            } else {
                monitor.height()
            };
            let axis = -extent / 2..(extent + 1) / 2;
            if axis.contains(&old) != axis.contains(&new) {
                // The off-screen warning shares its row with the Recenter button.
                let button = target(input, Action::Center)?.area;
                input.invalidate(rect_f(
                    ui::LEFT,
                    button.top,
                    button.left - ui::LEFT,
                    button.bottom - button.top,
                ));
            }
            target(input, Action::Slide(Field::X))?.area.top
        }
        _ if input.clip_top > 0. => input.clip_top,
        _ => return None,
    };
    input.invalidate(rect_f(ui::LEFT, 0., width - ui::LEFT, bottom));
    input.invalidate(slider.area);
    input.invalidate(number.area);
    Some(())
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
        self.user.mouse_leave();
        repaint(self.main);
    }

    pub(super) fn repaint_status(&self) {
        let (_, height) = self.viewport();
        self.user
            .invalidate(rect_f(0., height - 72., ui::LEFT, 72.));
    }

    pub(super) fn repaint_editor(&self, field: Field) {
        if let Some(hit) = target(&self.user, Action::Number(field)) {
            self.user.invalidate(hit.area);
        } else {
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
        let monitor = super::selected(&self.screens, &self.cfg);
        if invalidate_field(&self.user, field, self.viewport().0, monitor, old, new).is_none() {
            repaint(self.main);
        }
    }

    pub(super) fn scroll_to(&mut self, offset: f32) {
        let (width, height) = self.viewport();
        let bar = self.view.scrollbar(&self.cfg, height, width);
        let next = offset.clamp(0., bar.limit);
        if next == self.view.scroll {
            return;
        }
        self.view.scroll = next;
        if !self.user.scrolling() {
            if let Some(action) = self.user.hover.filter(|action| action.fixed())
                && let Some(hit) = target(&self.user, action)
            {
                self.user.invalidate(hit.area);
            }
            self.user.mouse_leave();
        }
        let top = self.user.clip_top;
        self.user.invalidate(rect_f(
            ui::LEFT - 4.,
            top,
            width - ui::LEFT + 4.,
            height - top,
        ));
    }

    pub(super) fn paint(&mut self, h: HWND, dc: HDC, dirty: RECT) {
        let r = client(h);
        if r.right < 1 || r.bottom < 1 {
            return;
        }
        let is_menu = h == self.menu;
        let dpi = self.draw_dpi(h);
        let input = if is_menu {
            &mut self.popup
        } else {
            &mut self.user
        };
        let p = &self.palette;
        self.canvas
            .set_locale(if self.cfg.english { "en-US" } else { "zh-CN" });
        let presented = self.canvas.render_region(
            dc,
            (r.right, r.bottom),
            dpi,
            (p.high_contrast || !self.backdrop).then_some(p.window_bg),
            dirty,
            |rt, dw, _, width, height| {
                input.begin_paint(h, dpi, dirty);
                let frame = Frame::new(
                    Surface { rt, dw, pal: p },
                    input,
                    width,
                    height,
                    dpi as f32 / 96.,
                )
                .margins(ui::LEFT, 24.);
                if is_menu {
                    frame.show(
                        ScrollBar::new(height, height, 0.),
                        0.,
                        |_| true,
                        |_| ui::menu(&self.cfg, &self.view),
                    );
                } else {
                    let bar = self.view.scrollbar(&self.cfg, height, width);
                    self.view.scroll = self.view.scroll.clamp(0., bar.limit);
                    frame.show(bar, self.view.scroll, ui::Action::fixed, |env| {
                        ui::settings(env, &self.cfg, &self.view, &self.screens)
                    });
                }
            },
        );
        if !presented {
            if self.canvas.take_recovery_redraw() {
                repaint(h);
            }
            return;
        }
        accessibility::publish(h, dpi, input, &self.cfg);
        if !is_menu {
            input.schedule_frame(&self.frames);
            self.ime.set_caret(h, input.text_caret());
        }
    }

    pub(super) fn theme(&mut self) {
        self.user.motion.enabled = motion::enabled();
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
