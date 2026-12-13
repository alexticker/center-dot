use crate::{
    desktop::workarea,
    ui::{MENU_H, MENU_W},
};
use std::time::Instant;
use windows::Win32::{
    Foundation::*,
    Graphics::Dwm::{DWMWA_BORDER_COLOR, DwmSetWindowAttribute},
    UI::{
        Shell::{NOTIFYICONIDENTIFIER, Shell_NotifyIconGetRect},
        WindowsAndMessaging::*,
    },
};

pub const ANIMATION_TIMER: usize = 3;
pub struct Slide {
    from: i32,
    bounds: RECT,
    start: Instant,
}

fn position(icon: RECT, work: RECT, dpi: u32) -> (RECT, bool) {
    let px = |dip: i32| (dip * dpi as i32 + 48) / 96;
    let w = px(MENU_W);
    let h = px(MENU_H);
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

pub fn show(hwnd: HWND, owner: HWND, mut cursor: POINT, dark: bool) -> Option<Slide> {
    unsafe {
        if cursor.x == -1 && cursor.y == -1 {
            let _ = GetCursorPos(&mut cursor);
        }
        let icon = Shell_NotifyIconGetRect(&NOTIFYICONIDENTIFIER {
            cbSize: size_of::<NOTIFYICONIDENTIFIER>() as u32,
            hWnd: owner,
            uID: 1,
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
        let (bounds, up) = position(icon, work, dpi);
        let border: u32 = if dark { 0x454545 } else { 0xe5e5e5 };
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_BORDER_COLOR,
            (&border as *const u32).cast(),
            size_of::<u32>() as u32,
        );
        let animate =
            crate::motion::enabled() && SetTimer(Some(hwnd), ANIMATION_TIMER, 15, None) != 0;
        let distance = (12 * dpi as i32 / 96) * if up { 1 } else { -1 };
        let from = bounds.top + if animate { distance } else { 0 };
        let _ =
            SetLayeredWindowAttributes(hwnd, COLORREF(0), if animate { 1 } else { 255 }, LWA_ALPHA);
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
        crate::repaint(hwnd);
        animate.then(|| Slide {
            from,
            bounds,
            start: Instant::now(),
        })
    }
}

pub fn tick(h: HWND, motion: &mut Option<Slide>) {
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
            let _ =
                SetLayeredWindowAttributes(h, COLORREF(0), (255. * eased).round() as u8, LWA_ALPHA);
            if t < 1. {
                return;
            }
        }
        *motion = None;
        let _ = KillTimer(Some(h), ANIMATION_TIMER);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn opens_at_a_corner_and_flips_only_when_needed() {
        let work = RECT {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1032,
        };
        let (b, up) = position(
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
        let (b, up) = position(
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
        let (b, up) = position(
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
            let (b, _) = position(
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
