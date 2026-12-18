//! Thin dedicated native Win32 thread owning ONLY the click-through `CenterDot.Overlay` window.
//!
//! Includes a fast `SetWindowPos`-only path when only `(x, y)` offset or monitor changes with the
//! same `Arc<Bitmap>`, avoiding redundant GDI DIB creation and `UpdateLayeredWindow` uploads.

use super::{Screen, monitors, overlay, selected};
use center_dot::{config::Config, mark::Bitmap};
use std::{
    sync::{
        Arc, Mutex, OnceLock,
        atomic::{AtomicBool, AtomicUsize, Ordering},
        mpsc,
    },
    thread,
};
use windows::Win32::{
    Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, WPARAM},
    System::LibraryLoader::GetModuleHandleW,
    UI::WindowsAndMessaging::*,
};
use windows_core::w;

const WM_OVERLAY_SYNC: u32 = WM_APP + 1;
const WM_OVERLAY_QUIT: u32 = WM_APP + 2;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScreenInfo {
    pub name: String,
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
    pub primary: bool,
}

impl From<&Screen> for ScreenInfo {
    fn from(s: &Screen) -> Self {
        Self {
            name: s.name.clone(),
            left: s.rect.left,
            top: s.rect.top,
            width: s.width(),
            height: s.height(),
            primary: s.primary,
        }
    }
}

struct SharedState {
    cfg: Config,
    visible: bool,
    screens: Vec<Screen>,
    cached_bitmap: Option<Arc<Bitmap>>,
    last_uploaded_ptr: usize,
    last_visible: bool,
}

pub struct OverlayService {
    hwnd: AtomicUsize,
    ok: AtomicBool,
    state: Mutex<SharedState>,
}

static SERVICE: OnceLock<Arc<OverlayService>> = OnceLock::new();

unsafe extern "system" fn overlay_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_NCHITTEST => LRESULT(HTTRANSPARENT as isize),
        WM_OVERLAY_SYNC => {
            if let Some(svc) = SERVICE.get() {
                svc.apply_on_thread(hwnd, false);
            }
            LRESULT(0)
        }
        WM_DISPLAYCHANGE => {
            if let Some(svc) = SERVICE.get() {
                svc.apply_on_thread(hwnd, true);
            }
            LRESULT(0)
        }
        WM_OVERLAY_QUIT => {
            unsafe {
                let _ = DestroyWindow(hwnd);
                PostQuitMessage(0);
            }
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wp, lp) },
    }
}

impl OverlayService {
    pub fn start(initial_cfg: Config, initial_visible: bool) -> Arc<Self> {
        let screens = monitors();
        let svc = Arc::new(Self {
            hwnd: AtomicUsize::new(0),
            ok: AtomicBool::new(true),
            state: Mutex::new(SharedState {
                cfg: initial_cfg,
                visible: initial_visible,
                screens,
                cached_bitmap: None,
                last_uploaded_ptr: 0,
                last_visible: false,
            }),
        });
        let _ = SERVICE.set(svc.clone());

        let (ready_tx, ready_rx) = mpsc::sync_channel::<usize>(1);
        let svc_thread = svc.clone();
        let _ = thread::Builder::new()
            .name("center-dot-overlay".into())
            .spawn(move || unsafe {
                let instance: HINSTANCE = match GetModuleHandleW(None) {
                    Ok(h) => h.into(),
                    Err(_) => {
                        let _ = ready_tx.send(0);
                        return;
                    }
                };
                let class = WNDCLASSW {
                    hInstance: instance,
                    lpfnWndProc: Some(overlay_proc),
                    lpszClassName: w!("CenterDot.Overlay"),
                    ..Default::default()
                };
                let _ = RegisterClassW(&class);
                let hwnd = match CreateWindowExW(
                    WS_EX_TOPMOST
                        | WS_EX_NOACTIVATE
                        | WS_EX_TOOLWINDOW
                        | WS_EX_LAYERED
                        | WS_EX_TRANSPARENT,
                    class.lpszClassName,
                    w!("CenterDot.Overlay"),
                    WS_POPUP,
                    0,
                    0,
                    1,
                    1,
                    None,
                    None,
                    Some(instance),
                    None,
                ) {
                    Ok(h) => h,
                    Err(_) => {
                        svc_thread.ok.store(false, Ordering::Relaxed);
                        let _ = ready_tx.send(0);
                        return;
                    }
                };
                svc_thread.hwnd.store(hwnd.0 as usize, Ordering::Relaxed);
                svc_thread.apply_on_thread(hwnd, false);
                let _ = ready_tx.send(hwnd.0 as usize);

                let mut msg = MSG::default();
                while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            });

        let _ = ready_rx.recv();
        svc
    }

    pub fn global() -> Option<Arc<Self>> {
        SERVICE.get().cloned()
    }

    fn apply_on_thread(&self, hwnd: HWND, refresh_monitors: bool) {
        let (cfg, visible, screen, bmp, fast_move) = {
            let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
            if refresh_monitors {
                guard.screens = monitors();
                guard.cached_bitmap = None;
                guard.last_uploaded_ptr = 0;
            }
            let visible = guard.visible;
            let screen = selected(&guard.screens, &guard.cfg).clone();
            let bmp = guard.cached_bitmap.clone();
            let cur_ptr = bmp.as_ref().map_or(0, |b| Arc::as_ptr(b) as usize);
            let fast_move =
                visible && guard.last_visible && cur_ptr != 0 && cur_ptr == guard.last_uploaded_ptr;
            guard.last_visible = visible;
            if visible {
                guard.last_uploaded_ptr = cur_ptr;
            }
            (guard.cfg.clone(), visible, screen, bmp, fast_move)
        };

        let ok = if fast_move && let Some(ref b) = bmp {
            overlay::reposition(hwnd, &screen, b, &cfg).is_ok()
        } else {
            overlay::update_with_bitmap(hwnd, &screen, &cfg, visible, bmp.as_deref()).is_ok()
        };
        self.ok.store(ok, Ordering::Relaxed);
    }

    pub fn sync_with_bitmap(&self, cfg: Config, visible: bool, bitmap: Option<Arc<Bitmap>>) {
        {
            let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
            guard.cfg = cfg;
            guard.visible = visible;
            guard.cached_bitmap = bitmap;
        }
        let raw = self.hwnd.load(Ordering::Relaxed);
        if raw != 0 {
            unsafe {
                let _ = PostMessageW(Some(HWND(raw as _)), WM_OVERLAY_SYNC, WPARAM(0), LPARAM(0));
            }
        }
    }

    pub fn screens(&self) -> Vec<ScreenInfo> {
        let fresh = monitors();
        let infos = fresh.iter().map(ScreenInfo::from).collect();
        if let Ok(mut guard) = self.state.lock() {
            guard.screens = fresh;
        }
        infos
    }

    pub fn is_ok(&self) -> bool {
        self.ok.load(Ordering::Relaxed)
    }

    pub fn stop(&self) {
        let raw = self.hwnd.swap(0, Ordering::Relaxed);
        if raw != 0 {
            unsafe {
                let _ = PostMessageW(Some(HWND(raw as _)), WM_OVERLAY_QUIT, WPARAM(0), LPARAM(0));
            }
        }
    }
}
