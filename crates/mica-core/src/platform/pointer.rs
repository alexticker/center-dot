//! Translate Win32 mouse messages at the boundary. State lives in WindowRuntime.
use crate::{
    Pointer, ScrollBar, WindowRuntime,
    input::{Modifiers, Phase, PointerDevice, PointerEvent, PointerKind},
};
use windows::Win32::{
    Foundation::{HWND, POINT},
    Graphics::Gdi::ScreenToClient,
    UI::{
        Input::KeyboardAndMouse::{
            GetCapture, ReleaseCapture, SetCapture, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent,
        },
        Input::Pointer::{
            GetPointerInfo, POINTER_FLAG_CANCELED, POINTER_FLAG_PRIMARY, POINTER_INFO,
        },
        WindowsAndMessaging::{
            PT_PEN, PT_TOUCH, WM_LBUTTONDBLCLK, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE,
            WM_POINTERDOWN, WM_POINTERUP, WM_POINTERUPDATE,
        },
    },
};
/// SetCapture belongs to the thread. Releasing an obsolete lease must
/// never release another window's capture.
pub(crate) struct NativeCapture(pub(crate) HWND);
impl Drop for NativeCapture {
    fn drop(&mut self) {
        if !self.0.is_invalid() && unsafe { GetCapture() } == self.0 {
            unsafe {
                let _ = ReleaseCapture();
            }
        }
    }
}
impl<A: Copy + PartialEq, P: Copy + PartialEq> WindowRuntime<A, P> {
    pub(crate) fn release_native_capture(&mut self) {
        // Remove first. ReleaseCapture can send WM_CAPTURECHANGED synchronously.
        drop(self.native_capture.take());
    }
    pub fn mouse(
        &mut self,
        hwnd: HWND,
        msg: u32,
        xy: (f32, f32),
        scroll: Option<(ScrollBar, f32)>,
        fixed: impl Fn(A) -> bool,
    ) -> Pointer<A> {
        let Some(phase) = phase(msg) else {
            return Pointer::Idle;
        };
        self.host_pointer(Some(hwnd), phase, xy, scroll, fixed)
    }

    pub(crate) fn host_pointer(
        &mut self,
        hwnd: Option<HWND>,
        phase: Phase,
        xy: (f32, f32),
        scroll: Option<(ScrollBar, f32)>,
        fixed: impl Fn(A) -> bool,
    ) -> Pointer<A> {
        self.track_interaction(|input| {
            let captured = input.captured();
            let result = input.pointer(phase, xy, scroll, fixed);
            if let Some(hwnd) = hwnd {
                input.sync_native_capture(hwnd, phase, captured);
            }
            result
        })
    }

    pub(crate) fn sync_native_capture(&mut self, hwnd: HWND, phase: Phase, captured: bool) {
        unsafe {
            if self.captured() && !captured {
                SetCapture(hwnd);
                if GetCapture() == hwnd {
                    self.native_capture = Some(NativeCapture(hwnd));
                } else {
                    self.cancel_capture();
                }
            }
            if !self.captured() {
                self.release_native_capture();
            }
            if phase == Phase::Move {
                let mut track = TRACKMOUSEEVENT {
                    cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: hwnd,
                    dwHoverTime: 0,
                };
                let _ = TrackMouseEvent(&mut track);
            }
        }
    }
}

pub(super) fn phase(msg: u32) -> Option<Phase> {
    match msg {
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => Some(Phase::Down),
        WM_LBUTTONUP => Some(Phase::Up),
        WM_MOUSEMOVE => Some(Phase::Move),
        _ => None,
    }
}

pub(super) fn client_position(hwnd: HWND, mut point: POINT, dpi: u32) -> Option<(f32, f32)> {
    if !unsafe { ScreenToClient(hwnd, &mut point) }.as_bool() {
        return None;
    }
    let scale = 96. / dpi.max(1) as f32;
    Some((point.x as f32 * scale, point.y as f32 * scale))
}

/// Touch and pen are implicitly captured by Windows. Only the primary
/// contact drives the single-focus control state machine. Leave unknown
/// devices to DefWindowProc to preserve their compatibility mouse input.
pub(super) fn contact_event(
    hwnd: HWND,
    msg: u32,
    id: u32,
    dpi: u32,
    modifiers: Modifiers,
) -> Option<PointerEvent> {
    let mut info = POINTER_INFO::default();
    unsafe { GetPointerInfo(id, &mut info) }.ok()?;
    let device = match info.pointerType {
        PT_TOUCH => PointerDevice::Touch,
        PT_PEN => PointerDevice::Pen,
        _ => return None,
    };
    if !info.pointerFlags.contains(POINTER_FLAG_PRIMARY) {
        return None;
    }
    let kind = match msg {
        _ if info.pointerFlags.contains(POINTER_FLAG_CANCELED) => PointerKind::Cancel,
        WM_POINTERDOWN => PointerKind::Down,
        WM_POINTERUPDATE => PointerKind::Move,
        WM_POINTERUP => PointerKind::Up,
        _ => return None,
    };
    Some(PointerEvent {
        kind,
        device,
        id,
        modifiers,
        position: client_position(hwnd, info.ptPixelLocation, dpi)?,
    })
}
