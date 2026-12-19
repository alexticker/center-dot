//! Physical display geometry, native click-through Win32 crosshair overlay, and Win32 system tray.
pub mod overlay;
pub mod overlay_service;
pub mod tray;
pub mod tray_menu;

use center_dot::{config::Config, mark::Bitmap};
use windows::Win32::{
    Foundation::{LPARAM, POINT, RECT},
    Graphics::Gdi::*,
    UI::WindowsAndMessaging::{GetSystemMetrics, MONITORINFOF_PRIMARY, SM_CXSCREEN, SM_CYSCREEN},
};
use windows_core::BOOL;

#[derive(Clone, Debug)]
pub struct Screen {
    pub name: String,
    pub rect: RECT,
    pub primary: bool,
}

impl Screen {
    pub fn width(&self) -> i32 {
        self.rect.right - self.rect.left
    }
    pub fn height(&self) -> i32 {
        self.rect.bottom - self.rect.top
    }
    pub fn bitmap(&self, cfg: &Config) -> Bitmap {
        Bitmap::render(&cfg.style, self.width(), self.height())
    }
    pub fn origin(&self, b: &Bitmap, cfg: &Config) -> POINT {
        POINT {
            x: self.rect.left + (self.width() - b.width) / 2 + cfg.x,
            y: self.rect.top + (self.height() - b.height) / 2 + cfg.y,
        }
    }
}

pub fn monitors() -> Vec<Screen> {
    unsafe extern "system" fn add(h: HMONITOR, _: HDC, _: *mut RECT, data: LPARAM) -> BOOL {
        let mut info = MONITORINFOEXW::default();
        info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
        if unsafe { GetMonitorInfoW(h, &mut info.monitorInfo) }.as_bool() {
            let list = unsafe { &mut *(data.0 as *mut Vec<Screen>) };
            let end = info
                .szDevice
                .iter()
                .position(|&x| x == 0)
                .unwrap_or(info.szDevice.len());
            list.push(Screen {
                name: String::from_utf16_lossy(&info.szDevice[..end]),
                rect: info.monitorInfo.rcMonitor,
                primary: info.monitorInfo.dwFlags & MONITORINFOF_PRIMARY != 0,
            });
        }
        BOOL(1)
    }
    let mut list: Vec<Screen> = vec![];
    unsafe {
        let _ = EnumDisplayMonitors(None, None, Some(add), LPARAM(&mut list as *mut _ as isize));
    }
    list.sort_by_key(|m| !m.primary);
    if list.is_empty() {
        list.push(Screen {
            name: String::new(),
            rect: RECT {
                right: unsafe { GetSystemMetrics(SM_CXSCREEN) },
                bottom: unsafe { GetSystemMetrics(SM_CYSCREEN) },
                ..Default::default()
            },
            primary: true,
        });
    }
    list
}

pub fn selected<'a>(monitors: &'a [Screen], cfg: &Config) -> &'a Screen {
    monitors
        .iter()
        .find(|m| m.name == cfg.monitor)
        .unwrap_or(&monitors[0])
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn negative_monitor_and_offsets() {
        let screen = Screen {
            name: String::new(),
            primary: false,
            rect: RECT {
                left: -1920,
                top: -50,
                right: 0,
                bottom: 1030,
            },
        };
        let cfg = Config {
            x: 3,
            y: -7,
            ..Config::default()
        };
        let b = screen.bitmap(&cfg);
        let p = screen.origin(&b, &cfg);
        assert_eq!((p.x + b.width / 2, p.y + b.height / 2), (-957, 483));
    }
}
