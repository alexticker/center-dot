//! Workers enqueue opaque completion IDs. Only the UI thread resolves them
//! to a live resource and publishes the current request to the reactive graph.
use super::{Cancellation, Runtime, Scope, Signal, Task};
#[cfg(test)]
mod tests;
use std::{
    cell::RefCell,
    collections::HashMap,
    rc::{Rc, Weak},
    sync::{Arc, Mutex},
};

/// A new load supersedes the previous value. Failures and cancellation are
/// terminal until the next load. An overloaded queue reports [Self::Busy].
#[derive(Debug, PartialEq, Eq)]
pub enum ResourceState<T, E> {
    Idle,
    Loading,
    Ready(T),
    Error(E),
    Cancelled,
    Panicked,
    Busy,
}

trait Deliver {
    fn deliver(&self) -> bool;
}

type Wake = Arc<dyn Fn() + Send + Sync>;

#[derive(Default)]
struct Mailbox {
    ready: Vec<u64>,
    wake: Option<Wake>,
}

#[derive(Default)]
pub(super) struct Resources {
    mailbox: Arc<Mutex<Mailbox>>,
    slots: RefCell<HashMap<u64, Weak<dyn Deliver>>>,
}

impl Runtime {
    /// Request a frame when work completes. The callback executes on a worker
    /// and must not touch UI state. Native windows configure this automatically.
    pub fn set_task_waker(&self, wake: impl Fn() + Send + Sync + 'static) {
        let resources = self.0.resources.get_or_init(Resources::default);
        let wake = Arc::new(wake);
        let pending = {
            let mut mailbox = resources.mailbox.lock().unwrap();
            mailbox.wake = Some(wake.clone());
            !mailbox.ready.is_empty()
        };
        if pending {
            wake();
        }
    }

    pub(super) fn clear_task_waker(&self) {
        if let Some(resources) = self.0.resources.get() {
            resources.mailbox.lock().unwrap().wake = None;
        }
    }

    /// Publish the latest completed requests in one reactive batch. Custom
    /// event loops call this before building the next view. Returns the number
    /// delivered, excluding stale, cancelled and unmounted requests.
    pub fn drain_tasks(&self) -> usize {
        let Some(resources) = self.0.resources.get() else {
            return 0;
        };
        let ready = std::mem::take(&mut resources.mailbox.lock().unwrap().ready);
        if ready.is_empty() {
            return 0;
        }
        self.batch(|| {
            ready
                .into_iter()
                .filter(|id| {
                    let slot = resources.slots.borrow().get(id).and_then(Weak::upgrade);
                    slot.is_some_and(|slot| slot.deliver())
                })
                .count()
        })
    }
}

/// A latest-request-wins reactive value tied to a component's lifetime.
/// Keep the returned handle on the UI thread. Only the load closure, its
/// cancellation token and the owned result need to be thread-safe.
///
/// ```
/// use mica_core::reactive::{Runtime, ResourceState};
/// let rt = Runtime::new();
/// let owner = rt.scope();
/// let file = owner.resource::<String, std::io::Error>();
/// owner.effect({
///     let file = file.clone();
///     move || match file.state().as_ref() {
///         ResourceState::Ready(text) => println!("{} bytes", text.len()),
///         ResourceState::Error(error) => eprintln!("{error}"),
///         _ => {}
///     }
/// });
/// file.load(|_| std::fs::read_to_string("settings.json"));
/// ```
pub struct Resource<T, E> {
    id: u64,
    task: Task<T, E>,
    state: Signal<ResourceState<T, E>>,
}

impl Scope {
    /// Create an idle resource. Disposal cancels outstanding work even if
    /// another component retains the handle.
    pub fn resource<T: Send + 'static, E: Send + 'static>(&self) -> Rc<Resource<T, E>> {
        let scheduler = &self.runtime.0;
        let resources = scheduler.resources.get_or_init(Resources::default);
        let id = scheduler.next.get();
        scheduler.next.set(id + 1);
        let resource = Rc::new(Resource {
            id,
            task: Task::default(),
            state: self.runtime.signal(ResourceState::Idle),
        });
        let target: Rc<dyn Deliver> = resource.clone();
        resources
            .slots
            .borrow_mut()
            .insert(id, Rc::downgrade(&target));
        let weak = Rc::downgrade(&resource);
        self.on_cleanup(move || {
            if let Some(resource) = weak.upgrade() {
                resource.task.close();
                resource.cancel();
            }
        });
        resource
    }
}

impl<T, E> Resource<T, E> {
    /// Read and subscribe without cloning the data or requiring equality on
    /// arbitrary payloads such as I/O errors.
    pub fn state(&self) -> Rc<ResourceState<T, E>> {
        self.state.snapshot()
    }

    /// Start or replace a load. False means the scope was disposed or work
    /// was rejected because the bounded queue was unavailable.
    pub fn load(&self, work: impl FnOnce(Cancellation) -> Result<T, E> + Send + 'static) -> bool
    where
        T: Send + 'static,
        E: Send + 'static,
    {
        if self.task.closed.get() {
            return false;
        }
        let id = self.id;
        let mailbox = self.resources().mailbox.clone();
        let started = self.task.start(
            move || {
                let wake = {
                    let mut queue = mailbox.lock().unwrap();
                    queue.ready.push(id);
                    if queue.ready.len() == 1 {
                        queue.wake.clone()
                    } else {
                        None
                    }
                };
                if let Some(wake) = wake {
                    wake();
                }
            },
            work,
        );
        if !started {
            self.publish(ResourceState::Busy);
        } else if !self.loading() {
            self.publish(ResourceState::Loading);
        }
        started
    }

    pub fn cancel(&self) {
        if self.loading() {
            self.task.cancel();
            self.publish(ResourceState::Cancelled);
        }
    }

    fn resources(&self) -> &Resources {
        self.state.runtime.0.resources.get().unwrap()
    }

    fn loading(&self) -> bool {
        matches!(&**self.state.value.borrow(), ResourceState::Loading)
    }

    fn publish(&self, state: ResourceState<T, E>) {
        self.state.commit(state);
        self.state.runtime.notify(&self.state.source);
    }
}

impl<T, E> Deliver for Resource<T, E> {
    fn deliver(&self) -> bool {
        match self.task.take() {
            Some(Ok(value)) => self.publish(ResourceState::Ready(value)),
            Some(Err(error)) => self.publish(ResourceState::Error(error)),
            None if self.task.panicked() => {
                self.task.cancel();
                self.publish(ResourceState::Panicked);
            }
            None => return false,
        }
        true
    }
}

impl<T, E> Drop for Resource<T, E> {
    fn drop(&mut self) {
        self.resources().slots.borrow_mut().remove(&self.id);
    }
}
