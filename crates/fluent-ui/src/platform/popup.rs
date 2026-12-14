//! Position and animate native tray flyouts relative to a notification icon.
pub use crate::controls::menu::MenuItem;
use std::time::Instant;
use windows::Win32::{
    Foundation::*,
    Graphics::{
        Dwm::{DWMWA_BORDER_COLOR, DwmSetWindowAttribute},
        Gdi::*,
    },
    UI::{
        Shell::{NOTIFYICONIDENTIFIER, Shell_NotifyIconGetRect},
        WindowsAndMessaging::*,
    },
};

pub fn workarea(point: POINT) -> (RECT, u32) {
    unsafe {
        let mon = MonitorFromPoint(point, MONITOR_DEFAULTTONEAREST);
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        let _ = GetMonitorInfoW(mon, &mut info);
        (info.rcWork, crate::draw::monitor_dpi(mon))
    }
}

#[derive(Clone, Copy)]
pub struct Popup {
    pub width: i32,
    pub height: i32,
    pub timer: usize,
    pub icon_id: u32,
}
impl Popup {
    pub const fn menu(width: i32, items: i32, separators: i32, timer: usize, icon_id: u32) -> Self {
        Self {
            width,
            height: 9 + 38 * items + 3 * separators,
            timer,
            icon_id,
        }
    }
}

pub struct Slide {
    from: i32,
    bounds: RECT,
    start: Instant,
}

impl Popup {
    fn position(self, icon: RECT, work: RECT, dpi: u32) -> (RECT, bool) {
        let px = |dip: i32| (dip * dpi as i32 + 48) / 96;
        let w = px(self.width);
        let h = px(self.height);
        let pad = px(8);
        let gap = px(4);
        // The overflow panel may have ample room below the icon, too.
        let up = icon.top - gap - h >= work.top + pad || icon.bottom + gap + h + pad > work.bottom;
        let x = if icon.right + w + pad > work.right {
            icon.left - w
        } else {
            icon.right
        };
        let y = if up {
            icon.top - gap - h
        } else {
            icon.bottom + gap
        };
        let left = x.clamp(work.left + pad, (work.right - w - pad).max(work.left + pad));
        let top = y.clamp(work.top + pad, (work.bottom - h - pad).max(work.top + pad));
        (
            RECT {
                left,
                top,
                right: left + w,
                bottom: top + h,
            },
            up,
        )
    }

