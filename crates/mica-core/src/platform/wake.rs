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
        graph.set_task_waker(slot.as_ref().unwrap().notifier());
    }

    /// Only a redraw request crosses threads. Detachment and invalidation
    /// synchronize so a late completion cannot target a recycled window.
    pub(crate) fn notifier(&self) -> impl Fn() + Send + 'static + use<> {
        self.notifier_with(|hwnd| invalidate(hwnd, Damage::Full))
    }

    fn notifier_with<F: Fn(HWND) + Send + 'static>(
        &self,
        notify: F,
    ) -> impl Fn() + Send + 'static + use<F> {
        let slot = self
            .notifier
            .get_or_init(|| Arc::new(Mutex::new(Some(self.hwnd.0 as usize))))
            .clone();
        move || {
            let current = slot.lock().unwrap();
            if let Some(hwnd) = *current {
                notify(HWND(hwnd as _));
            }
        }
    }
}
pub(crate) fn invalidate(hwnd: HWND, damage: Damage) {
    unsafe {
        if let Some(areas) = damage.regions() {
            for rect in areas.rects() {
                let _ = InvalidateRect(Some(hwnd), Some(rect), false);
            }
        } else {
            let _ = InvalidateRect(Some(hwnd), None, false);
        }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_worker_can_only_notify_the_host_it_was_created_for() {
        let graph = Runtime::new();
        let mut slot = None;
        // Use addresses as distinct opaque tokens. Only the recording callback
        // receives them. No signal is fired and no native window is contacted.
        let tokens = [0u8, 1];
        let [a, b] = tokens
            .each_ref()
            .map(|t| HWND(std::ptr::from_ref(t).cast_mut().cast()));
        let (send, received) = std::sync::mpsc::channel();
        let record = move |h: HWND| send.send(h.0 as usize).unwrap();
        WindowWake::attach(&mut slot, &graph, a);
        let old = slot.as_ref().unwrap().notifier_with(record.clone());
        WindowWake::attach(&mut slot, &graph, a);
        old();
        WindowWake::attach(&mut slot, &graph, b);
        let current = slot.as_ref().unwrap().notifier_with(record.clone());
        let current = std::thread::spawn(move || {
            old();
            current();
            current
        })
        .join()
        .unwrap();
        drop(slot.take());
        // Even a recycled handle has a fresh notification lifetime.
        WindowWake::attach(&mut slot, &graph, b);
        current();
        slot.as_ref().unwrap().notifier_with(record)();
        assert_eq!(
            received.try_iter().collect::<Vec<_>>(),
            [a.0 as usize, b.0 as usize, b.0 as usize]
        );
    }
}
