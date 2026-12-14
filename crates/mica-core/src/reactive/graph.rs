//! Push invalidation to reachable effects, pull memo results on demand.
//! Graph edges are weak in both directions. Only a scope owns jobs.
use super::{Effect, Runtime, Scheduler, Scope};
use crate::damage::{Damage, PaintRegion};
use std::{
    cell::{Cell, RefCell},
    collections::BTreeMap,
    rc::{Rc, Weak},
};

const FEEDBACK_LIMIT: u16 = 10_000;

thread_local! {
    // A callback can synchronously enter another window's runtime. Only the
    // innermost runtime may collect dependencies until that callback returns.
    // This is an identity token only. The runtime is borrowed for the call.
    static ACTIVE: Cell<*const Scheduler> = const { Cell::new(std::ptr::null()) };
}

/// Restore the previous frame even if user code unwinds.
pub(super) fn during<T, R>(slot: &Cell<T>, value: T, f: impl FnOnce() -> R) -> R {
    struct Restore<'a, T>(&'a Cell<T>, Cell<T>);
    impl<T> Drop for Restore<'_, T> {
        fn drop(&mut self) {
            self.0.swap(&self.1);
        }
    }
    let _guard = Restore(slot, Cell::new(slot.replace(value)));
    f()
}

#[derive(Default)]
pub(super) struct Source {
    pub(super) unobserved: std::cell::OnceCell<Box<dyn Fn()>>,
    pub(super) version: Cell<u64>,
    producer: RefCell<Weak<Job>>,
    pub(super) observers: RefCell<BTreeMap<u64, Weak<Job>>>,
}

// True when a flush delivered a change to the consumer.
type Callback = Box<dyn FnMut() -> bool>;
pub(super) type Jobs = RefCell<BTreeMap<u64, Rc<Job>>>;

pub(super) enum Output {
    Effect,
    Selector,
    Memo(Weak<Source>),
}

pub(super) struct Job {
    id: u64,
    owner: Weak<Jobs>,
    callback: Cell<Option<Callback>>,
    context: crate::Context,
    output: Output,
    region: std::cell::OnceCell<PaintRegion>,
    inputs: RefCell<Vec<(Weak<Source>, u64)>>,
    pending: Cell<bool>,
    running: Cell<bool>,
    runs: Cell<(u64, u16)>,
    stopped: Cell<bool>,
}

impl Effect {
    /// A retained leaf with fixed layout can limit the native wake region.
    pub(crate) fn in_region(&self, region: PaintRegion) {
        if let Some(job) = self.0.upgrade() {
            let _ = job.region.set(region);
        }
    }
}

impl Job {
    fn unlink(&self) {
        for (src, _) in self.inputs.borrow_mut().drain(..) {
            if let Some(src) = src.upgrade() {
                let empty = {
                    let mut observers = src.observers.borrow_mut();
                    observers.remove(&self.id);
                    observers.is_empty()
                };
                if empty && let Some(remove) = src.unobserved.get() {
                    remove();
                }
            }
        }
    }

    pub(super) fn stop(&self) {
        if !self.stopped.replace(true) {
            self.unlink();
            if let Some(jobs) = self.owner.upgrade() {
                jobs.borrow_mut().remove(&self.id);
            }
            self.callback.take();
        }
    }

    // Refresh inputs without holding a borrow while a computation runs.
    fn changed(&self, rt: &Runtime) -> bool {
        let mut index = 0;
        loop {
            let input = self.inputs.borrow().get(index).cloned();
            let Some((source, version)) = input else {
                return false;
            };
            if let Some(src) = source.upgrade() {
                rt.refresh_source(&src);
                if src.version.get() != version {
                    return true;
                }
            }
            index += 1;
        }
    }
}

impl Scope {
    pub(super) fn start(&self, output: Output, callback: Callback) -> Effect {
        assert!(!self.disposed.get(), "scope already disposed");
        let rt = &self.runtime;
        let id = rt.0.next.get();
        rt.0.next.set(id + 1);
        let jobs = self.jobs.get_or_init(Rc::default);
        let job = Rc::new(Job {
            id,
            owner: Rc::downgrade(jobs),
            callback: Cell::new(Some(callback)),
            context: crate::Context::current(),
            output,
            region: Default::default(),
            inputs: RefCell::default(),
            pending: Cell::default(),
            running: Cell::default(),
            runs: Cell::default(),
            stopped: Cell::default(),
        });
        let weak = Rc::downgrade(&job);
        if let Output::Memo(output) = &job.output
            && let Some(source) = output.upgrade()
        {
            source.producer.replace(weak.clone());
        }
        jobs.borrow_mut().insert(id, job.clone());
        rt.batch(|| rt.run(&job));
        Effect(weak)
    }
}

impl Runtime {
    pub(super) fn observe<R>(&self, job: Option<Rc<Job>>, f: impl FnOnce() -> R) -> R {
        ACTIVE.with(|active| {
            during(active, Rc::as_ptr(&self.0), || {
                during(&self.0.observer, job, f)
            })
        })
    }

    pub(super) fn tracking(&self) -> bool {
        if ACTIVE.get() != Rc::as_ptr(&self.0) {
            return false;
        }
        let observer = self.0.observer.take();
        let tracking = observer.as_ref().is_some_and(|job| !job.stopped.get());
        self.0.observer.set(observer);
        tracking
    }

