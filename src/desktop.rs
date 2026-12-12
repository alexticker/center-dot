use crate::{config::Config, icon, mark::Bitmap, theme::system_taskbar_light_theme};
use windows::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    UI::{HiDpi::*, Shell::*, WindowsAndMessaging::*},
};
use windows_core::{BOOL, Result, w};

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

pub fn overlay(hwnd: HWND, screen: &Screen, cfg: &Config, visible: bool) -> Result<()> {
    if !visible {
        unsafe {
            let _ = ShowWindow(hwnd, SW_HIDE);
        }
        return Ok(());
    }
    let b = screen.bitmap(cfg);
    let pos = screen.origin(&b, cfg);
    let size = SIZE {
        cx: b.width,
        cy: b.height,
    };
    let bmi = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: b.width,
            biHeight: -b.height,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut bits = std::ptr::null_mut();
    let blend = BLENDFUNCTION {
        BlendOp: AC_SRC_OVER as u8,
        BlendFlags: 0,
        SourceConstantAlpha: 255,
        AlphaFormat: AC_SRC_ALPHA as u8,
    };
    unsafe {
        let bitmap = CreateDIBSection(None, &bmi, DIB_RGB_COLORS, &mut bits, None, 0)?;
        std::ptr::copy_nonoverlapping(b.pixels.as_ptr(), bits.cast(), b.pixels.len());
        let dc = CreateCompatibleDC(None);
        let old = SelectObject(dc, bitmap.into());
        let result = UpdateLayeredWindow(
            hwnd,
            None,
            Some(&pos),
            Some(&size),
            Some(dc),
            Some(&POINT::default()),
            COLORREF(0),
            Some(&blend),
            ULW_ALPHA,
        );
        SelectObject(dc, old);
        let _ = DeleteDC(dc);
        let _ = DeleteObject(bitmap.into());
        result?;
        SetWindowPos(
            hwnd,
            Some(HWND_TOPMOST),
            pos.x,
            pos.y,
            size.cx,
            size.cy,
            SWP_NOACTIVATE | SWP_SHOWWINDOW,
        )?;
    }
    Ok(())
}

pub const TRAY: u32 = WM_APP + 1;
pub fn tray(hwnd: HWND, visible: bool, cfg: &Config, add: bool) -> Result<()> {
    unsafe {
        let n = GetSystemMetricsForDpi(SM_CXSMICON, GetDpiForSystem()).clamp(16, 64);
        let frame = icon::frame(n as usize, system_taskbar_light_theme(), visible);
        let h = CreateIconFromResourceEx(&frame, true, 0x30000, n, n, LR_DEFAULTCOLOR)?;
        let mut nid = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: hwnd,
            uID: 1,
            uFlags: NIF_TIP | NIF_ICON | NIF_MESSAGE | NIF_SHOWTIP,
            uCallbackMessage: TRAY,
            hIcon: h,
            ..Default::default()
        };
        let status = if visible {
            cfg.tr("已显示", "Visible")
        } else {
            cfg.tr("已隐藏", "Hidden")
        };
        for (d, c) in nid
            .szTip
            .iter_mut()
            .zip(format!("CenterDot · {status}").encode_utf16())
        {
            *d = c;
        }
        let mut ok = Shell_NotifyIconW(if add { NIM_ADD } else { NIM_MODIFY }, &nid).as_bool();
        if !ok {
            ok = Shell_NotifyIconW(if add { NIM_MODIFY } else { NIM_ADD }, &nid).as_bool();
        }
        nid.Anonymous.uVersion = NOTIFYICON_VERSION_4;
        let _ = Shell_NotifyIconW(NIM_SETVERSION, &nid);
        let _ = DestroyIcon(h);
        if !ok {
            return Err(windows_core::Error::from_thread());
        }
    }
    Ok(())
}

pub fn remove_tray(hwnd: HWND) {
    let nid = NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: 1,
        ..Default::default()
    };
    unsafe {
        let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
    }
}

pub fn taskbar_message() -> u32 {
    unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) }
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
