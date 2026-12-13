//! UI-thread invalidation. The graph can outlive the native host via signal handles.
use crate::{damage::Damage, reactive::Runtime};
use std::{
    cell::OnceCell,
    sync::{Arc, Mutex},
};
use windows::Win32::{Foundation::HWND, Graphics::Gdi::InvalidateRect};

pub(crate) struct WindowWake {
    hwnd: HWND,
    graph: Runtime,
    notifier: OnceCell<Arc<Mutex<Option<usize>>>>,
}
impl WindowWake {
    pub fn attach(slot: &mut Option<Self>, graph: &Runtime, hwnd: HWND) {
        if slot.as_ref().is_some_and(|wake| wake.hwnd == hwnd) {
            return;
        }
        // Detach a previous host before installing the next callback.
        *slot = Some(Self {
            hwnd,
            graph: graph.clone(),
            notifier: OnceCell::new(),
        });
        graph.set_damage_waker(move |damage| invalidate(hwnd, damage));
    }

    /// Only a redraw request crosses threads. Detachment and invalidation
    /// synchronize so a late completion cannot target a recycled window.
    pub(crate) fn notifier(&self) -> impl Fn() + Send + 'static + use<> {
        let slot = self
            .notifier
            .get_or_init(|| Arc::new(Mutex::new(Some(self.hwnd.0 as usize))))
            .clone();
        move || {
            let current = slot.lock().unwrap();
            if let Some(hwnd) = *current {
                invalidate(HWND(hwnd as _), Damage::Full);
            }
        }
    }
}
pub(crate) fn invalidate(hwnd: HWND, damage: Damage) {
    let rect = match &damage {
        Damage::Empty => return,
        Damage::Area(r) => Some(std::ptr::from_ref(r)),
        Damage::Full => None,
    };
    unsafe {
        let _ = InvalidateRect(Some(hwnd), rect, false);
    }
}

impl Drop for WindowWake {
    fn drop(&mut self) {
        if let Some(slot) = self.notifier.get() {
            *slot.lock().unwrap() = None;
        }
        self.graph.clear_waker();
    }
}