    pub(super) fn track(&self, src: &Rc<Source>) {
        if ACTIVE.get() != Rc::as_ptr(&self.0) {
            return;
        }
        let observer = self.0.observer.take();
        if let Some(job) = &observer
            && !job.stopped.get()
            && src
                .observers
                .borrow_mut()
                .insert(job.id, Rc::downgrade(job))
                .is_none()
        {
            job.inputs
                .borrow_mut()
                .push((Rc::downgrade(src), src.version.get()));
        }
        self.0.observer.set(observer);
    }

    fn mark(&self, src: &Source) {
        for weak in src.observers.borrow().values() {
            let Some(job) = weak.upgrade() else {
                continue;
            };
            if job.pending.replace(true) {
                continue;
            }
            match &job.output {
                Output::Memo(output) => {
                    if let Some(output) = output.upgrade() {
                        self.mark(&output);
                    }
                }
                // Forward key changes ahead of ordinary consumers. Repeated
                // writes still coalesce until a memo read or the outer flush.
                Output::Selector => self.0.selectors.borrow_mut().push(weak.clone()),
                Output::Effect => self.0.queue.borrow_mut().push_back(weak.clone()),
            }
        }
    }

    pub(super) fn notify(&self, src: &Source) {
        self.mark(src);
        self.flush();
    }

    fn refresh_selectors(&self) {
        loop {
            let Some(weak) = self.0.selectors.borrow_mut().pop() else {
                break;
            };
            if let Some(job) = weak.upgrade() {
                self.refresh(&job);
            }
        }
    }

    pub(super) fn pull_memo(&self, src: &Source) {
        // Key membership has many possible outputs. A deferred selector
        // must mark those outputs before a memo can know whether it is stale.
        // Leave effects and host invalidation queued until the batch ends.
        if self.0.deferred.get() {
            self.refresh_selectors();
        }
        self.refresh_source(src);
    }

    fn refresh_source(&self, src: &Source) {
        let producer = src.producer.borrow().upgrade();
        if let Some(job) = producer {
            assert!(!job.running.get(), "circular memo");
            self.refresh(&job);
        }
    }

    fn refresh(&self, job: &Rc<Job>) -> bool {
        job.pending.replace(false) && !job.stopped.get() && job.changed(self) && self.run(job)
    }

    fn run(&self, job: &Rc<Job>) -> bool {
        if job.stopped.get() {
            return false;
        }
        // Never borrow the callback across user code. It can even dispose
        // this job. If it panics, remove its partial dependency set.
        struct CancelUnfinished<'a>(&'a Job);
        impl Drop for CancelUnfinished<'_> {
            fn drop(&mut self) {
                if self.0.running.replace(false) {
                    self.0.stop();
                }
            }
        }

        let mut call = job.callback.take().expect("recursive computation");
        job.unlink();
        job.running.set(true);
        let _guard = CancelUnfinished(job);
        let delivered = job
            .context
            .run(|| self.observe(Some(job.clone()), &mut call));
        job.running.set(false);
        if job.stopped.get() {
            return false;
        }
        job.callback.set(Some(call));
        delivered
    }

    pub(super) fn flush(&self) {
        if self.0.deferred.get()
            || (self.0.queue.borrow().is_empty() && self.0.selectors.borrow().is_empty())
            || std::thread::panicking()
        {
            return;
        }
        let turn = self.0.turn.get().wrapping_add(1);
        self.0.turn.set(turn);
        let damage = during(&self.0.deferred, true, || {
            let mut damage = Damage::Empty;
            loop {
                self.refresh_selectors();
                let next = self.0.queue.borrow_mut().pop_front();
                let Some(weak) = next else {
                    break;
                };
                if let Some(job) = weak.upgrade() {
                    // Limit repeated runs of a single effect, not the size
                    // of the UI. A stopped loop cannot poison the next turn.
                    let (previous, count) = job.runs.get();
                    let count = if previous == turn { count + 1 } else { 1 };
                    if count > FEEDBACK_LIMIT {
                        job.stop();
                        panic!("reactive feedback loop");
                    }
                    job.runs.set((turn, count));
                    if self.refresh(&job) {
                        damage.include(job.region.get().map_or(Damage::Full, PaintRegion::damage));
                    }
                }
            }
            damage
        });
        self.wake(damage);
    }

    pub fn wake(&self, mut damage: Damage) {
        if damage == Damage::Empty {
            return;
        }
        let pending = &self.0.pending_wake;
        if let Some(mut queued) = pending.get() {
            queued.include(damage);
            pending.set(Some(queued));
            return;
        }

        // Deliver one coalesced follow-up without recursively calling the host.
        // A host that keeps requesting new regions gets a final full repaint.
        let mut follow_up = false;
        for _ in 0..FEEDBACK_LIMIT {
            let Some(wake) = self.0.waker.borrow().clone() else {
                return;
            };
            let next = during(pending, Some(Damage::Empty), || {
                self.untrack(|| wake(damage));
                pending.get().unwrap()
            });
            if next == Damage::Empty {
                return;
            }
            // A full request already covers the same host. A callback can
            // also detach and bind a new host, which still needs its wake.
            let same_host = self
                .0
                .waker
                .borrow()
                .as_ref()
                .is_some_and(|w| Rc::ptr_eq(w, &wake));
            if same_host && damage == Damage::Full {
                return;
            }
            damage = if same_host && follow_up {
                Damage::Full
            } else {
                next
            };
            follow_up = same_host;
        }
        panic!("reactive wake feedback loop");
    }
}
