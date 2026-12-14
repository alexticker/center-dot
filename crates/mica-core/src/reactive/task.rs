//! One outstanding asynchronous request per slot. Only owned values cross threads.
mod pool;
use super::Scope;
use std::{
    cell::RefCell,
    rc::Rc,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
};

#[derive(Clone, Default)]
pub struct Cancellation(Arc<AtomicBool>);

impl Cancellation {
    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::Acquire)
    }
}

struct Request<T, E> {
    token: Cancellation,
    output: Mutex<Option<Result<T, E>>>,
}

/// Keep this handle in the view model or create it with [Scope::task].
/// Starting a new request replaces the entire result slot, so even workers
/// that ignore cancellation cannot deliver stale data. Only the notifier
/// runs on the worker. Read the result with [Task::take] on the UI thread.
pub struct Task<T, E> {
    slot: RefCell<Option<Arc<Request<T, E>>>>,
    pub(super) closed: std::cell::Cell<bool>,
}

impl<T, E> Default for Task<T, E> {
    fn default() -> Self {
        Self {
            slot: RefCell::default(),
            closed: Default::default(),
        }
    }
}

impl Scope {
    /// Cancels the request on unmount, even if another owner keeps a handle.
    pub fn task<T: 'static, E: 'static>(&self) -> Rc<Task<T, E>> {
        let task = Rc::new(Task::default());
        let owner = Rc::downgrade(&task);
        self.on_cleanup(move || {
            if let Some(task) = owner.upgrade() {
                task.close();
            }
        });
        task
    }
}

impl<T, E> Task<T, E> {
    pub(super) fn close(&self) {
        self.closed.set(true);
        self.cancel();
    }

    /// Submit without blocking the UI thread. Returns false after unmount or
    /// when the shared worker queue is full. A rejected request never wakes.
    pub fn start(
        &self,
        wake: impl Fn() + Send + 'static,
        work: impl FnOnce(Cancellation) -> Result<T, E> + Send + 'static,
    ) -> bool
    where
        T: Send + 'static,
        E: Send + 'static,
    {
        self.cancel();
        if self.closed.get() {
            return false;
        }
        let next = Arc::new(Request {
            token: Cancellation::default(),
            output: Mutex::new(None),
        });
        self.slot.replace(Some(next.clone()));
        let submitted = pool::submit(move || {
            if next.token.is_cancelled() {
                return;
            }
            let result =
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| work(next.token.clone())));
            if next.token.is_cancelled() {
                return;
            }
            match result {
                Ok(result) => *next.output.lock().unwrap() = Some(result),
                Err(_) => next.token.0.store(true, Ordering::Release),
            }
            wake();
        });
        if !submitted {
            self.cancel();
        }
        submitted
    }

    /// True until the current result is taken, cancelled or the worker panics.
    pub fn pending(&self) -> bool {
        self.slot
            .borrow()
            .as_ref()
            .is_some_and(|r| !r.token.is_cancelled())
    }

    pub fn take(&self) -> Option<Result<T, E>> {
        let out = self.slot.borrow().as_ref()?.output.lock().unwrap().take()?;
        self.slot.take();
        Some(out)
    }

    pub(super) fn panicked(&self) -> bool {
        self.slot
            .borrow()
            .as_ref()
            .is_some_and(|r| r.token.is_cancelled())
    }

    pub fn cancel(&self) {
        if let Some(r) = self.slot.take() {
            r.token.0.store(true, Ordering::Release);
        }
    }
}

impl<T, E> Drop for Task<T, E> {
    fn drop(&mut self) {
        self.cancel();
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::channel;
    #[test]
    fn late_success_cannot_replace_an_error_and_scope_disposal_closes_the_slot() {
        let owner = super::super::Runtime::new().scope();
        let task = owner.task::<u32, &str>();
        let (release, wait) = channel();
        let (cancelled, result) = channel();
        let (started, active) = channel();
        task.start(
            || panic!("retired worker woke host"),
            move |token| {
                started.send(()).unwrap();
                wait.recv().unwrap();
                cancelled.send(token.is_cancelled()).unwrap();
                Ok(1)
            },
        );
        active.recv().unwrap();
        let (ready, recv) = channel();
        task.start(move || ready.send(()).unwrap(), |_| Err("offline"));
        recv.recv().unwrap();
        release.send(()).unwrap();
        assert!(result.recv().unwrap());
        assert_eq!(task.take(), Some(Err("offline")));
        assert!(!task.pending());
        owner.dispose();
        task.start(|| {}, |_| Ok(2));
        assert!(!task.pending());
    }
}
