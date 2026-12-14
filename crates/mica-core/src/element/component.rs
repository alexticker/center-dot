//! A stateful component contributes a real child during layout. The state
//! is borrowed until that declaration is consumed, then returned to the arena.
//! No duplicate builders, state cloning or speculative input registrations.
use super::{Element, Rect, layout::Node};
use crate::{
    Key, WidgetContext, WindowRuntime,
    input::mount::{Mount, Parent},
    layout::{Constraints, Size},
    reactive::{Runtime, Scope},
    runtime::Identity,
};
use std::{
    any::TypeId,
    cell::{OnceCell, RefCell},
};

// Encapsulate the borrow from the owned mount. The generated safe accessors
// ensure the child is destroyed before the mount can leave this declaration.
#[ouroboros::self_referencing]
struct Prepared<T: 'static, A: 'static, P: 'static> {
    mount: Box<Mount<T>>,
    #[borrows(mut mount)]
    #[not_covariant]
    child: Option<Element<'this, A, P>>,
}

struct Component<T: 'static, A: 'static, P: 'static, C, F> {
    key: Key,
    factory: RefCell<Option<(C, F)>>,
    prepared: OnceCell<Prepared<T, A, P>>,
}

impl<T: 'static, A: 'static, P: 'static, C, F> Component<T, A, P, C, F>
where
    C: FnOnce(&Scope) -> T,
    F: for<'b> FnOnce(&'b mut T) -> Element<'b, A, P>,
{
    fn resolve(&self, previous: Option<Box<Mount<T>>>, runtime: &Runtime) -> &Prepared<T, A, P> {
        self.prepared.get_or_init(|| {
            let (create, build) = self.factory.take().expect("component constructed once");
            let mount = previous.unwrap_or_else(|| Mount::new(runtime, create));
            Prepared::new(mount, move |state| Some(build(&mut state.value)))
        })
    }
    // A speculative build would consume the FnOnce factory and prevent
    // the real parent from supplying its previous mount.
    fn child<R>(&self, read: impl FnOnce(&Element<'_, A, P>) -> R) -> R {
        self.prepared
            .get()
            .unwrap_or_else(|| {
                assert!(
                    !super::layout::presenting(),
                    "component {:?} needs its parent before measurement or section lookup; use a layout panel or call Element::prepare(ui) in a custom host",
                    self.key
                );
                self.resolve(None, &Runtime::new())
            })
            .with_child(|child| read(child.as_ref().unwrap()))
    }
}

impl<T: 'static, A: Copy + PartialEq + 'static, P: Copy + PartialEq + 'static, C, F> Node<A, P>
    for Component<T, A, P, C, F>
where
    C: FnOnce(&Scope) -> T,
    F: for<'b> FnOnce(&'b mut T) -> Element<'b, A, P>,
{
    fn paint(&self) -> super::layout::Paint {
        super::layout::Paint::Children
    }
    fn prepare(&self, input: &mut WindowRuntime<A, P>, parent: Parent) {
        // Reject an offline probe before claiming or removing any live state.
        assert!(
            self.prepared.get().is_none(),
            "component {:?} was measured outside its host; use a fresh declaration or call Element::prepare(ui) before measuring",
            self.key
        );
        let parent = parent.child(input, Identity::Component(self.key, TypeId::of::<T>()));
        let previous = parent.take(input);
        self.resolve(previous, input.reactive())
            .with_child(|child| child.as_ref().unwrap().prepare_under(input, parent));
    }
    fn measure(&self, limits: Constraints) -> Size {
        self.child(|child| child.measure(limits))
    }
    fn section(&self, key: Key, area: Rect) -> Option<Rect> {
        if key == self.key {
            Some(area)
        } else {
            self.child(|child| child.section(key, area))
        }
    }
    fn present(
        self: Box<Self>,
        ui: &mut WidgetContext<'_, A, P>,
        area: Rect,
        _damage: crate::damage::Damage,
    ) {
        let prepared = self
            .prepared
            .into_inner()
            .expect("prepare before projection");
        ui.mount_prepared(
            self.key,
            prepared,
            |ui, prepared| prepared.with_child_mut(|child| child.take().unwrap().present(ui, area)),
            |prepared| prepared.into_heads().mount,
        );
    }
}

impl<'a, A: Copy + PartialEq + 'static, P: Copy + PartialEq + 'static> Element<'a, A, P> {
    /// Create state once per parent, key and state type. Each declaration
    /// builds one child shared by measurement, section lookup and painting.
    /// Its contents may borrow the component's state until frame commit.
    ///
    /// Return the component to a layout panel for automatic measurement.
    /// In a custom host, call [Self::prepare] before measuring the component
    /// or looking up a descendant. Before preparation, measuring a component
    /// while declaring a view panics because its parent is not yet known.
    /// Offline measurements use temporary state and cannot subsequently be
    /// mounted. Explicit sizes and lookup of the component's own key do not
    /// need access to its child.
    pub fn component<T: 'static>(
        key: impl Into<Key>,
        create: impl FnOnce(&Scope) -> T + 'a,
        build: impl for<'b> FnOnce(&'b mut T) -> Element<'b, A, P> + 'a,
    ) -> Self {
        Self::node(
            Component {
                key: key.into(),
                factory: RefCell::new(Some((create, build))),
                prepared: OnceCell::new(),
            },
            true,
        )
    }
}

#[cfg(test)]
mod tests;
