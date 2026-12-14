//! Native UI Automation for windowless Direct2D controls.
//! COM callbacks read a snapshot. Only the owning UI thread touches live controls.
//!
//! Call [message] before borrowing the application. Build the current controls
//! with [publish], then handle [ACTION] on the UI thread by calling [take].
mod events;
mod provider;
mod snapshot;
#[cfg(test)]
mod tests;

pub use crate::accessibility::{Container, Kind, Request};
pub use snapshot::Node;
use snapshot::Snapshot;

use std::{
    cell::RefCell,
    collections::HashMap,
    sync::{Arc, Mutex},
};
use windows::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, WPARAM},
    Graphics::Gdi::{InvalidateRect, UpdateWindow},
    UI::{
        Accessibility::{IRawElementProviderSimple, UiaReturnRawElementProvider, UiaRootObjectId},
        Input::KeyboardAndMouse::{GetFocus, IsWindowEnabled},
        WindowsAndMessaging::*,
    },
};

/// Posted after a provider validates and queues an interaction request.
pub const ACTION: u32 = WM_APP + 90;
const EVENTS: u32 = WM_APP + 91;
pub const REALIZE: u32 = WM_APP + 93;

#[derive(Clone)]
struct Tree {
    hwnd: isize,
    data: Arc<Mutex<Snapshot>>,
}

impl Tree {
    fn frame(&self, dpi: u32) -> snapshot::Frame {
        let r = self.bounds(None).unwrap_or_default();
        snapshot::Frame {
            active: unsafe { GetFocus() } == self.window(),
            scale: dpi as f32 / 96.,
            client: [r.left, r.top, r.width, r.height],
        }
    }
    fn window(&self) -> HWND {
        HWND(self.hwnd as *mut _)
    }
}

// No nodes or events until an accessibility client first queries this window.
thread_local! {
    static TREES: RefCell<HashMap<isize, Tree>> = RefCell::default();
}

pub(crate) fn active(h: HWND) -> bool {
    TREES.with_borrow(|m| m.contains_key(&(h.0 as isize)))
}

fn lookup(h: HWND) -> Option<Tree> {
    TREES.with_borrow(|m| m.get(&(h.0 as isize)).cloned())
}

/// Publish a lazily built frame in DIPs. Only called by the window's thread.
pub fn publish(h: HWND, dpi: u32, build: impl FnOnce() -> Vec<Node>) {
    let Some(tree) = lookup(h) else { return };
    let mut nodes = build();
    let frame = tree.frame(dpi);
    for n in &mut nodes {
        frame.prepare(n)
    }
    let changed = {
        let mut data = tree.data.lock().unwrap();
        data.frame = frame;
        data.publish(nodes)
    };
    post_events(h, changed);
}
pub(crate) fn patch(h: HWND, dpi: u32, total: usize, updates: Vec<(usize, Node)>) -> bool {
    let Some(tree) = lookup(h) else { return false };
    let frame = tree.frame(dpi);
    let changed = tree.data.lock().unwrap().patch(frame, total, updates);
    post_events(h, changed == Some(true));
    changed.is_some()
}
/// Exercise the native snapshot differ without creating providers or sending
/// notifications to the input desktop. IDs are local to this pair of frames.
pub(crate) fn compare_frames(
    old: &crate::testing::Snapshot,
    new: &crate::testing::Snapshot,
) -> crate::testing::SemanticChanges {
    let mut data = Snapshot::default();
    for (i, frame) in [old, new].into_iter().enumerate() {
        data.frame = snapshot::Frame {
            scale: frame.dpi as f32 / 96.,
            client: [0., 0., frame.size.0 as f64, frame.size.1 as f64],
            active: true,
        };
        let mut nodes = frame.nodes.clone();
        for n in &mut nodes {
            data.frame.prepare(n);
        }
        data.publish(nodes);
        if i == 0 {
            data.changes();
        }
    }
    let Some(changes) = data.changes() else {
        return Default::default();
    };
    crate::testing::SemanticChanges {
        structure: changes.structure,
        focus: changes
            .focus
            .and_then(|id| data.index(id))
            .map(|index| data.nodes[index].key.clone()),
        properties: changes.properties.into_iter().map(|(_, n)| n.key).collect(),
    }
}
fn post_events(h: HWND, changed: bool) {
    if changed {
        unsafe {
            let _ = PostMessageW(Some(h), EVENTS, WPARAM(0), LPARAM(0));
        }
    }
}

pub(crate) fn take_realization(h: HWND) -> Option<(u64, usize)> {
    let tree = lookup(h)?;
    let mut data = tree.data.lock().unwrap();
    let (id, index, revision) = data.realizations.pop_front()?;
    Some((data.realization(id, index, revision)?, index))
}

/// Resolve a queued request against the most recently published frame.
pub fn take(h: HWND) -> Option<(usize, String, Request)> {
    take_checked(h, |_, _| true)
}

/// Also verify the current input target against its published identity.
/// The callback runs on the UI thread after releasing the provider lock.
pub fn take_checked(
    h: HWND,
    current: impl FnOnce(usize, Option<u64>) -> bool,
) -> Option<(usize, String, Request)> {
    let tree = lookup(h)?;
    let action = tree.data.lock().unwrap().take()?;
    if !unsafe { IsWindowVisible(h).as_bool() && IsWindowEnabled(h).as_bool() }
        || !current(action.target, action.identity)
    {
        return None;
    }
    Some((action.target, action.key, action.request))
}

/// Run before borrowing application state. UIA calls can pump nested messages.
pub fn message(h: HWND, msg: u32, w: WPARAM, l: LPARAM) -> Option<LRESULT> {
    unsafe {
        match msg {
            ACTION | REALIZE => {
                // A previous action can replace the page before WM_PAINT runs.
                // Refresh the hit list before resolving the pending runtime ID.
                let _ = UpdateWindow(h);
                None
            }
            WM_GETOBJECT if l.0 as i32 == UiaRootObjectId => {
                let tree = TREES.with_borrow_mut(|m| {
                    m.entry(h.0 as isize)
                        .or_insert_with(|| Tree {
                            hwnd: h.0 as isize,
                            data: Arc::default(),
                        })
                        .clone()
                });
                if tree.data.lock().unwrap().nodes.is_empty() {
                    let _ = InvalidateRect(Some(h), None, false);
                    let _ = UpdateWindow(h);
                }
                let provider: IRawElementProviderSimple = tree.root().into();
                Some(UiaReturnRawElementProvider(h, w, l, &provider))
            }
            EVENTS => {
                if let Some(tree) = lookup(h) {
                    tree.events();
                }
                Some(LRESULT(0))
            }
            WM_NCDESTROY => {
                if let Some(tree) = TREES.with_borrow_mut(|m| m.remove(&(h.0 as isize))) {
                    tree.data.lock().unwrap().dead = true;
                    UiaReturnRawElementProvider(h, WPARAM(0), LPARAM(0), None);
                }
                None
            }
            WM_SETFOCUS | WM_KILLFOCUS | WM_MOVE | WM_SHOWWINDOW => {
                if lookup(h).is_some() {
                    let _ = InvalidateRect(Some(h), None, false);
                }
                None
            }
            _ => None,
        }
    }
}
