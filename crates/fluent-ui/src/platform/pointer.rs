//! Translate Win32 mouse messages at the boundary. State lives in WindowRuntime.
use crate::{Input, Pointer, ScrollBar, damage::Damage, input::Phase};
use windows::Win32::{
    Foundation::HWND,
    UI::{
        Input::KeyboardAndMouse::{
            GetCapture, ReleaseCapture, SetCapture, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent,
        },
        WindowsAndMessaging::{WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE},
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
impl<A: Copy + PartialEq, P: Copy + PartialEq> Input<A, P> {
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
        let phase = match msg {
            WM_LBUTTONDOWN => Phase::Down,
            WM_LBUTTONUP => Phase::Up,
            WM_MOUSEMOVE => Phase::Move,
            _ => return Pointer::Idle,
        };
        let before = (self.hovered_node(), self.scroll_hover);
        let captured = self.captured();
        let pressed = self.pressed_node();
        let global = self.top_layer().is_some() || self.scrolling();
        let result = self.pointer(phase, xy, scroll, fixed);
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
            if phase == Phase::Down
                || before.1 != self.scroll_hover
                || (phase == Phase::Up && global)
            {
                super::wake::invalidate(hwnd, Damage::Full);
            } else if before.0 != self.hovered_node() || pressed != self.pressed_node() {
                let mut damage = Damage::Empty;
                for id in [before.0, self.hovered_node(), pressed]
                    .into_iter()
                    .flatten()
                {
                    damage.include(self.node_damage(id));
                }
                super::wake::invalidate(hwnd, damage);
            }
        }
        result
    }
}
