//! Win32 window class, reentrancy guard, DPI changes and message pump.
use super::{Application, Context, Host, frame, repaint};
use crate::{
    Input,
    draw::{D2dCanvas, apply_win11_backdrop},
    motion, theme, uia,
};
use std::cell::RefCell;
use windows::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::LibraryLoader::GetModuleHandleW,
    UI::{HiDpi::*, WindowsAndMessaging::*},
};
use windows_core::{HSTRING, Result, w};

// Only one top-level window runs on this UI thread. Its class is private to
// this process. Nested window messages never borrow an already-borrowed model.
thread_local! {static WINDOW:RefCell<Option<Box<dyn std::any::Any>>>=RefCell::new(None);}
fn with_host<T: Application, R>(f: impl FnOnce(&mut Host<T>) -> R) -> Option<R> {
    WINDOW.with(|cell| {
        let mut state = cell.try_borrow_mut().ok()?;
        let host = state.as_mut()?.downcast_mut::<Host<T>>()?;
        Some(f(host))
    })
}
unsafe extern "system" fn procedure<T: Application>(
    h: HWND,
    msg: u32,
    w: WPARAM,
    l: LPARAM,
) -> LRESULT {
    if let Some(result) = uia::message(h, msg, w, l) {
        return result;
    }
    unsafe {
        if T::TITLE_BAR_HEIGHT > 0
            && let Some(result) = frame::message::<T>(h, msg, w, l)
        {
            return result;
        }
        match msg {
            WM_IME_SETCONTEXT => {
                return DefWindowProcW(h, msg, w, crate::ime::set_context_lparam(l));
            }
            WM_DESTROY => {
                with_host::<T, _>(|host| host.ctx.input.detach_window());
                PostQuitMessage(0);
                return LRESULT(0);
            }
            WM_ERASEBKGND => return LRESULT(1),
            WM_GETMINMAXINFO => {
                let result = DefWindowProcW(h, msg, w, l);
                let dpi = GetDpiForWindow(h).max(96);
                let min = window_size::<T>(T::MIN_SIZE, dpi);
                (*(l.0 as *mut MINMAXINFO)).ptMinTrackSize = min;
                return result;
            }
            WM_DPICHANGED => {
                with_host::<T, _>(|host| host.dpi = w.0 as u16 as u32);
                let r = *(l.0 as *const RECT);
                let _ = SetWindowPos(
                    h,
                    None,
                    r.left,
                    r.top,
                    r.right - r.left,
                    r.bottom - r.top,
                    SWP_NOZORDER | SWP_NOACTIVATE,
                );
                repaint(h);
                return LRESULT(0);
            }
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                let dc = BeginPaint(h, &mut ps);
                with_host::<T, _>(|host| host.paint(dc, ps.rcPaint));
                let _ = EndPaint(h, &ps);
                return LRESULT(0);
            }
            _ => {}
        }
        if let Some((handled, modal)) = with_host::<T, _>(|host| {
            let handled = host.handle(msg, w, l);
            (handled, host.ctx.modal.take())
        }) {
            if let Some(run) = modal {
                let complete = run(h);
                with_host::<T, _>(|host| complete(&mut host.app));
                repaint(h);
            }
            if handled {
                return LRESULT(isize::from(msg == WM_APPCOMMAND));
            }
        }
        DefWindowProcW(h, msg, w, l)
    }
}
fn window_size<T: Application>((w, h): (i32, i32), dpi: u32) -> POINT {
    let mut r = RECT {
        left: 0,
        top: 0,
        right: w * dpi as i32 / 96,
        bottom: h * dpi as i32 / 96,
    };
    unsafe {
        let _ = AdjustWindowRectExForDpi(&mut r, WS_OVERLAPPEDWINDOW, false, WS_EX_APPWINDOW, dpi);
    }
    POINT {
        x: r.right - r.left,
        // A custom caption is already part of the client area.
        y: if T::TITLE_BAR_HEIGHT > 0 {
            r.bottom
        } else {
            r.bottom - r.top
        },
    }
}
/// Run on a fresh UI thread. The model and graphics resources are released on return.
pub fn run<T: Application>(app: T) -> Result<()> {
    assert!(WINDOW.with_borrow(|s| s.is_none()), "nested UI thread host");
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let canvas = D2dCanvas::for_window()?;
        let instance: HINSTANCE = GetModuleHandleW(None)?.into();
        let name = w!("FluentUI.Window");
        let class = WNDCLASSW {
            hInstance: instance,
            lpszClassName: name,
            lpfnWndProc: Some(procedure::<T>),
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            ..Default::default()
        };
        if RegisterClassW(&class) == 0 {
            return Err(windows_core::Error::from_thread());
        }
        let (work, dpi) = crate::popup::workarea(POINT::default());
        let size = window_size::<T>(T::INITIAL_SIZE, dpi);
        let w = size.x.min(work.right - work.left);
        let h = size.y.min(work.bottom - work.top);
        let result = CreateWindowExW(
            WS_EX_APPWINDOW,
            name,
            &HSTRING::from(T::TITLE),
            WS_OVERLAPPEDWINDOW,
            (work.right + work.left - w) / 2,
            (work.bottom + work.top - h) / 2,
            w,
            h,
            None,
            None,
            Some(instance),
            None,
        );
        let hwnd = match result {
            Ok(h) => h,
            Err(e) => {
                let _ = UnregisterClassW(name, Some(instance));
                return Err(e);
            }
        };
        let input = Input::default();

        let palette = theme::current_palette(!theme::system_apps_light_theme());
        let backdrop = apply_win11_backdrop(hwnd, palette.is_dark, false);
        let ctx = Context::<T> {
            hwnd,
            input,
            palette,
            scroll: 0.,
            width: 0.,
            height: 0.,
            dark: None,
            backdrop,
            animate: true,
            system_motion: motion::enabled(),
            locale: "en-US".into(),
            modal: None,
            bounded: false,
        };
        let host = Host {
            app,
            tip: Default::default(),
            ctx,
            canvas,
            frames: motion::FrameQueue::new(hwnd),
            ime: Default::default(),
            high_surrogate: None,
            dpi: GetDpiForWindow(hwnd).max(96),
        };
        WINDOW.with_borrow_mut(|cell| *cell = Some(Box::new(host)));
        let _ = ShowWindow(hwnd, SW_SHOW);
        let mut msg = MSG::default();
        let result = loop {
            match GetMessageW(&mut msg, None, 0, 0).0 {
                -1 => break Err(windows_core::Error::from_thread()),
                0 => break Ok(()),
                _ => {
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
        };
        if IsWindow(Some(hwnd)).as_bool() {
            let _ = DestroyWindow(hwnd);
        }
        WINDOW.with_borrow_mut(|cell| *cell = None);
        let _ = UnregisterClassW(name, Some(instance));
        result
    }
}
