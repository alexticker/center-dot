//! Win32 window class, reentrancy guard, DPI changes and message pump.
use super::{Application, Context, Host, frame, repaint};
use crate::{
    WindowRuntime,
    draw::{D2dCanvas, apply_win11_backdrop},
    motion, theme, uia,
};
use std::{
    any::{Any, TypeId},
    cell::RefCell,
    collections::HashMap,
    rc::Rc,
};
use windows::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::LibraryLoader::GetModuleHandleW,
    UI::{Controls::WM_MOUSELEAVE, HiDpi::*, WindowsAndMessaging::*},
};
use windows_core::{HSTRING, Result};

const SHOW: u32 = WM_APP + 92;

#[derive(Default)]
struct Windows {
    classes: HashMap<TypeId, HSTRING>,
    hosts: HashMap<isize, Rc<dyn Any>>,
    pumping: bool,
}
thread_local! { static WINDOWS: RefCell<Windows> = RefCell::default(); }

// Never hold the registry borrow across a callback. A nested message to
// another HWND must still be delivered while this window processes an event.
fn with_host<T: Application, R>(h: HWND, f: impl FnOnce(&mut Host<T>) -> R) -> Option<R> {
    let entry = WINDOWS.with_borrow(|ui| ui.hosts.get(&(h.0 as isize)).cloned())?;
    let mut host = entry
        .downcast_ref::<RefCell<Host<T>>>()?
        .try_borrow_mut()
        .ok()?;
    Some(f(&mut host))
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
            SHOW => {
                let _ = ShowWindow(h, SW_SHOW);
                return LRESULT(0);
            }
            WM_IME_SETCONTEXT => {
                return DefWindowProcW(h, msg, w, crate::ime::set_context_lparam(l));
            }
            WM_DESTROY => {
                with_host::<T, _>(h, |host| host.ctx.input.detach_window());
                return LRESULT(0);
            }
            WM_NCDESTROY => {
                let retired = WINDOWS.with_borrow_mut(|ui| ui.hosts.remove(&(h.0 as isize)));
                if retired.is_some() && WINDOWS.with_borrow(|ui| ui.pumping && ui.hosts.is_empty())
                {
                    PostQuitMessage(0);
                }
                return DefWindowProcW(h, msg, w, l);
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
                with_host::<T, _>(h, |host| host.dpi = w.0 as u16 as u32);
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
                let pending = crate::draw::DamageSet::pending(h);
                if T::INSPECTOR {
                    with_host::<T, _>(h, |host| {
                        if host.ctx.input.inspector_enabled() {
                            let mut bounds = RECT::default();
                            let _ = GetUpdateRect(h, Some(&mut bounds), false);
                            let source = std::mem::replace(&mut host.invalidation, "Window");
                            host.ctx
                                .input
                                .inspector_frame(pending.validated(bounds), source);
                            // Clear the previous overlay even when the pointer
                            // moved outside the application's update region.
                            repaint(h);
                        }
                    });
                }
                let dc = BeginPaint(h, &mut ps);
                with_host::<T, _>(h, |host| host.paint(dc, pending.validated(ps.rcPaint)));
                let _ = EndPaint(h, &ps);
                return LRESULT(0);
            }
            _ => {}
        }
        if let Some((handled, modal)) = with_host::<T, _>(h, |host| {
            let handled = host.handle(msg, w, l);
            if T::INSPECTOR
                && host.ctx.input.inspector_enabled()
                && GetUpdateRect(h, None, false).as_bool()
            {
                host.invalidation = match msg {
                    WM_MOUSEMOVE | WM_MOUSELEAVE | WM_LBUTTONDOWN | WM_LBUTTONUP
                    | WM_LBUTTONDBLCLK | WM_RBUTTONDOWN | WM_RBUTTONUP | WM_POINTERDOWN
                    | WM_POINTERUPDATE | WM_POINTERUP => "Pointer",
                    WM_MOUSEWHEEL => "Scroll",
                    WM_TIMER => "Timer",
                    WM_KEYDOWN | WM_CHAR => "Keyboard",
                    WM_SIZE => "Resize",
                    uia::ACTION => "UI Automation",
                    _ => host.invalidation,
                };
            }
            (handled, host.ctx.modal.take())
        }) {
            if let Some(run) = modal {
                let complete = run(h);
                if with_host::<T, _>(h, |host| complete(&mut host.app)).is_some() {
                    repaint(h);
                }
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
// The class carries T's window procedure (including custom non-client hit
// testing), so instances of one application type share it for the whole pump.
fn class_for<T: Application>(instance: HINSTANCE) -> Result<HSTRING> {
    let id = TypeId::of::<T>();
    if let Some(name) = WINDOWS.with_borrow(|ui| ui.classes.get(&id).cloned()) {
        return Ok(name);
    }
    let name = match WINDOWS.with_borrow(|ui| ui.classes.len()) {
        0 => HSTRING::from("Mica.Window"),
        n => HSTRING::from(format!("Mica.Window.{n}")),
    };
    unsafe {
        let class = WNDCLASSW {
            style: CS_DBLCLKS,
            hInstance: instance,
            lpszClassName: windows_core::PCWSTR(name.as_ptr()),
            lpfnWndProc: Some(procedure::<T>),
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            ..Default::default()
        };
        if RegisterClassW(&class) == 0 {
            return Err(windows_core::Error::from_thread());
        }
    }
    WINDOWS.with_borrow_mut(|ui| ui.classes.insert(id, name.clone()));
    Ok(name)
}

fn create<T: Application>(app: T, appearance: super::Appearance) -> Result<HWND> {
    unsafe {
        let canvas = D2dCanvas::for_window()?;
        let instance = GetModuleHandleW(None)?.into();
        let name = class_for::<T>(instance)?;
        let (work, dpi) = crate::popup::workarea(POINT::default());
        let size = window_size::<T>(T::INITIAL_SIZE, dpi);
        let w = size.x.min(work.right - work.left);
        let h = size.y.min(work.bottom - work.top);
        let offset = WINDOWS.with_borrow(|ui| ui.hosts.len() as i32 % 8) * 24 * dpi as i32 / 96;
        let hwnd = CreateWindowExW(
            WS_EX_APPWINDOW,
            &name,
            &HSTRING::from(T::TITLE),
            WS_OVERLAPPEDWINDOW,
            ((work.right + work.left - w) / 2 + offset).min(work.right - w),
            ((work.bottom + work.top - h) / 2 + offset).min(work.bottom - h),
            w,
            h,
            None,
            None,
            Some(instance),
            None,
        )?;
        let input = WindowRuntime::default();

        let palette = (appearance.palette)(!theme::system_apps_light_theme());
        let backdrop = apply_win11_backdrop(hwnd, palette.is_dark, false);
        let ctx = Context::<T> {
            hwnd,
            input,
            palette,
            appearance,
            scroll: 0.,
            width: 0.,
            height: 0.,
            dark: None,
            backdrop,
            animate: true,
            system_motion: motion::enabled(),
            presentation: None,
            locale: "en-US".into(),
            modal: None,
        };
        let host = Host {
            app,
            invalidation: "Window",
            tip: appearance
                .hint
                .map(|p| super::ToolTip::with_painter(p()))
                .unwrap_or_default(),
            ctx,
            canvas,
            frames: motion::FrameQueue::new(hwnd),
            ime: Default::default(),
            high_surrogate: None,
            dpi: GetDpiForWindow(hwnd).max(96),
        };
        WINDOWS.with_borrow_mut(|ui| {
            ui.hosts
                .insert(hwnd.0 as isize, Rc::new(RefCell::new(host)));
        });
        // Showing a window synchronously transfers focus and sends WM_KILLFOCUS
        // to the caller. Defer that until the app's event borrow is released.
        if let Err(e) = PostMessageW(Some(hwnd), SHOW, WPARAM(0), LPARAM(0)) {
            let _ = DestroyWindow(hwnd);
            return Err(e);
        }
        Ok(hwnd)
    }
}

impl<T: Application> Context<T> {
    /// Open an independent window on this message pump. It may have a
    /// different model and action type, and outlive the window opening it.
    pub fn open_window<U: Application>(&self, app: U) -> Result<HWND> {
        create(app, self.appearance)
    }

    /// Request closure after the current callback returns.
    pub fn close_window(&self) -> Result<()> {
        unsafe { PostMessageW(Some(self.hwnd), WM_CLOSE, WPARAM(0), LPARAM(0)) }
    }
}

/// Run the initial window and any windows it opens until the last one closes.
pub fn run<T: Application>(app: T) -> Result<()> {
    run_many([app])
}

/// Start peer windows on one UI thread. Use [Context::open_window] for
/// additional windows from an event handler, without a nested message pump.
pub fn run_many<T: Application>(apps: impl IntoIterator<Item = T>) -> Result<()> {
    run_with(apps, Default::default())
}
pub fn run_with<T: Application>(
    apps: impl IntoIterator<Item = T>,
    appearance: super::Appearance,
) -> Result<()> {
    let _session = Session::start()?;
    for app in apps {
        create(app, appearance)?;
    }
    if WINDOWS.with_borrow(|ui| ui.hosts.is_empty()) {
        return Ok(());
    }
    WINDOWS.with_borrow_mut(|ui| ui.pumping = true);
    unsafe {
        let mut msg = MSG::default();
        loop {
            match GetMessageW(&mut msg, None, 0, 0).0 {
                -1 => break Err(windows_core::Error::from_thread()),
                0 => break Ok(()),
                _ => {
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
        }
    }
}

struct Session(HINSTANCE);
impl Session {
    fn start() -> Result<Self> {
        if WINDOWS.with_borrow(|ui| !ui.classes.is_empty()) {
            return Err(ERROR_ALREADY_INITIALIZED.to_hresult().into());
        }
        unsafe {
            let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
            Ok(Self(GetModuleHandleW(None)?.into()))
        }
    }
}
impl Drop for Session {
    fn drop(&mut self) {
        // Clean up a partial startup or an external WM_QUIT as well.
        let remaining = WINDOWS.with_borrow_mut(|ui| {
            ui.pumping = false;
            ui.hosts.keys().copied().collect::<Vec<_>>()
        });
        unsafe {
            for h in remaining {
                let _ = DestroyWindow(HWND(h as _));
            }
            for name in WINDOWS.take().classes.into_values() {
                let _ = UnregisterClassW(&name, Some(self.0));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Element, ViewContext, window::Event};
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetFocus, SetFocus};

    #[derive(Default)]
    struct Model<const DETAIL: bool>(String);
    impl<const DETAIL: bool> Application for Model<DETAIL> {
        type Action = ();
        type Page = ();
        const TITLE: &'static str = if DETAIL { "Detail" } else { "Document" };
        const INSPECTOR: bool = DETAIL;
        fn view(&mut self, _: ViewContext<()>) -> Element<'_, ()> {
            Element::empty()
        }
        fn event(&mut self, _: &mut Context<Self>, event: Event<()>) -> bool {
            if let Event::Character(c) = event {
                self.0.push(c);
            }
            false
        }
    }
    type Document = Model<false>;
    type Detail = Model<true>;

    #[test]
    #[ignore = "creates and focuses peer windows on the isolated desktop"]
    fn native_window_routes_nested_messages_and_quits_only_after_last_close() -> Result<()> {
        let session = Session::start()?;
        let first = create(Document::default(), Default::default())?;
        let peer = create(Document::default(), Default::default())?;
        let send = |h, c: char| unsafe { SendMessageW(h, WM_CHAR, Some(WPARAM(c as usize)), None) };
        let child = with_host::<Document, _>(first, |host| {
            send(peer, 'b');
            host.ctx.open_window(Detail::default())
        })
        .unwrap()?;
        WINDOWS.with_borrow_mut(|ui| ui.pumping = true);
        let mut message = MSG::default();
        unsafe {
            for hwnd in [first, peer, child] {
                assert!(PeekMessageW(&mut message, Some(hwnd), SHOW, SHOW, PM_REMOVE).as_bool());
                DispatchMessageW(&message);
            }
            // SetFocus returns the previous HWND, which may be null.
            let _ = SetFocus(Some(first));
            assert_eq!(GetFocus(), first);
            // Address only the isolated test HWNDs. The opt-in window can
            // paint an inspector without acquiring focus from its peer.
            let f12 = |h| SendMessageW(h, WM_KEYDOWN, Some(WPARAM(0x7b)), None);
            f12(first);
            f12(child);
            let _ = UpdateWindow(child);
            assert_eq!(GetFocus(), first);
            assert_eq!(
                with_host::<Document, _>(first, |w| w.ctx.input.inspector_enabled()),
                Some(false)
            );
            assert_eq!(
                with_host::<Detail, _>(child, |w| w.ctx.input.inspector_enabled()),
                Some(true)
            );
            f12(child);
            assert_eq!(
                with_host::<Detail, _>(child, |w| w.ctx.input.inspector_enabled()),
                Some(false)
            );
            send(first, 'a');
            let _ = SetFocus(Some(peer));
            assert_eq!(GetFocus(), peer);
            assert_eq!(
                with_host::<Document, _>(first, |w| w.app.0.clone()).as_deref(),
                Some("a")
            );
            DestroyWindow(first)?;
            assert!(with_host::<Document, _>(first, |_| ()).is_none());
            assert_eq!(GetFocus(), peer);
            send(peer, 'c');
            assert_eq!(
                with_host::<Document, _>(peer, |w| w.app.0.clone()).as_deref(),
                Some("bc")
            );
            DestroyWindow(peer)?;
            assert!(!PeekMessageW(&mut message, None, WM_QUIT, WM_QUIT, PM_REMOVE).as_bool());
            send(child, 'd');
            let value = with_host::<Detail, _>(child, |host| {
                host.ctx.close_window()?;
                Ok::<_, windows_core::Error>(host.app.0.clone())
            })
            .unwrap()?;
            assert_eq!(value, "d");
            assert!(
                PeekMessageW(&mut message, Some(child), WM_CLOSE, WM_CLOSE, PM_REMOVE).as_bool()
            );
            DispatchMessageW(&message);
            assert!(PeekMessageW(&mut message, None, WM_QUIT, WM_QUIT, PM_REMOVE).as_bool());
        }
        drop(session);
        assert!(WINDOWS.with_borrow(|ui| ui.hosts.is_empty() && ui.classes.is_empty()));
        Ok(())
    }
}
