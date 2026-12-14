//! Single-threaded reactive properties. Keep one [Runtime] per UI graph,
//! and one [Scope] per mounted component. Dropping a scope disconnects its
//! bindings, effects and memos. Signals can outlive any number of mounts.
//!
//! ```
//! use mica_core::reactive::Runtime;
//! let rt = Runtime::new();
//! let owner = rt.scope();
//! let count = rt.signal(1);
//! let doubled = owner.memo({
//!     let count = count.clone();
//!     move || count.get() * 2
//! });
//! owner.bind(move || doubled.get(), |n| println!("{n}"));
//! rt.batch(|| { count.set(2); count.set(3); }); // prints 6 once
//! ```

mod graph;
mod prop;
pub use prop::{IntoProp, Prop, bind};
mod selector;
pub use selector::{Selector, SetSelector};
mod task;
pub use task::{Cancellation, Task};
mod resource;
pub use resource::{Resource, ResourceState};
#[cfg(test)]
mod tests;

use graph::{Job, Jobs, Output, Source};
use std::{
    cell::{Cell, OnceCell, RefCell},
    collections::VecDeque,
    rc::{Rc, Weak},
};

use crate::damage::Damage;
type Waker = Rc<dyn Fn(Damage)>;

#[derive(Default)]
struct Scheduler {
    next: Cell<u64>,
    turn: Cell<u64>,
    observer: Cell<Option<Rc<Job>>>,
    deferred: Cell<bool>,
    queue: RefCell<VecDeque<Weak<Job>>>,
    selectors: RefCell<Vec<Weak<Job>>>,
    waker: RefCell<Option<Waker>>,
    // None outside delivery. A nested request extends the pending region.
    pending_wake: Cell<Option<Damage>>,
    resources: OnceCell<resource::Resources>,
}

/// Explicit tracking context. Reading a signal from another runtime does
/// not create a dependency. All handles stay on the owning UI thread.
#[derive(Clone, Default)]
pub struct Runtime(Rc<Scheduler>);

impl Runtime {
    pub fn new() -> Self {
        Self::default()
    }

    /// Replace the host callback requesting a frame. Called at most once
    /// per flush when an active effect runs or a binding writes a new value.
    /// Initial delivery during mounting does not request another frame.
    /// This leaves the worker callback installed by [Self::set_task_waker] intact.
    /// Avoid capturing this runtime strongly in the callback.
    pub fn set_waker(&self, wake: impl Fn() + 'static) {
        self.set_damage_waker(move |_| wake());
    }

    pub(crate) fn set_damage_waker(&self, wake: impl Fn(Damage) + 'static) {
        self.clear_damage_waker();
        self.0.waker.replace(Some(Rc::new(wake)));
    }

    /// Detach both frame and worker callbacks before destroying the host.
    pub fn clear_waker(&self) {
        self.clear_damage_waker();
        self.clear_task_waker();
    }

    fn clear_damage_waker(&self) {
        self.0.waker.take();
        if self.0.pending_wake.get().is_some() {
            self.0.pending_wake.set(Some(Damage::Empty));
        }
    }

    pub fn scope(&self) -> Scope {
        Scope {
            runtime: self.clone(),
            jobs: OnceCell::default(),
            cleanups: RefCell::default(),
            mounts: RefCell::default(),
            disposed: Cell::default(),
        }
    }

    pub fn signal<T>(&self, value: T) -> Signal<T> {
        Signal {
            runtime: self.clone(),
            source: Rc::default(),
            value: Rc::new(RefCell::new(Rc::new(value))),
        }
    }

    /// Writes take effect immediately. Effects run at the end of the
    /// outermost batch. Memo reads within the batch see the latest values.
    pub fn batch<R>(&self, f: impl FnOnce() -> R) -> R {
        let value = graph::during(&self.0.deferred, true, f);
        self.flush();
        value
    }

    /// Merge all explicit invalidations and binding writes from an event
    /// before waking the host. Plain model edits have no binding damage.
    pub fn window_event(&self, event: impl FnOnce() -> bool, fallback: bool) -> bool {
        let pending = &self.0.pending_wake;
        let (handled, damage) = graph::during(pending, Some(Damage::Empty), || {
            let handled = self.batch(event);
            (handled, pending.get().unwrap())
        });
        self.wake(if damage == Damage::Empty && (handled || fallback) {
            Damage::Full
        } else {
            damage
        });
        handled
    }

    pub fn untrack<R>(&self, f: impl FnOnce() -> R) -> R {
        self.observe(None, f)
    }
}

/// Shared mutable state. Cloning the handle shares the value.
pub struct Signal<T> {
    runtime: Runtime,
    source: Rc<Source>,
    value: Rc<RefCell<Rc<T>>>,
}

impl<T> Clone for Signal<T> {
    fn clone(&self) -> Self {
        Self {
            runtime: self.runtime.clone(),
            source: self.source.clone(),
            value: self.value.clone(),
        }
    }
}

impl<T> Signal<T> {
    /// Subscribe to this value without cloning its contents.
    pub fn snapshot(&self) -> Rc<T> {
        self.runtime.track(&self.source);
        self.value.borrow().clone()
    }

    fn commit(&self, value: T) {
        self.value.replace(Rc::new(value));
        self.source
            .version
            .set(self.source.version.get().wrapping_add(1));
    }
}

