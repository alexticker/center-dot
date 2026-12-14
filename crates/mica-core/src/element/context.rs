//! Typed values inherited by a declaration, its reactive jobs and replayed
//! visuals. A provider shadows only providers of exactly the same type.
use super::{
    Element, Rect,
    layout::{Node, Paint},
};
use crate::{
    WidgetContext, WindowRuntime,
    damage::Damage,
    input::mount::Parent,
    layout::{Constraints, Size},
};
use std::{any::Any, cell::RefCell, rc::Rc};

#[derive(Clone, Default)]
pub struct Context(Option<Rc<Entry>>);
struct Entry {
    parent: Context,
    value: Rc<dyn Any>,
}

thread_local! {
    static CURRENT: RefCell<Context> = const {RefCell::new(Context(None))};
}

struct Restore(Context);
impl Drop for Restore {
    fn drop(&mut self) {
        let old = CURRENT.replace(std::mem::take(&mut self.0));
        drop(old);
    }
}

impl Context {
    /// Capture an inexpensive snapshot, for example before an event handler
    /// leaves its declaration. To publish changing data provide a Signal.
    pub fn current() -> Self {
        CURRENT.with_borrow(Clone::clone)
    }
    pub fn get<T: 'static>() -> Option<Rc<T>> {
        Self::current().lookup()
    }
    pub fn lookup<T: 'static>(&self) -> Option<Rc<T>> {
        let mut next = self;
        while let Some(entry) = &next.0 {
            if entry.value.is::<T>() {
                return entry.value.clone().downcast().ok();
            }
            next = &entry.parent;
        }
        None
    }
    pub fn with<T: 'static>(&self, value: T) -> Self {
        Self(Some(Rc::new(Entry {
            parent: self.clone(),
            value: Rc::new(value),
        })))
    }
    pub fn run<R>(&self, f: impl FnOnce() -> R) -> R {
        if self.0.is_none() && CURRENT.with_borrow(|c| c.0.is_none()) {
            return f();
        }
        let _guard = Restore(CURRENT.replace(self.clone()));
        f()
    }
}

struct Provider<'a, A, P> {
    context: Context,
    child: Element<'a, A, P>,
}
impl<A: Copy + PartialEq, P: Copy + PartialEq> Node<A, P> for Provider<'_, A, P> {
    fn may_bind(&self) -> bool {
        self.child.may_bind
    }
    fn paint(&self) -> Paint {
        Paint::Children
    }
    fn prepare(&self, input: &mut WindowRuntime<A, P>, parent: Parent) {
        self.context.run(|| self.child.prepare_under(input, parent))
    }
    fn section(&self, key: crate::Key, area: Rect) -> Option<Rect> {
        self.context.run(|| self.child.section(key, area))
    }
    fn measure(&self, limits: Constraints) -> Size {
        self.context.run(|| self.child.measure(limits))
    }
    fn present(self: Box<Self>, ui: &mut WidgetContext<'_, A, P>, area: Rect, _: Damage) {
        let Self { context, child } = *self;
        context.run(|| child.present(ui, area))
    }
}
impl<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a> Element<'a, A, P> {
    /// Supply inherited data to a lazily declared subtree. Use newtypes when
    /// two independent values would otherwise have the same type.
    pub fn provide<T: 'static>(value: T, build: impl FnOnce() -> Self) -> Self {
        let context = Context::current().with(value);
        let child = context.run(build);
        let pending = child.pending.get();
        Self::node(Provider { context, child }, pending)
    }
}
