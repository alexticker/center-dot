//! Native Windows 11 system tray icon (`Shell_NotifyIconW`, `NOTIFYICON_VERSION_4`) hosting
//! `fluent-tray`'s WinUI 3 `DesktopAcrylic` [`ContextMenu`] on the same STA Win32 thread.

use fluent_tray::{ContextMenu, MenuItem, ShowOptions, Theme};
use std::{
    collections::VecDeque,
    future::Future,
    pin::Pin,
    rc::Rc,
    sync::{
        Arc, Mutex, OnceLock,
        atomic::{AtomicUsize, Ordering},
        mpsc,
    },
    task::{Context, Poll, Waker},
    thread,
};
use windows::Win32::{
    Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
    Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint},
    System::{
        LibraryLoader::GetModuleHandleW,
        Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW},
    },
    UI::{
        HiDpi::{
            DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForWindow, GetSystemMetricsForDpi,
            SetThreadDpiAwarenessContext,
        },
        Shell::{
            NIF_ICON, NIF_MESSAGE, NIF_SHOWTIP, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY,
            NIM_SETVERSION, NIN_SELECT, NOTIFYICON_VERSION_4, NOTIFYICONDATAW,
            NOTIFYICONIDENTIFIER, Shell_NotifyIconGetRect, Shell_NotifyIconW,
        },
        WindowsAndMessaging::*,
    },
};
use windows_core::{PCWSTR, w};

const TRAY_UID: u32 = 1;
const NIN_KEYSELECT: u32 = NIN_SELECT | 1;
const WM_TRAY_CALLBACK: u32 = WM_APP + 10;
const WM_TRAY_SYNC: u32 = WM_APP + 11;
const WM_TRAY_QUIT: u32 = WM_APP + 12;

/// Embedded Win32 icon resource selector for the system tray icon.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrayIcon {
    /// Automatically picks `light` on a light Windows taskbar and `dark` on a dark taskbar.
    AdaptiveResource { light: u16, dark: u16 },
}

impl Default for TrayIcon {
    fn default() -> Self {
        Self::AdaptiveResource { light: 1, dark: 2 }
    }
}

/// Complete tray state synchronized with [`Tray::start`] and [`Tray::sync`].
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TrayConfig {
    pub tooltip: String,
    pub icon: TrayIcon,
    pub theme: Theme,
    pub items: Vec<MenuItem>,
}

/// Events emitted by a running [`Tray`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TrayEvent {
    /// Primary click (`NIN_SELECT` / `NIN_KEYSELECT`) on the tray icon.
    Click,
    /// User activated the [`MenuItem`] with the given `id`.
    MenuAction(String),
}

struct Queue {
    events: VecDeque<TrayEvent>,
    waker: Option<Waker>,
    closed: bool,
}

/// Async event receiver for [`Tray`].
#[derive(Clone)]
pub struct TrayReceiver {
    queue: Arc<Mutex<Queue>>,
}

impl TrayReceiver {
    pub fn next(&self) -> impl Future<Output = Option<TrayEvent>> + '_ {
        struct Next<'a>(&'a Mutex<Queue>);
        impl Future for Next<'_> {
            type Output = Option<TrayEvent>;
            fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
                let mut q = self.0.lock().unwrap_or_else(|e| e.into_inner());
                if let Some(ev) = q.events.pop_front() {
                    return Poll::Ready(Some(ev));
                }
                if q.closed {
                    return Poll::Ready(None);
                }
                q.waker = Some(cx.waker().clone());
                Poll::Pending
            }
        }
        Next(&self.queue)
    }
}

struct TrayState {
    config: TrayConfig,
    icon_handle: usize,
    icon_owned: bool,
    icon_res: u16,
    icon_side: i32,
    added: bool,
}

/// System tray handle managing the native icon and WinUI 3 Acrylic context menu.
pub struct Tray {
    hwnd: AtomicUsize,
    taskbar_msg: u32,
    state: Mutex<TrayState>,
    queue: Arc<Mutex<Queue>>,
}

static TRAY: OnceLock<Arc<Tray>> = OnceLock::new();

thread_local! {
    static THREAD_MENU: std::cell::RefCell<Option<Rc<ContextMenu>>> = const { std::cell::RefCell::new(None) };
}

fn push_event(queue: &Mutex<Queue>, event: TrayEvent) {
    let waker = {
        let mut q = queue.lock().unwrap_or_else(|e| e.into_inner());
        q.events.push_back(event);
        q.waker.take()
    };
    if let Some(w) = waker {
        w.wake();
    }
}

fn taskbar_light_theme() -> bool {
    let (mut data, mut size) = (0u32, size_of::<u32>() as u32);
    unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"),
            w!("SystemUsesLightTheme"),
            RRF_RT_REG_DWORD,
            None,
            Some((&raw mut data).cast()),
            Some(&mut size),
        )
    }
    .is_ok()
        && data != 0
}

