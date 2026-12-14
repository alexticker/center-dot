use crate::WindowRuntime;
use windows::Win32::{
    Foundation::HWND,
    UI::{Input::KeyboardAndMouse::GetCapture, WindowsAndMessaging::WM_LBUTTONDOWN},
};
use windows::Win32::{
    Graphics::Gdi::{GetUpdateRect, ValidateRect},
    UI::WindowsAndMessaging::{
        CreateWindowExW, DestroyWindow, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_POPUP, WS_VISIBLE,
    },
};
use windows_core::{Result, w};

// A hidden HWND has no update region. Use non-activating tool windows
// outside the virtual desktop so the test can read the real region.
pub(super) struct Window(pub(super) HWND);
impl Drop for Window {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyWindow(self.0);
        }
    }
}
impl Window {
    pub(super) fn new(x: i32) -> Result<Self> {
        unsafe {
            CreateWindowExW(
                WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW,
                w!("STATIC"),
                None,
                WS_POPUP | WS_VISIBLE,
                x,
                -31000,
                24,
                24,
                None,
                None,
                None,
                None,
            )
            .map(Self)
        }
    }
    fn pending(&self) -> bool {
        unsafe { GetUpdateRect(self.0, None, false).as_bool() }
    }
    fn validate(&self) {
        assert!(unsafe { ValidateRect(Some(self.0), None) }.as_bool());
    }
}
#[test]
#[ignore = "creates native windows, run on an idle desktop"]
fn reactive_repaints_follow_only_the_live_window() -> Result<()> {
    let first = Window::new(-31000)?;
    let next = Window::new(-30960)?;
    let mut input = WindowRuntime::<u8>::default();
    let value = input.reactive().signal(0);
    let observed = value.clone();
    let owner = input.reactive().scope();
    owner.bind(move || observed.get(), |_| {});
    input.begin_frame(first.0);
    input.end_pass();
    first.validate();
    next.validate();
    value.set(1);
    assert!(first.pending() && !next.pending());
    first.validate();
    input.begin_frame(next.0);
    input.end_pass();
    value.set(2);
    assert!(!first.pending() && next.pending());
    next.validate();
    input.detach_window();
    value.set(3);
    assert!(!first.pending() && !next.pending());
    input.begin_frame(first.0);
    input.end_pass();
    drop(input);
    value.set(4);
    assert!(!first.pending());
    Ok(())
}

#[test]
#[ignore = "uses Win32 mouse capture, run on an idle desktop"]
fn release_capture_on_removal_and_drop_without_stealing_another_windows_capture() -> Result<()> {
    use crate::draw::rect_f;
    let first = Window::new(-30920)?;
    let other = Window::new(-30880)?;
    let mut input = WindowRuntime::<u8>::default();
    let mut second = WindowRuntime::<u8>::default();
    let press = |w: &mut WindowRuntime<u8>, window: &Window| {
        w.begin_frame(window.0);
        w.register(rect_f(0., 0., 24., 24.), 1, || {
            ("test".into(), crate::accessibility::Kind::Button)
        });
        w.end_pass();
        w.mouse(window.0, WM_LBUTTONDOWN, (3., 3.), None, |_| false);
        assert_eq!(unsafe { GetCapture() }, window.0);
    };
    press(&mut input, &first);
    input.begin_frame(first.0);
    input.end_pass();
    assert!(unsafe { GetCapture() }.is_invalid());
    press(&mut input, &first);
    press(&mut second, &other);
    input.cancel_capture();
    assert_eq!(unsafe { GetCapture() }, other.0);
    drop(second);
    assert!(unsafe { GetCapture() }.is_invalid());
    Ok(())
}

#[test]
#[ignore = "shows a native tray flyout on the isolated test desktop"]
fn tray_flyout_uses_the_cursor_when_the_icon_is_missing_and_stops_when_hidden() -> Result<()> {
    use super::popup::{Popup, workarea};
    use windows::Win32::{
        Foundation::{POINT, RECT},
        UI::WindowsAndMessaging::*,
    };

    let owner = Window::new(-31000)?;
    let menu = Window::new(-30960)?;
    let popup = Popup::menu(184, 2, 1, 7, 1);
    let (work, dpi) = workarea(POINT::default());
    let cursor = POINT {
        x: work.right - 16 * dpi as i32 / 96,
        y: work.bottom - 1,
    };
    // No notification icon was registered. The menu should flip left at the edge.
    let mut slide = popup.show(menu.0, owner.0, cursor, false);
    popup.tick(menu.0, &mut slide);
    let mut bounds = RECT::default();
    unsafe {
        GetWindowRect(menu.0, &mut bounds)?;
        assert_eq!(bounds.right, cursor.x);
        assert!(bounds.left >= work.left && bounds.top < cursor.y);
        let _ = ShowWindow(menu.0, SW_HIDE);
    }
    popup.tick(menu.0, &mut slide);
    assert!(slide.is_none());
    Ok(())
}
