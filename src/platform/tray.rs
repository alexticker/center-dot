//! Notification icon registration and Explorer restart handling.
use super::icon;
use center_dot::config::Config;
use mica_fluent::theme::system_taskbar_light_theme;
use windows::Win32::{
    Foundation::HWND,
    UI::{HiDpi::*, Shell::*, WindowsAndMessaging::*},
};
use windows_core::{Result, w};

pub const MESSAGE: u32 = WM_APP + 1;
pub fn update(hwnd: HWND, visible: bool, cfg: &Config, add: bool) -> Result<()> {
    unsafe {
        let n = GetSystemMetricsForDpi(SM_CXSMICON, GetDpiForSystem()).clamp(16, 64);
        let h = icon::load(n, system_taskbar_light_theme(), visible)?;
        let mut nid = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: hwnd,
            uID: 1,
            uFlags: NIF_TIP | NIF_ICON | NIF_MESSAGE | NIF_SHOWTIP,
            uCallbackMessage: MESSAGE,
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

pub fn remove(hwnd: HWND) {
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