fn resolve_icon_res(icon: TrayIcon) -> u16 {
    match icon {
        TrayIcon::AdaptiveResource { light, dark } => {
            if taskbar_light_theme() {
                light
            } else {
                dark
            }
        }
    }
}

/// Loads the tray icon, returning `(handle, owned)`. `LoadImageW` without `LR_SHARED` returns an
/// owned icon that must be freed with `DestroyIcon`, whereas `LoadIconW` returns a shared handle.
fn load_icon(instance: HINSTANCE, res_id: u16, side: i32) -> (HICON, bool) {
    #[allow(clippy::manual_dangling_ptr)]
    let res = PCWSTR(usize::from(res_id) as *const u16);
    if let Ok(h) =
        unsafe { LoadImageW(Some(instance), res, IMAGE_ICON, side, side, LR_DEFAULTCOLOR) }
        && !h.0.is_null()
    {
        return (HICON(h.0), true);
    }
    let shared = unsafe { LoadIconW(Some(instance), res) }
        .or_else(|_| unsafe { LoadIconW(None, IDI_APPLICATION) })
        .unwrap_or_default();
    (shared, false)
}

fn root_class_name(hwnd: HWND) -> Option<String> {
    if hwnd.0.is_null() {
        return None;
    }
    let root = unsafe {
        let r = GetAncestor(hwnd, GA_ROOT);
        if r.0.is_null() { hwnd } else { r }
    };
    let mut buf = [0u16; 128];
    let n = unsafe { GetClassNameW(root, &mut buf) };
    if n <= 0 {
        return None;
    }
    Some(String::from_utf16_lossy(&buf[..n as usize]))
}

fn is_overflow_window(hwnd: HWND) -> bool {
    matches!(
        root_class_name(hwnd).as_deref(),
        Some("TopLevelWindowForOverflowXamlIsland" | "NotifyIconOverflowWindow")
    )
}

fn is_taskbar_window(hwnd: HWND) -> bool {
    matches!(
        root_class_name(hwnd).as_deref(),
        Some("Shell_TrayWnd" | "Shell_SecondaryTrayWnd")
    )
}

fn tray_icon_rect(owner: HWND) -> Option<RECT> {
    let id = NOTIFYICONIDENTIFIER {
        cbSize: size_of::<NOTIFYICONIDENTIFIER>() as u32,
        hWnd: owner,
        uID: TRAY_UID,
        guidItem: Default::default(),
    };
    unsafe { Shell_NotifyIconGetRect(&id) }.ok()
}

fn is_from_overflow_tray(owner: HWND, anchor: POINT) -> bool {
    let pt_hwnd = unsafe { WindowFromPoint(anchor) };
    if is_overflow_window(pt_hwnd) {
        return true;
    }
    if is_taskbar_window(pt_hwnd) {
        return false;
    }
    let fg = unsafe { GetForegroundWindow() };
    if is_overflow_window(fg) {
        return true;
    }
    let Some(rc) = tray_icon_rect(owner) else {
        return false;
    };
    let hmon = unsafe { MonitorFromPoint(anchor, MONITOR_DEFAULTTONEAREST) };
    let mut mi = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    let work = if unsafe { GetMonitorInfoW(hmon, &mut mi) }.as_bool() {
        mi.rcWork
    } else {
        RECT {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1040,
        }
    };
    rc.bottom < work.bottom - 4
        && rc.top > work.top + 4
        && rc.right < work.right - 4
        && rc.left > work.left + 4
}

