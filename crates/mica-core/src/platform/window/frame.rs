//! Client-drawn caption with DWM-owned system buttons and Win32 resizing.
//! <https://learn.microsoft.com/windows/win32/dwm/customframe>
use super::Application;
use windows::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
    Graphics::{
        Dwm::{DwmDefWindowProc, DwmExtendFrameIntoClientArea},
        Gdi::{PtInRect, ScreenToClient},
    },
    UI::{
        Controls::MARGINS,
        HiDpi::{GetDpiForWindow, GetSystemMetricsForDpi},
        WindowsAndMessaging::*,
    },
};

pub(super) unsafe fn message<T: Application>(
    h: HWND,
    msg: u32,
    w: WPARAM,
    l: LPARAM,
) -> Option<LRESULT> {
    unsafe {
        // DWM also needs WM_NCMOUSELEAVE to clear caption button highlights.
        let mut result = LRESULT(0);
        if DwmDefWindowProc(h, msg, w, l, &mut result).as_bool() {
            return Some(result);
        }
        match msg {
            WM_NCCALCSIZE => {
                // Both RECT and NCCALCSIZE_PARAMS begin with the proposed
                // window rectangle. Keep the native side and bottom insets.
                let rc = l.0 as *mut RECT;
                let outer = *rc;
                DefWindowProcW(h, msg, w, l);
                let mut top = outer.top;
                if IsZoomed(h).as_bool() {
                    // Maximized windows overhang the work area by one frame.
                    top += (*rc).left - outer.left;
                }
                (*rc).top = top;
                Some(LRESULT(0))
            }
            WM_NCHITTEST => {
                let hit = DefWindowProcW(h, msg, w, l);
                if hit.0 != HTCLIENT as isize {
                    return Some(hit);
                }
                let screen = POINT {
                    x: l.0 as i16 as i32,
                    y: (l.0 >> 16) as i16 as i32,
                };
                let mut p = screen;
                let mut rc = RECT::default();
                if !ScreenToClient(h, &mut p).as_bool() || GetClientRect(h, &mut rc).is_err() {
                    return Some(hit);
                }
                let dpi = GetDpiForWindow(h).max(96);
                let border = if IsZoomed(h).as_bool() {
                    // Some DWM versions paint the maximized caption buttons
                    // without claiming their hits. Use the native button
                    // rectangles, which also account for the monitor edge.
                    if p.x >= rc.right / 2
                        && p.y < T::TITLE_BAR_HEIGHT * dpi as i32 / 96
                        && let Some(button) = caption_button(h, screen)
                    {
                        return Some(LRESULT(button as isize));
                    }
                    0
                } else {
                    GetSystemMetricsForDpi(SM_CYSIZEFRAME, dpi)
                        + GetSystemMetricsForDpi(SM_CXPADDEDBORDER, dpi)
                };
                let target = hit_test(
                    p,
                    rc.right,
                    border,
                    dpi,
                    T::TITLE_BAR_HEIGHT,
                    T::title_bar_hit,
                );
                Some(LRESULT(target as isize))
            }
            WM_ACTIVATE | WM_DWMCOMPOSITIONCHANGED => {
                // The custom caption still needs frame extension on systems
                // where a Mica backdrop is unavailable.
                let margins = MARGINS {
                    cxLeftWidth: -1,
                    cxRightWidth: -1,
                    cyTopHeight: -1,
                    cyBottomHeight: -1,
                };
                let _ = DwmExtendFrameIntoClientArea(h, &margins);
                None
            }
            _ => None,
        }
    }
}

fn caption_button(h: HWND, screen: POINT) -> Option<u32> {
    let mut info = TITLEBARINFOEX {
        cbSize: size_of::<TITLEBARINFOEX>() as u32,
        ..Default::default()
    };
    unsafe {
        DefWindowProcW(
            h,
            WM_GETTITLEBARINFOEX,
            WPARAM(0),
            LPARAM((&raw mut info) as isize),
        );
        [(2, HTMINBUTTON), (3, HTMAXBUTTON), (5, HTCLOSE)]
            .into_iter()
            .find_map(|(i, code)| PtInRect(&info.rgrect[i], screen).as_bool().then_some(code))
    }
}

fn hit_test(
    p: POINT,
    width: i32,
    border: i32,
    dpi: u32,
    height: i32,
    interactive: fn(f32, f32, f32) -> bool,
) -> u32 {
    if p.y < border {
        return if p.x < border {
            HTTOPLEFT
        } else if p.x >= width - border {
            HTTOPRIGHT
        } else {
            HTTOP
        };
    }
    let dip = 96. / dpi as f32;
    let y = p.y as f32 * dip;
    if y < height as f32 && !interactive(p.x as f32 * dip, y, width as f32 * dip) {
        HTCAPTION
    } else {
        HTCLIENT
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn caption_controls_and_resize_band_scale_with_the_monitor() {
        for dpi in [96, 120, 144, 192, 216] {
            let px = |d: i32| d * dpi as i32 / 96;
            let hit = |x, y, edge| {
                hit_test(
                    POINT { x: px(x), y: px(y) },
                    px(1024),
                    px(edge),
                    dpi,
                    48,
                    |x, _, width| x < 96. || (x - width * 0.5).abs() < 160.,
                )
            };
            assert_eq!(hit(4, 4, 8), HTTOPLEFT);
            assert_eq!(hit(1020, 4, 8), HTTOPRIGHT);
            assert_eq!(hit(512, 4, 8), HTTOP);
            assert_eq!(hit(40, 20, 8), HTCLIENT);
            assert_eq!(hit(512, 20, 8), HTCLIENT);
            assert_eq!(hit(300, 20, 8), HTCAPTION);
            assert_eq!(hit(300, 48, 8), HTCLIENT);
            assert_eq!(hit(300, 4, 0), HTCAPTION);
        }
    }
}
