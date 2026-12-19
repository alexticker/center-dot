//! Native Windows system tray icon (`Shell_NotifyIconW`, `NOTIFYICON_VERSION_4`) hosting a
//! synchronous native Windows 11 WinUI 3 Acrylic `MenuFlyout` (`tray_menu.rs`) on the exact same
//! Win32 thread for guaranteed foreground focus, instant outside-click dismissal, and exact
//! upper-right-of-cursor placement.

use super::tray_menu::{self, MenuAction, TrayMenuModel};
use std::{
    collections::VecDeque,
    future::Future,
    pin::Pin,
    sync::{
        Arc, Mutex, OnceLock,
        atomic::{AtomicUsize, Ordering},
        mpsc,
    },
    task::{Context, Poll, Waker},
    thread,
};
use windows::Win32::{
    Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, WPARAM},
    System::{
        LibraryLoader::GetModuleHandleW,
        Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW},
    },
    UI::{
        HiDpi::{GetDpiForWindow, GetSystemMetricsForDpi},
        Shell::{
            NIF_ICON, NIF_MESSAGE, NIF_SHOWTIP, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY,
            NIM_SETVERSION, NIN_SELECT, NOTIFYICON_VERSION_4, NOTIFYICONDATAW, Shell_NotifyIconW,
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

pub type TrayAction = MenuAction;

struct Queue {
    events: VecDeque<TrayAction>,
    waker: Option<Waker>,
    closed: bool,
}

#[derive(Clone)]
pub struct TrayReceiver {
    queue: Arc<Mutex<Queue>>,
}

impl TrayReceiver {
    pub fn next(&self) -> impl Future<Output = Option<TrayAction>> + '_ {
        struct Next<'a>(&'a Mutex<Queue>);
        impl Future for Next<'_> {
            type Output = Option<TrayAction>;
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
    tooltip: String,
    menu: TrayMenuModel,
    icon_handle: usize,
    icon_resource_id: usize,
    icon_side: i32,
    added: bool,
}

pub struct TrayService {
    hwnd: AtomicUsize,
    taskbar_msg: u32,
    state: Mutex<TrayState>,
    queue: Arc<Mutex<Queue>>,
}

static TRAY_SERVICE: OnceLock<Arc<TrayService>> = OnceLock::new();

fn push_action(queue: &Mutex<Queue>, action: TrayAction) {
    let waker = {
        let mut q = queue.lock().unwrap_or_else(|e| e.into_inner());
        q.events.push_back(action);
        q.waker.take()
    };
    if let Some(w) = waker {
        w.wake();
    }
}

fn fill_tip(dst: &mut [u16; 128], text: &str) {
    dst.fill(0);
    for (slot, unit) in dst.iter_mut().take(127).zip(text.encode_utf16()) {
        *slot = unit;
    }
}

fn system_taskbar_light_theme() -> bool {
    let mut data = 0u32;
    let mut size = size_of::<u32>() as u32;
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

fn tray_icon_resource_id(light_taskbar: bool, visible: bool) -> usize {
    match (light_taskbar, visible) {
        (true, true) => 1,
        (false, true) => 2,
        (true, false) => 3,
        (false, false) => 4,
    }
}

fn tray_icon_side(hwnd: HWND) -> i32 {
    let dpi = unsafe { GetDpiForWindow(hwnd) };
    let dpi = if dpi == 0 { 96 } else { dpi };
    unsafe { GetSystemMetricsForDpi(SM_CXSMICON, dpi) }.max(16)
}

unsafe fn load_tray_icon(instance: HINSTANCE, resource_id: usize, side: i32) -> HICON {
    // Win32 `MAKEINTRESOURCEW(id)` encodes resource IDs 1..=4 in the low word of the pointer.
    #[allow(clippy::manual_dangling_ptr)]
    let res = PCWSTR(resource_id as *const u16);
    if let Ok(handle) =
        unsafe { LoadImageW(Some(instance), res, IMAGE_ICON, side, side, LR_DEFAULTCOLOR) }
        && !handle.0.is_null()
    {
        return HICON(handle.0);
    }
    unsafe { LoadIconW(Some(instance), res) }
        .or_else(|_| unsafe { LoadIconW(None, IDI_APPLICATION) })
        .unwrap_or_default()
}

unsafe extern "system" fn tray_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if let Some(svc) = TRAY_SERVICE.get() {
        if svc.taskbar_msg != 0 && msg == svc.taskbar_msg {
            svc.refresh_icon(hwnd);
            svc.apply_icon(hwnd, true);
            return LRESULT(0);
        }
        match msg {
            WM_TRAY_CALLBACK => {
                let code = (lp.0 as u32) & 0xFFFF;
                if code == NIN_SELECT || code == NIN_KEYSELECT {
                    tray_menu::hide();
                    let _ = unsafe { AllowSetForegroundWindow(ASFW_ANY) };
                    push_action(&svc.queue, TrayAction::OpenSettings);
                } else if code == WM_CONTEXTMENU {
                    let mut pt = POINT::default();
                    if unsafe { GetCursorPos(&mut pt) }.is_err() {
                        pt.x = i32::from(wp.0 as u16 as i16);
                        pt.y = i32::from((wp.0 >> 16) as u16 as i16);
                    }
                    let model = svc
                        .state
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .menu
                        .clone();
                    tray_menu::show_at_cursor(pt, model);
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
                tray_menu::destroy();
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

impl TrayService {
    pub fn start(
        initial_tooltip: String,
        initial_menu: TrayMenuModel,
    ) -> (Arc<Self>, TrayReceiver) {
        let queue = Arc::new(Mutex::new(Queue {
            events: VecDeque::new(),
            waker: None,
            closed: false,
        }));
        let rx = TrayReceiver {
            queue: queue.clone(),
        };
        if let Some(existing) = TRAY_SERVICE.get() {
            existing.sync(&initial_tooltip, initial_menu);
            return (
                existing.clone(),
                TrayReceiver {
                    queue: existing.queue.clone(),
                },
            );
        }

        let taskbar_msg = unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) };
        let svc = Arc::new(Self {
            hwnd: AtomicUsize::new(0),
            taskbar_msg,
            state: Mutex::new(TrayState {
                tooltip: initial_tooltip,
                menu: initial_menu,
                icon_handle: 0,
                icon_resource_id: 0,
                icon_side: 0,
                added: false,
            }),
            queue,
        });
        let _ = TRAY_SERVICE.set(svc.clone());

        let (ready_tx, ready_rx) = mpsc::sync_channel::<usize>(1);
        let svc_thread = svc.clone();
        let _ = thread::Builder::new()
            .name("center-dot-tray".into())
            .spawn(move || unsafe {
                let instance: HINSTANCE = match GetModuleHandleW(None) {
                    Ok(h) => h.into(),
                    Err(_) => {
                        let _ = ready_tx.send(0);
                        return;
                    }
                };
                let class_name = w!("CenterDot.Tray");
                let wc = WNDCLASSEXW {
                    cbSize: size_of::<WNDCLASSEXW>() as u32,
                    lpfnWndProc: Some(tray_proc),
                    hInstance: instance,
                    lpszClassName: class_name,
                    ..Default::default()
                };
                RegisterClassExW(&wc);

                let hwnd = match CreateWindowExW(
                    WS_EX_TOOLWINDOW,
                    class_name,
                    w!("CenterDot Tray"),
                    WS_POPUP,
                    0,
                    0,
                    0,
                    0,
                    None,
                    None,
                    Some(instance),
                    None,
                ) {
                    Ok(h) => h,
                    Err(_) => {
                        let _ = ready_tx.send(0);
                        return;
                    }
                };

                let q = svc_thread.queue.clone();
                tray_menu::init(instance, hwnd, move |action| {
                    push_action(&q, action);
                });

                svc_thread.refresh_icon(hwnd);
                svc_thread.hwnd.store(hwnd.0 as usize, Ordering::Release);
                svc_thread.apply_icon(hwnd, true);
                let _ = ready_tx.send(hwnd.0 as usize);

                let mut msg = MSG::default();
                while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }

                svc_thread.hwnd.store(0, Ordering::Release);
                let icon_raw = {
                    let mut st = svc_thread.state.lock().unwrap_or_else(|e| e.into_inner());
                    let h = st.icon_handle;
                    st.icon_handle = 0;
                    h
                };
                if icon_raw != 0 {
                    let _ = DestroyIcon(HICON(icon_raw as *mut _));
                }
                let waker = {
                    let mut q = svc_thread.queue.lock().unwrap_or_else(|e| e.into_inner());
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
        TRAY_SERVICE.get()
    }

    pub fn sync(&self, tooltip: &str, menu: TrayMenuModel) {
        let needs_update = {
            let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
            let vis_changed = st.menu.visible != menu.visible;
            st.menu = menu;
            let tip_changed = if st.tooltip == tooltip {
                false
            } else {
                st.tooltip.clear();
                st.tooltip.push_str(tooltip);
                true
            };
            vis_changed || tip_changed
        };
        if needs_update {
            let raw = self.hwnd.load(Ordering::Acquire);
            if raw != 0 {
                unsafe {
                    let _ = PostMessageW(
                        Some(HWND(raw as *mut _)),
                        WM_TRAY_SYNC,
                        WPARAM(0),
                        LPARAM(0),
                    );
                }
            }
        }
    }

    pub fn stop(&self) {
        let raw = self.hwnd.swap(0, Ordering::AcqRel);
        if raw != 0 {
            unsafe {
                let _ = PostMessageW(
                    Some(HWND(raw as *mut _)),
                    WM_TRAY_QUIT,
                    WPARAM(0),
                    LPARAM(0),
                );
            }
        }
    }

    fn refresh_icon(&self, hwnd: HWND) -> bool {
        let (visible, current_res, current_side) = {
            let st = self.state.lock().unwrap_or_else(|e| e.into_inner());
            (st.menu.visible, st.icon_resource_id, st.icon_side)
        };
        let target_res = tray_icon_resource_id(system_taskbar_light_theme(), visible);
        let target_side = tray_icon_side(hwnd);
        if target_res == current_res && target_side == current_side {
            return false;
        }
        let Ok(module) = (unsafe { GetModuleHandleW(None) }) else {
            return false;
        };
        let new_icon = unsafe { load_tray_icon(module.into(), target_res, target_side) };
        let old_raw = {
            let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
            let old = st.icon_handle;
            st.icon_handle = new_icon.0 as usize;
            st.icon_resource_id = target_res;
            st.icon_side = target_side;
            old
        };
        if old_raw != 0 {
            unsafe {
                let _ = DestroyIcon(HICON(old_raw as *mut _));
            }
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
        fill_tip(&mut data.szTip, &st.tooltip);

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
