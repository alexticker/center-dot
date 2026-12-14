use super::{Element, Rect, layout::Node};
use crate::{
    Key, WidgetContext, WindowRuntime,
    damage::{Damage, PaintRegion},
    input::mount::Parent,
    layout::{Constraints, Size},
    reactive::{Effect, Signal},
    runtime::Identity,
};
use std::{
    any::TypeId,
    cell::{Cell, OnceCell, RefCell},
};

struct Observation<'a, A, P, R, F> {
    key: Option<Key>,
    read: RefCell<R>,
    build: Cell<Option<F>>,
    child: OnceCell<Element<'a, A, P>>,
    intrinsic: Cell<bool>,
}

impl<'a, A, P, T, R, F> Observation<'a, A, P, R, F>
where
    R: FnMut() -> T,
    F: FnOnce(T) -> Element<'a, A, P>,
{
    fn identity(&self) -> Identity<A> {
        match self.key {
            Some(key) => Identity::Property(key, TypeId::of::<Option<Effect>>()),
            None => Identity::Group(Key(std::any::type_name::<R>(), 0)),
        }
    }
    fn child(&self) -> &Element<'a, A, P> {
        self.child
            .get_or_init(|| (self.build.take().unwrap())((self.read.borrow_mut())()))
    }
}

impl<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a, T: Clone + PartialEq + 'static, R, F>
    Node<A, P> for Observation<'a, A, P, R, F>
where
    R: FnMut() -> T + 'static,
    F: FnOnce(T) -> Element<'a, A, P>,
{
    fn paint(&self) -> super::layout::Paint {
        super::layout::Paint::Children
    }
    fn prepare(&self, input: &mut WindowRuntime<A, P>, parent: Parent) {
        let parent = parent.child(input, self.identity());
        self.child().prepare_under(input, parent);
    }
    fn measure(&self, limits: Constraints) -> Size {
        self.intrinsic.set(true);
        self.child().measure(limits)
    }
    fn section(&self, key: Key, area: Rect) -> Option<Rect> {
        if Some(key) == self.key {
            Some(area)
        } else {
            self.child().section(key, area)
        }
    }
    fn present(self: Box<Self>, ui: &mut WidgetContext<'_, A, P>, area: Rect, _damage: Damage) {
        // The prepared declaration owns the value for this pass. Later
        // changes invalidate it, so the effect needs no second copy of it.
        let identity = self.identity();
        let Self {
            child,
            read,
            intrinsic,
            ..
        } = *self;
        let child = child.into_inner().expect("prepare before projection");
        let region = PaintRegion::subtree();
        let invalidate = ui
            .input
            .frame
            .scene
            .as_ref()
            .map(crate::rendering::scene::Scene::invalidator);
        ui.subscribe_at(
            identity,
            |scope| {
                let mut initial = true;
                let effect = scope.bind(read.into_inner(), move |_| {
                    if !initial && let Some(invalidate) = &invalidate {
                        invalidate();
                    }
                    initial = false;
                });
                effect.in_region(region.clone());
                (effect, ())
            },
            |ui, ()| {
                if intrinsic.get() {
                    region.set(Damage::Full);
                    child.present(ui, area);
                } else {
                    region.set(ui.project_dependency(None, area, |ui| child.present(ui, area)));
                }
            },
        );
    }
}

impl<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a> Element<'a, A, P> {
    /// Build a derived subtree once for layout, lookup and presentation.
    /// Keep the read callback pure. Subscription reads the value again to
    /// track dependencies. Fixed slots track the actual subtree paint bounds.
    pub fn observe<T: Clone + PartialEq + 'static>(
        key: impl Into<Key>,
        read: impl FnMut() -> T + 'static,
        view: impl FnOnce(T) -> Self + 'a,
    ) -> Self {
        Self::observation(Some(key.into()), read, view)
    }

    /// Derive a subtree at a stable position. Use an explicit [Self::observe]
    /// key for children which can move relative to their siblings.
    pub fn watch<T: Clone + PartialEq + 'static>(
        read: impl FnMut() -> T + 'static,
        view: impl FnOnce(T) -> Self + 'a,
    ) -> Self {
        Self::observation(None, read, view)
    }

    fn observation<T: Clone + PartialEq + 'static>(
        key: Option<Key>,
        read: impl FnMut() -> T + 'static,
        view: impl FnOnce(T) -> Self + 'a,
    ) -> Self {
        Self::node(
            Observation {
                key,
                read: RefCell::new(read),
                build: Cell::new(Some(view)),
                child: OnceCell::new(),
                intrinsic: Cell::new(false),
            },
            true,
        )
    }

    /// A measured collection with stable sibling identities. For a viewport
    /// over a large data source use ItemsRepeater to bound materialization.
    pub fn keyed_stack(
        key: impl Into<Key>,
        gap: f32,
        ids: Signal<Vec<u64>>,
        mut item: impl FnMut(u64) -> Self + 'a,
    ) -> Self {
        Self::observe(
            key,
            move || ids.get(),
            move |order| {
                Self::stack(
                    gap,
                    order
                        .into_iter()
                        .map(move |id| item(id).key(Key("item", id))),
                )
            },
        )
    }
}

impl<'a, A: Copy + PartialEq + 'static, P: Copy + PartialEq + 'static> Element<'a, A, P> {
    /// A keyed stack for pure, owned retained leaves. Reordering or inserting
    /// items reuses each surviving leaf's bindings and measured sizes. Provide
    /// a version for non-reactive inputs as described by [Self::memoized].
    /// Use [Self::keyed_stack] for borrowed children and [super::ItemsRepeater]
    /// for large collections that should only realize a visible range.
    pub fn keyed_memo_stack<V: PartialEq + 'static>(
        key: impl Into<Key>,
        gap: f32,
        ids: Signal<Vec<u64>>,
        mut version: impl FnMut(u64) -> V + 'a,
        build: impl Fn(u64) -> Element<'static, A, P> + 'a,
    ) -> Self {
        let build = std::rc::Rc::new(build);
        Self::observe(
            key,
            move || ids.get(),
            move |order| {
                Self::stack(
                    gap,
                    order.into_iter().map(move |id| {
                        let build = build.clone();
                        Self::memoized(Key("item", id), version(id), move || build(id))
                    }),
                )
            },
        )
    }
}