    pub fn show(self, hwnd: HWND, owner: HWND, mut cursor: POINT, dark: bool) -> Option<Slide> {
        unsafe {
            if cursor.x == -1 && cursor.y == -1 {
                let _ = GetCursorPos(&mut cursor);
            }
            let icon = Shell_NotifyIconGetRect(&NOTIFYICONIDENTIFIER {
                cbSize: size_of::<NOTIFYICONIDENTIFIER>() as u32,
                hWnd: owner,
                uID: self.icon_id,
                ..Default::default()
            })
            .ok()
            .filter(|r| r.right > r.left && r.bottom > r.top)
            .unwrap_or(RECT {
                left: cursor.x,
                right: cursor.x,
                top: cursor.y,
                bottom: cursor.y,
            });
            let (work, dpi) = workarea(POINT {
                x: (icon.left + icon.right) / 2,
                y: (icon.top + icon.bottom) / 2,
            });
            let (bounds, up) = self.position(icon, work, dpi);
            let border: u32 = if dark { 0x454545 } else { 0xe5e5e5 };
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_BORDER_COLOR,
                (&border as *const u32).cast(),
                size_of::<u32>() as u32,
            );
            let animate =
                crate::motion::enabled() && SetTimer(Some(hwnd), self.timer, 15, None) != 0;
            let distance = (12 * dpi as i32 / 96) * if up { 1 } else { -1 };
            let from = bounds.top + if animate { distance } else { 0 };
            let _ = SetLayeredWindowAttributes(
                hwnd,
                COLORREF(0),
                if animate { 1 } else { 255 },
                LWA_ALPHA,
            );
            let _ = SetWindowPos(
                hwnd,
                Some(HWND_TOPMOST),
                bounds.left,
                from,
                bounds.right - bounds.left,
                bounds.bottom - bounds.top,
                SWP_SHOWWINDOW,
            );
            let _ = SetForegroundWindow(hwnd);
            let _ = InvalidateRect(Some(hwnd), None, false);
            animate.then(|| Slide {
                from,
                bounds,
                start: Instant::now(),
            })
        }
    }

    pub fn tick(self, h: HWND, motion: &mut Option<Slide>) {
        unsafe {
            if let Some(s) = motion.as_ref().filter(|_| IsWindowVisible(h).as_bool()) {
                let t = (s.start.elapsed().as_secs_f32() / 0.15).min(1.);
                let eased = 1. - (1. - t).powi(3);
                let y = s.from + ((s.bounds.top - s.from) as f32 * eased).round() as i32;
                let _ = SetWindowPos(
                    h,
                    None,
                    s.bounds.left,
                    y,
                    0,
                    0,
                    SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOZORDER,
                );
                let _ = SetLayeredWindowAttributes(
                    h,
                    COLORREF(0),
                    (255. * eased).round() as u8,
                    LWA_ALPHA,
                );
                if t < 1. {
                    return;
                }
            }
            *motion = None;
            let _ = KillTimer(Some(h), self.timer);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const MENU: Popup = Popup::menu(206, 3, 1, 3, 1);

    #[test]
    fn fractional_dpi_flips_only_past_the_last_fitting_pixel() {
        // 125% DPI, with the monitor left of and above the primary display.
        // The 206 x 126 DIP menu rounds to 258 x 158 physical pixels.
        let work = RECT {
            left: -1280,
            top: -720,
            right: 0,
            bottom: 0,
        };
        let mut icon = RECT {
            left: -298,
            right: -268,
            top: -547,
            bottom: -517,
        };
        let (above, up) = MENU.position(icon, work, 120);
        assert!(up);
        assert_eq!(
            above,
            RECT {
                left: -268,
                right: -10,
                top: -710,
                bottom: -552
            }
        );
        icon.left += 1;
        icon.right += 1;
        icon.top -= 1;
        icon.bottom -= 1;
        let (below, up) = MENU.position(icon, work, 120);
        assert!(!up);
        assert_eq!(
            below,
            RECT {
                left: -555,
                right: -297,
                top: -513,
                bottom: -355
            }
        );
    }
    #[test]
    fn opens_at_a_corner_and_flips_only_when_needed() {
        let work = RECT {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1032,
        };
        let (b, up) = MENU.position(
            RECT {
                left: 376,
                right: 400,
                top: 200,
                bottom: 224,
            },
            work,
            96,
        );
        assert!(up);
        assert_eq!((b.left, b.bottom), (400, 196));
        let (b, up) = MENU.position(
            RECT {
                left: 376,
                right: 400,
                top: 10,
                bottom: 34,
            },
            work,
            96,
        );
        assert!(!up);
        assert_eq!((b.left, b.top), (400, 38));
        let (b, up) = MENU.position(
            RECT {
                left: 1900,
                right: 1920,
                top: 1040,
                bottom: 1060,
            },
            work,
            96,
        );
        assert!(up);
        assert_eq!((b.right, b.bottom), (1900, 1024));
    }
    #[test]
    fn negative_coordinates_and_scaled_edges() {
        let work = RECT {
            left: -1920,
            top: -80,
            right: 0,
            bottom: 960,
        };
        for p in [
            POINT { x: -3, y: 956 },
            POINT { x: -1920, y: -80 },
            POINT { x: -720, y: 700 },
        ] {
            let (b, _) = MENU.position(
                RECT {
                    left: p.x,
                    right: p.x,
                    top: p.y,
                    bottom: p.y,
                },
                work,
                216,
            );
            assert!(b.left >= work.left + 18 && b.top >= work.top + 18);
            assert!(b.right <= work.right - 18 && b.bottom <= work.bottom - 18);
        }
    }
}
