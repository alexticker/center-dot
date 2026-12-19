//! Transient Win32 hooks active strictly while a non-activating `ContextMenu` is visible.

use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use windows::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM},
    UI::{
        Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent},
        Input::KeyboardAndMouse::{VK_DOWN, VK_ESCAPE, VK_RETURN, VK_SPACE, VK_UP},
        WindowsAndMessaging::*,
    },
};

pub(crate) const WM_MENU_DISMISS: u32 = WM_APP + 39;
pub(crate) const WM_MENU_NAV: u32 = WM_APP + 40;
pub(crate) const WM_MENU_ACCEPT: u32 = WM_APP + 41;

static ACTIVE_HWND: AtomicIsize = AtomicIsize::new(0);
static HAS_SELECTION: AtomicBool = AtomicBool::new(false);

pub(crate) fn set_selection(active: bool) {
    HAS_SELECTION.store(active, Ordering::Release);
}

pub(crate) struct ActiveHooks(HHOOK, HHOOK, HWINEVENTHOOK);

impl ActiveHooks {
    pub(crate) fn install(hwnd: HWND) -> Self {
        ACTIVE_HWND.store(hwnd.0 as isize, Ordering::Release);
        unsafe {
            Self(
                SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_hook), None, 0).unwrap_or_default(),
                SetWindowsHookExW(WH_KEYBOARD_LL, Some(key_hook), None, 0).unwrap_or_default(),
                SetWinEventHook(
                    EVENT_SYSTEM_FOREGROUND,
                    EVENT_SYSTEM_FOREGROUND,
                    None,
                    Some(fg_hook),
                    0,
                    0,
                    WINEVENT_OUTOFCONTEXT,
                ),
            )
        }
    }

    pub(crate) fn uninstall(self) {
        ACTIVE_HWND.store(0, Ordering::Release);
        HAS_SELECTION.store(false, Ordering::Release);
        unsafe {
            if !self.0.is_invalid() {
                let _ = UnhookWindowsHookEx(self.0);
            }
            if !self.1.is_invalid() {
                let _ = UnhookWindowsHookEx(self.1);
            }
            if !self.2.is_invalid() {
                let _ = UnhookWinEvent(self.2);
            }
        }
    }
}

unsafe extern "system" fn mouse_hook(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if code >= 0
        && matches!(
            wp.0 as u32,
            WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN | WM_XBUTTONDOWN
        )
        && let raw = ACTIVE_HWND.load(Ordering::Acquire)
        && raw != 0
    {
        let hwnd = HWND(raw as *mut _);
        let pt = unsafe { (*(lp.0 as *const MSLLHOOKSTRUCT)).pt };
        let mut rc = RECT::default();
        let inside = unsafe { GetWindowRect(hwnd, &mut rc) }.is_ok()
            && pt.x >= rc.left
            && pt.x < rc.right
            && pt.y >= rc.top
            && pt.y < rc.bottom;
        if !inside {
            let _ = unsafe { PostMessageW(Some(hwnd), WM_MENU_DISMISS, WPARAM(0), LPARAM(0)) };
        }
    }
    unsafe { CallNextHookEx(None, code, wp, lp) }
}

unsafe extern "system" fn key_hook(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if code >= 0
        && matches!(wp.0 as u32, WM_KEYDOWN | WM_SYSKEYDOWN)
        && let raw = ACTIVE_HWND.load(Ordering::Acquire)
        && raw != 0
    {
        let hwnd = HWND(raw as *mut _);
        let vk = unsafe { (*(lp.0 as *const KBDLLHOOKSTRUCT)).vkCode as u16 };
        let msg = if vk == VK_ESCAPE.0 {
            Some((WM_MENU_DISMISS, 0))
        } else if vk == VK_DOWN.0 || vk == VK_UP.0 {
            Some((WM_MENU_NAV, usize::from(vk)))
        } else if (vk == VK_RETURN.0 || vk == VK_SPACE.0) && HAS_SELECTION.load(Ordering::Acquire) {
            Some((WM_MENU_ACCEPT, 0))
        } else {
            None
        };
        if let Some((m, w)) = msg {
            let _ = unsafe { PostMessageW(Some(hwnd), m, WPARAM(w), LPARAM(0)) };
            return LRESULT(1);
        }
    }
    unsafe { CallNextHookEx(None, code, wp, lp) }
}

unsafe extern "system" fn fg_hook(
    _: HWINEVENTHOOK,
    _: u32,
    hwnd: HWND,
    _: i32,
    _: i32,
    _: u32,
    _: u32,
) {
    let raw = ACTIVE_HWND.load(Ordering::Acquire);
    if raw != 0 && hwnd.0 as isize != raw {
        let _ = unsafe {
            PostMessageW(
                Some(HWND(raw as *mut _)),
                WM_MENU_DISMISS,
                WPARAM(0),
                LPARAM(0),
            )
        };
    }
}
