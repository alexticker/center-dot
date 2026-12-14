use super::Element;
use crate::{
    Key,
    damage::{Damage, PaintRegion},
    reactive::Signal,
};
use std::{
    cell::{OnceCell, RefCell},
    rc::Rc,
};

impl<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a> Element<'a, A, P> {
    /// Derive any subtree from signals. The builder runs once per declaration,
    /// even if a parent measures it repeatedly before arranging it. Keep the
    /// read callback pure. An intrinsic parent can read it again at mount to
    /// register dependencies. Explicitly sized slots need only local damage.
    pub fn observe<T: Clone + PartialEq + 'static>(
        key: impl Into<Key>,
        read: impl FnMut() -> T + 'static,
        view: impl FnOnce(T) -> Self + 'a,
    ) -> Self {
        let key = key.into();
        Self::with_content(
            (
                RefCell::new(read),
                RefCell::new(Some(view)),
                OnceCell::new(),
            ),
            |(read, build, child), limits| {
                child
                    .get_or_init(|| build.take().unwrap()((read.borrow_mut())()))
                    .measure(limits)
            },
            move |(read, build, child), ui, area| {
                ui.subscribe(
                    key,
                    |scope| {
                        let value = Rc::new(RefCell::new(None));
                        let sink = value.clone();
                        let region = PaintRegion::default();
                        let effect =
                            scope.bind(read.into_inner(), move |v| *sink.borrow_mut() = Some(v));
                        effect.in_region(region.clone());
                        (effect, (value, region))
                    },
                    |ui, (value, region)| {
                        let child = if let Some(child) = child.into_inner() {
                            region.set(Damage::Full);
                            child
                        } else {
                            ui.input.track_region(&region, area, ui.scale);
                            build.into_inner().unwrap()(value.take().expect("synchronous binding"))
                        };
                        child.present(ui, area)
                    },
                );
            },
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