unsafe extern "system" fn tray_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if let Some(svc) = TRAY.get() {
        if svc.taskbar_msg != 0 && msg == svc.taskbar_msg {
            svc.refresh_icon(hwnd);
            svc.apply_icon(hwnd, true);
            return LRESULT(0);
        }
        match msg {
            WM_TRAY_CALLBACK => {
                let code = (lp.0 as u32) & 0xFFFF;
                if code == NIN_SELECT || code == NIN_KEYSELECT {
                    let menu = THREAD_MENU.with(|m| m.borrow().clone());
                    if let Some(menu) = menu {
                        menu.hide();
                    }
                    let _ = unsafe { AllowSetForegroundWindow(ASFW_ANY) };
                    push_event(&svc.queue, TrayEvent::Click);
                } else if code == WM_CONTEXTMENU {
                    let wp_pt = POINT {
                        x: i32::from(wp.0 as u16 as i16),
                        y: i32::from((wp.0 >> 16) as u16 as i16),
                    };
                    let wp_valid =
                        (wp_pt.x != 0 || wp_pt.y != 0) && (wp_pt.x != -1 || wp_pt.y != -1);
                    let pt = if wp_valid {
                        wp_pt
                    } else {
                        let mut cur = POINT::default();
                        let _ = unsafe { GetCursorPos(&mut cur) };
                        cur
                    };
                    let (items, theme) = {
                        let st = svc.state.lock().unwrap_or_else(|e| e.into_inner());
                        (st.config.items.clone(), st.config.theme)
                    };
                    let from_overflow = is_from_overflow_tray(hwnd, pt);
                    let mut menu = THREAD_MENU.with(|m| m.borrow().clone());
                    if menu.is_none() {
                        let q = svc.queue.clone();
                        if let Ok(built) = ContextMenu::builder()
                            .owner_hwnd(hwnd.0 as isize)
                            .on_select(move |id: String| {
                                push_event(&q, TrayEvent::MenuAction(id));
                            })
                            .build()
                        {
                            // Bail out if `WM_TRAY_QUIT` arrived while `build()` was in flight.
                            if svc.hwnd.load(Ordering::Acquire) != hwnd.0 as usize {
                                drop(built);
                                return LRESULT(0);
                            }
                            let rc = Rc::new(built);
                            THREAD_MENU.with(|m| *m.borrow_mut() = Some(rc.clone()));
                            menu = Some(rc);
                        }
                    }
                    if let Some(menu) = menu {
                        let opts = if from_overflow {
                            ShowOptions::overflow_tray()
                        } else {
                            ShowOptions::taskbar()
                        }
                        .theme(theme);
                        menu.show((pt.x, pt.y), &items, opts);
                    }
                }
                return LRESULT(0);
            }
            WM_TRAY_SYNC => {
                svc.refresh_icon(hwnd);
                svc.apply_icon(hwnd, false);
                return LRESULT(0);
            }
            WM_SETTINGCHANGE | WM_DPICHANGED => {
                if svc.refresh_icon(hwnd) {
                    svc.apply_icon(hwnd, false);
                }
                return LRESULT(0);
            }
            WM_TRAY_QUIT => {
                let menu = THREAD_MENU.with(|m| m.borrow_mut().take());
                drop(menu);
                svc.remove_icon(hwnd);
                unsafe {
                    let _ = DestroyWindow(hwnd);
                    PostQuitMessage(0);
                }
                return LRESULT(0);
            }
            _ => {}
        }
    }
    unsafe { DefWindowProcW(hwnd, msg, wp, lp) }
}

