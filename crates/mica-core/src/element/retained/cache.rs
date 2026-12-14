//! Opt-in reuse of owned leaves. The mount owns the reader and layout cache.
//! Each arrangement supplies fresh damage, constraints and a fresh scene ticket.
use super::*;

pub(super) trait Content {
    fn measure(&self, limits: Constraints) -> Size;
    fn arrange(&self, layout: Layout) -> (Shared, PaintRegion);
}

struct Saved<T: Retained> {
    _scope: Option<Scope>,
    state: Rc<RefCell<Subscription<T>>>,
    sizes: RefCell<Vec<(u64, Measurement, T)>>,
}

pub(super) fn content<T: Retained>(
    scope: Option<Scope>,
    state: Rc<RefCell<Subscription<T>>>,
) -> Box<dyn Content> {
    Box::new(Saved {
        _scope: scope,
        state,
        sizes: RefCell::default(),
    })
}

impl<T: Retained> Content for Saved<T> {
    fn measure(&self, limits: Constraints) -> Size {
        let revision = crate::draw::text_revision();
        let scale = crate::style::text_scale();
        let state = self.state.borrow();
        let value = state.value();
        let mut sizes = self.sizes.borrow_mut();
        let found = sizes
            .iter()
            .position(|(_, query, _)| query.limits == limits && query.scale == scale);
        if let Some(index) = found {
            let (prior, query, previous) = &sizes[index];
            if *prior == revision && (value == previous || value.same_layout(previous, limits)) {
                return query.size;
            }
            sizes.swap_remove(index);
        }
        let size = limits.constrain(value.measure(limits));
        if sizes.len() == Layout::MAX_QUERIES {
            sizes.swap_remove(0);
        }
        sizes.push((
            revision,
            Measurement {
                limits,
                scale,
                size,
            },
            value.clone(),
        ));
        size
    }
    fn arrange(&self, layout: Layout) -> (Shared, PaintRegion) {
        let mut slot = self.state.borrow_mut();
        slot.layout = layout;
        // A clipped item may not be recorded in this scene.
        slot.ticket = None;
        (self.state.clone(), slot.region.clone())
    }
}

pub(in crate::element) struct CachedLeaf<A> {
    action: Option<A>,
    binding_key: Option<Key>,
    body: Box<dyn Content>,
}

impl<A> CachedLeaf<A> {
    pub(super) fn fixed<T: Retained>(
        action: Option<A>,
        value: T,
        visual: Option<T::Visual>,
    ) -> Self {
        let slot = Subscription {
            value: Some(value),
            visual,
            layout: Layout::Fixed,
            region: PaintRegion::default(),
            ticket: None,
        };
        Self {
            action,
            binding_key: None,
            body: content(None, Rc::new(RefCell::new(slot))),
        }
    }

    pub(super) fn live(
        action: Option<A>,
        binding_key: Option<Key>,
        body: Box<dyn Content>,
    ) -> Self {
        Self {
            action,
            binding_key,
            body,
        }
    }
}

struct Reuse<A> {
    leaf: Rc<CachedLeaf<A>>,
    layout: Cell<Layout>,
}

impl<A: Copy + PartialEq, P: Copy + PartialEq> Node<A, P> for Reuse<A> {
    fn can_measure_children(&self) -> bool {
        false
    }
    fn paint(&self) -> Paint {
        Paint::Retained
    }
    fn measure(&self, limits: Constraints) -> Size {
        let size = self.leaf.body.measure(limits);
        let mut layout = self.layout.take();
        layout.track(limits, size);
        self.layout.set(layout);
        size
    }
    fn section(&self, key: Key, area: Rect) -> Option<Rect> {
        (Some(key) == self.leaf.binding_key).then_some(area)
    }
    fn present(self: Box<Self>, ui: &mut WidgetContext<'_, A, P>, area: Rect, damage: Damage) {
        let (state, region) = self.leaf.body.arrange(self.layout.take());
        ui.input.track_damage(&region, damage);
        if !state.borrow().fits(area) {
            return;
        }
        let render = |ui: &mut WidgetContext<'_, A, P>| match self.leaf.action {
            Some(action) => scene::record(ui, action, area, state, damage),
            None => scene::record_decoration(ui, area, state, damage),
        };
        if let Some(key) = self.leaf.binding_key {
            ui.keyed(key, render)
        } else {
            render(ui)
        }
    }
}

struct Entry<A, V> {
    version: V,
    leaf: Rc<CachedLeaf<A>>,
    key: Option<Key>,
    slot: Option<Rect>,
    measure: Option<Rc<dyn Fn(Constraints) -> Size>>,
}

struct Cache<A, V> {
    runtime: Runtime,
    entry: Option<Entry<A, V>>,
}

impl<'a, A: Copy + PartialEq + 'static, P: Copy + PartialEq + 'static> Element<'a, A, P> {
    /// Reuse an owned retained leaf while its key and version are unchanged.
    ///
    /// The builder may capture frame data, but the resulting leaf must own its
    /// contents. Include every non-reactive input (including model and context
    /// revisions) in `version`. Bind live inputs via [Self::property]. Removing
    /// or replacing the leaf releases its subscriptions. Panels, custom drawing
    /// and stateful components follow the ordinary per-frame declaration path.
    pub fn memoized<V: PartialEq + 'static>(
        key: impl Into<Key>,
        version: V,
        build: impl FnOnce() -> Element<'static, A, P> + 'a,
    ) -> Self {
        Self::component(
            key,
            |scope| Cache::<A, V> {
                runtime: scope.runtime().clone(),
                entry: None,
            },
            move |cache| {
                if cache
                    .entry
                    .as_ref()
                    .is_none_or(|item| item.version != version)
                {
                    cache.entry = None;
                    let mut element = build();
                    let Some(leaf) = element.node.memoize(&cache.runtime) else {
                        return element;
                    };
                    cache.entry = Some(Entry {
                        version,
                        leaf: Rc::new(leaf),
                        key: element.key,
                        slot: element.slot,
                        measure: element.measure.map(Rc::from),
                    });
                }
                let item = cache.entry.as_ref().unwrap();
                let mut element = Element::node(
                    Reuse {
                        leaf: item.leaf.clone(),
                        layout: Cell::default(),
                    },
                    false,
                );
                element.key = item.key;
                element.slot = item.slot;
                if let Some(measure) = &item.measure {
                    element = element.measured(|limits| measure(limits));
                }
                element
            },
        )
    }
}