impl<T: Clone> Signal<T> {
    pub fn get(&self) -> T {
        (*self.snapshot()).clone()
    }

    /// Read without subscribing the current computation.
    pub fn peek(&self) -> T {
        let value = self.value.borrow().clone();
        (*value).clone()
    }
}

impl<T: PartialEq> Signal<T> {
    fn replace(&self, value: T) -> bool {
        let previous = self.value.borrow().clone();
        if *previous == value {
            return false;
        }
        self.commit(value);
        true
    }

    pub fn set(&self, value: T) -> bool {
        if !self.replace(value) {
            return false;
        }
        self.runtime.notify(&self.source);
        true
    }

    /// Edit an untracked snapshot with no internal borrow held.
    pub fn update(&self, f: impl FnOnce(&mut T)) -> bool
    where
        T: Clone,
    {
        let mut value = self.peek();
        f(&mut value);
        self.set(value)
    }
}

/// Derived state computed once at creation, then on demand. After disposal
/// reads return the last computed value.
#[derive(Clone)]
pub struct Memo<T>(Signal<Option<T>>);

impl<T: Clone> Memo<T> {
    pub fn get(&self) -> T {
        self.0.runtime.pull_memo(&self.0.source);
        self.0.get().expect("memo not initialized")
    }
    pub fn peek(&self) -> T {
        self.0.runtime.pull_memo(&self.0.source);
        self.0.peek().expect("memo not initialized")
    }
}

/// The scope owns this subscription. Keep the handle only to stop it early.
pub struct Effect(Weak<Job>);

impl Effect {
    pub fn dispose(&self) {
        if let Some(job) = self.0.upgrade() {
            job.stop();
        }
    }
}

/// Owns subscriptions for the lifetime of a mounted component. Avoid
/// capturing an `Rc<Scope>` in its own callbacks, which creates a cycle.
pub struct Scope {
    runtime: Runtime,
    // Static components do not need to allocate a subscription table.
    jobs: OnceCell<Rc<Jobs>>,
    cleanups: RefCell<Vec<Box<dyn FnOnce()>>>,
    mounts: RefCell<Vec<Box<dyn FnOnce()>>>,
    disposed: Cell<bool>,
}

impl Scope {
    /// Register during a component factory. Invoked once, after its first
    /// presentation commits. Standalone measurement never invokes this hook.
    pub fn on_mount(&self, callback: impl FnOnce() + 'static) {
        if !self.disposed.get() {
            let context = crate::Context::current();
            self.mounts
                .borrow_mut()
                .push(Box::new(move || context.run(callback)));
        }
    }
    pub(crate) fn take_mounts(&self) -> Vec<Box<dyn FnOnce()>> {
        self.mounts.take()
    }
    pub fn runtime(&self) -> &Runtime {
        &self.runtime
    }

    /// Follow reads made by the latest run. The first run is synchronous.
    /// Panicking callbacks are disconnected before unwinding to the caller.
    pub fn effect(&self, mut f: impl FnMut() + 'static) -> Effect {
        self.start(
            Output::Effect,
            Box::new(move || {
                f();
                true
            }),
        )
    }

    /// Only reads in `read` are tracked. Deliver the initial value, then
    /// distinct updates. The sink can freely read or write other signals.
    pub fn bind<T: Clone + PartialEq + 'static>(
        &self,
        mut read: impl FnMut() -> T + 'static,
        mut write: impl FnMut(T) + 'static,
    ) -> Effect {
        let rt = self.runtime.clone();
        let mut last = None;
        self.start(
            Output::Effect,
            Box::new(move || {
                let value = read();
                if last.as_ref() == Some(&value) {
                    return false;
                }
                last = Some(value.clone());
                rt.untrack(|| write(value));
                true
            }),
        )
    }

    /// Derivations must be pure. Downstream subscribers only run when the
    /// derived result changed, even when multiple inputs changed together.
    pub fn memo<T: Clone + PartialEq + 'static>(
        &self,
        mut read: impl FnMut() -> T + 'static,
    ) -> Memo<T> {
        let slot = self.runtime.signal(None);
        let output = slot.clone();
        self.start(
            Output::Memo(Rc::downgrade(&slot.source)),
            Box::new(move || {
                // Readers were marked when the upstream signal changed.
                output.replace(Some(read()))
            }),
        );
        Memo(slot)
    }

    pub fn on_cleanup(&self, f: impl FnOnce() + 'static) {
        if self.disposed.get() {
            self.runtime.untrack(f);
        } else {
            let context = crate::Context::current();
            self.cleanups
                .borrow_mut()
                .push(Box::new(move || context.run(f)));
        }
    }

    /// Stop subscriptions first, then run cleanup callbacks in reverse order.
    pub fn dispose(&self) {
        if self.disposed.replace(true) {
            return;
        }
        let cleanups = self.cleanups.take();
        drop(self.mounts.take());
        self.runtime.untrack(|| {
            self.runtime.batch(|| {
                if let Some(jobs) = self.jobs.get() {
                    for job in jobs.take().into_values().rev() {
                        job.stop();
                    }
                }
                for cleanup in cleanups.into_iter().rev() {
                    cleanup();
                }
            })
        });
    }
}

impl Drop for Scope {
    fn drop(&mut self) {
        self.dispose();
    }
}