impl Tray {
    /// Starts the background Win32 tray thread and returns the handle plus async event receiver.
    pub fn start(initial: TrayConfig) -> (Arc<Self>, TrayReceiver) {
        if let Some(existing) = TRAY.get() {
            existing.sync(initial);
            return (
                existing.clone(),
                TrayReceiver {
                    queue: existing.queue.clone(),
                },
            );
        }
        let queue = Arc::new(Mutex::new(Queue {
            events: VecDeque::new(),
            waker: None,
            closed: false,
        }));
        let rx = TrayReceiver {
            queue: queue.clone(),
        };
        let taskbar_msg = unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) };
        let svc = Arc::new(Self {
            hwnd: AtomicUsize::new(0),
            taskbar_msg,
            state: Mutex::new(TrayState {
                config: initial,
                icon_handle: 0,
                icon_owned: false,
                icon_res: 0,
                icon_side: 0,
                added: false,
            }),
            queue,
        });
        let _ = TRAY.set(svc.clone());

        let (ready_tx, ready_rx) = mpsc::sync_channel::<usize>(1);
        let thread_svc = svc.clone();
        let _ = thread::Builder::new()
            .name("center-dot-tray".into())
            .spawn(move || unsafe {
                let _ = SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
                let Ok(module) = GetModuleHandleW(None) else {
                    let _ = ready_tx.send(0);
                    return;
                };
                let instance: HINSTANCE = module.into();
                let class = w!("CenterDot.TrayOwner");
                let wc = WNDCLASSEXW {
                    cbSize: size_of::<WNDCLASSEXW>() as u32,
                    lpfnWndProc: Some(tray_proc),
                    hInstance: instance,
                    lpszClassName: class,
                    ..Default::default()
                };
                RegisterClassExW(&wc);
                let Ok(hwnd) = CreateWindowExW(
                    WS_EX_TOOLWINDOW,
                    class,
                    w!("CenterDotTray"),
                    WS_POPUP,
                    0,
                    0,
                    0,
                    0,
                    None,
                    None,
                    Some(instance),
                    None,
                ) else {
                    let _ = ready_tx.send(0);
                    return;
                };

                thread_svc.refresh_icon(hwnd);
                thread_svc.hwnd.store(hwnd.0 as usize, Ordering::Release);
                thread_svc.apply_icon(hwnd, true);
                let _ = ready_tx.send(hwnd.0 as usize);

                let mut msg = MSG::default();
                while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }

                let menu = THREAD_MENU.with(|slot| slot.borrow_mut().take());
                drop(menu);
                thread_svc.hwnd.store(0, Ordering::Release);
                let (icon_raw, icon_owned) = {
                    let mut st = thread_svc.state.lock().unwrap_or_else(|e| e.into_inner());
                    (
                        std::mem::take(&mut st.icon_handle),
                        std::mem::take(&mut st.icon_owned),
                    )
                };
                if icon_raw != 0 && icon_owned {
                    let _ = DestroyIcon(HICON(icon_raw as *mut _));
                }
                let waker = {
                    let mut q = thread_svc.queue.lock().unwrap_or_else(|e| e.into_inner());
                    q.closed = true;
                    q.waker.take()
                };
                if let Some(w) = waker {
                    w.wake();
                }
            });

        let _ = ready_rx.recv();
        (svc, rx)
    }

    pub fn global() -> Option<&'static Arc<Self>> {
        TRAY.get()
    }

    /// Updates tooltip, icon, theme, and menu items.
    pub fn sync(&self, config: TrayConfig) {
        let notify = {
            let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
            let changed = st.config.tooltip != config.tooltip || st.config.icon != config.icon;
            st.config = config;
            changed
        };
        if notify {
            let raw = self.hwnd.load(Ordering::Acquire);
            if raw != 0 {
                let _ = unsafe {
                    PostMessageW(
                        Some(HWND(raw as *mut _)),
                        WM_TRAY_SYNC,
                        WPARAM(0),
                        LPARAM(0),
                    )
                };
            }
        }
    }

    /// Removes the tray icon and stops the tray thread.
    pub fn stop(&self) {
        let raw = self.hwnd.swap(0, Ordering::AcqRel);
        if raw != 0 {
            let _ = unsafe {
                SendMessageTimeoutW(
                    HWND(raw as *mut _),
                    WM_TRAY_QUIT,
                    WPARAM(0),
                    LPARAM(0),
                    SMTO_ABORTIFHUNG,
                    1000,
                    None,
                )
            };
        }
    }

    fn refresh_icon(&self, hwnd: HWND) -> bool {
        let (icon_cfg, cur_res, cur_side) = {
            let st = self.state.lock().unwrap_or_else(|e| e.into_inner());
            (st.config.icon, st.icon_res, st.icon_side)
        };
        let target_res = resolve_icon_res(icon_cfg);
        let dpi = unsafe { GetDpiForWindow(hwnd) }.max(96);
        let target_side = unsafe { GetSystemMetricsForDpi(SM_CXSMICON, dpi) }.max(16);
        if target_res == cur_res && target_side == cur_side {
            return false;
        }
        let Ok(module) = (unsafe { GetModuleHandleW(None) }) else {
            return false;
        };
        let (new_icon, new_owned) = load_icon(module.into(), target_res, target_side);
        let (old, old_owned) = {
            let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
            st.icon_res = target_res;
            st.icon_side = target_side;
            let prev_handle = std::mem::replace(&mut st.icon_handle, new_icon.0 as usize);
            let prev_owned = std::mem::replace(&mut st.icon_owned, new_owned);
            (prev_handle, prev_owned)
        };
        if old != 0 && old_owned {
            let _ = unsafe { DestroyIcon(HICON(old as *mut _)) };
        }
        true
    }

    fn apply_icon(&self, hwnd: HWND, force_readd: bool) {
        let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let mut data = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: hwnd,
            uID: TRAY_UID,
            uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP | NIF_SHOWTIP,
            uCallbackMessage: WM_TRAY_CALLBACK,
            hIcon: HICON(st.icon_handle as *mut _),
            ..Default::default()
        };
        for (slot, unit) in data
            .szTip
            .iter_mut()
            .take(127)
            .zip(st.config.tooltip.encode_utf16())
        {
            *slot = unit;
        }
        if st.added && !force_readd && unsafe { Shell_NotifyIconW(NIM_MODIFY, &data) }.as_bool() {
            return;
        }
        if unsafe { Shell_NotifyIconW(NIM_ADD, &data) }.as_bool() {
            data.Anonymous.uVersion = NOTIFYICON_VERSION_4;
            let _ = unsafe { Shell_NotifyIconW(NIM_SETVERSION, &data) };
            st.added = true;
            return;
        }
        st.added = unsafe { Shell_NotifyIconW(NIM_MODIFY, &data) }.as_bool();
    }

    fn remove_icon(&self, hwnd: HWND) {
        let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if st.added {
            let data = NOTIFYICONDATAW {
                cbSize: size_of::<NOTIFYICONDATAW>() as u32,
                hWnd: hwnd,
                uID: TRAY_UID,
                ..Default::default()
            };
            let _ = unsafe { Shell_NotifyIconW(NIM_DELETE, &data) };
            st.added = false;
        }
    }
}
