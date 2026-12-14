//! Mount fixed layout slots once. A collection owns one slot and a keyed set of
//! child plans. Only a structural change repacks the contiguous command buffer.
use super::{
    Command, Patch, Rect, Scope, View,
    geometry::Arrange,
    view::{self, Build},
};
use crate::{
    Key, WindowRuntime,
    damage::{Damage, PaintRegion},
    layout::{self, Constraints, Size},
};
use std::{
    cell::{Cell, RefCell},
    collections::{HashMap, HashSet},
    rc::{Rc, Weak},
    sync::atomic::{AtomicU64, Ordering},
};

#[derive(Default)]
pub(super) struct Pending {
    pub structure: Cell<bool>,
    writes: RefCell<Vec<Weak<Binding>>>,
}

// A queued write follows its leaf across moves. A removed leaf cannot send
// a stale patch to the new occupant of its former command index.
struct Binding {
    index: Cell<usize>,
    text: Option<PaintRegion>,
    state: Option<PaintRegion>,
    patch: RefCell<Option<Patch>>,
}

impl Pending {
    pub fn dirty(&self) -> bool {
        self.structure.get() || !self.writes.borrow().is_empty()
    }

    fn writer<T>(
        self: &Rc<Self>,
        binding: &Rc<Binding>,
        apply: fn(&mut Patch, T),
    ) -> impl FnMut(T) + use<T> {
        let pending = self.clone();
        let weak = Rc::downgrade(binding);
        move |value| {
            if let Some(leaf) = weak.upgrade() {
                let mut slot = leaf.patch.borrow_mut();
                if slot.is_none() {
                    pending.writes.borrow_mut().push(weak.clone());
                }
                apply(slot.get_or_insert_default(), value);
            }
        }
    }

    pub fn flush<A>(&self, commands: &mut [Command<A>]) -> (usize, bool) {
        let mut updates = 0;
        let mut text_changed = false;
        for leaf in self
            .writes
            .borrow_mut()
            .drain(..)
            .filter_map(|w| w.upgrade())
        {
            let patch = leaf.patch.take().expect("queued property patch");
            let cmd = &mut commands[leaf.index.get()];
            text_changed |= patch.label.as_ref().is_some_and(|v| v != &cmd.label);
            updates += usize::from(patch.apply(cmd));
        }
        (updates, text_changed)
    }
}

struct Leaf {
    index: usize,
    binding: Option<Rc<Binding>>,
    radio_group: Option<(usize, String)>,
}

enum Slot<A> {
    Leaf(Leaf),
    Collection(Box<Collection<A>>),
}

struct Collection<A> {
    vertical: bool,
    gap: f32,
    build: Build<A>,
    keys: Rc<RefCell<Option<Vec<u64>>>>,
    region: PaintRegion,
    children: Vec<(u64, Plan<A>)>,
}

pub(super) struct Plan<A> {
    first_leaf: u64,
    pub intrinsic: bool,
    arrange: Arrange,
    cells: Vec<Rect>,
    slots: Vec<Slot<A>>,
    scope: Scope,
}

impl<A> Drop for Plan<A> {
    fn drop(&mut self) {
        // Child cleanups can write signals watched by the other children or
        // the parent. Disconnect the entire retiring subtree before flushing.
        self.scope.runtime().batch(|| {
            self.slots.clear();
            self.scope.dispose();
        });
    }
}

impl<A> Plan<A> {
    pub fn mount(
        scope: Scope,
        view: View<A>,
        pending: &Rc<Pending>,
        commands: &mut Vec<Command<A>>,
    ) -> Self {
        // Reserve one stable identity per declaration slot, including empty lists.
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let count = view.slots.len();
        let first_leaf = NEXT.fetch_add(count as u64, Ordering::Relaxed);
        let mut slots = Vec::with_capacity(count);
        for slot in view.slots {
            slots.push(match slot {
                view::Slot::Leaf(leaf) => {
                    let index = commands.len();
                    commands.push(leaf.command);
                    let binding = (leaf.read.is_some() || leaf.state.is_some()).then(|| {
                        let target = Rc::new(Binding {
                            index: Cell::new(index),
                            text: leaf.read.as_ref().map(|_| PaintRegion::default()),
                            state: leaf.state.as_ref().map(|_| PaintRegion::default()),
                            patch: RefCell::default(),
                        });
                        if let Some(read) = leaf.read {
                            scope
                                .bind(read, pending.writer(&target, |p, v| p.label = Some(v)))
                                .in_region(target.text.clone().unwrap());
                        }
                        if let Some(read) = leaf.state {
                            scope
                                .bind(read, pending.writer(&target, |p, v| p.kind = Some(v)))
                                .in_region(target.state.clone().unwrap());
                        }
                        target
                    });
                    Slot::Leaf(Leaf {
                        index,
                        binding,
                        radio_group: leaf.radio_group,
                    })
                }
                view::Slot::Collection {
                    vertical,
                    gap,
                    keys,
                    build,
                } => {
                    let requested = Rc::new(RefCell::new(None));
                    let target = requested.clone();
                    let pending = pending.clone();
                    let region = PaintRegion::default();
                    let mut initial = true;
                    scope
                        .bind(keys, move |ids| {
                            target.replace(Some(ids));
                            // Mount is already inside the initial reconciliation.
                            if !initial {
                                pending.structure.set(true);
                            }
                            initial = false;
                        })
                        .in_region(region.clone());
                    Slot::Collection(Box::new(Collection {
                        vertical,
                        gap,
                        build,
                        keys: requested,
                        region,
                        children: Vec::new(),
                    }))
                }
            });
        }
        Self {
            first_leaf,
            intrinsic: view.arrange.intrinsic,
            arrange: view.arrange,
            cells: vec![Rect::default(); count],
            slots,
            scope,
        }
    }

    pub fn reconcile(&mut self, pending: &Rc<Pending>, commands: &mut Vec<Command<A>>) -> bool {
        let runtime = self.scope.runtime().clone();
        runtime.batch(|| self.sync_children(pending, commands))
    }

    fn sync_children(&mut self, pending: &Rc<Pending>, commands: &mut Vec<Command<A>>) -> bool {
        let mut changed = false;
        self.intrinsic = self.arrange.intrinsic;
        for slot in &mut self.slots {
            let Slot::Collection(list) = slot else {
                continue;
            };
            if let Some(keys) = list.keys.take()
                && !keys
                    .iter()
                    .copied()
                    .eq(list.children.iter().map(|(id, _)| *id))
            {
                let mut unique = HashSet::with_capacity(keys.len());
                for &id in &keys {
                    assert!(
                        unique.insert(id),
                        "duplicate item key {id} in a keyed collection"
                    );
                }
                let mut old: HashMap<_, _> = list.children.drain(..).collect();
                for id in keys {
                    let child = old.remove(&id).unwrap_or_else(|| {
                        let scope = self.scope.runtime().scope();
                        let view = scope.runtime().untrack(|| (list.build)(id, &scope));
                        Plan::mount(scope, view, pending, commands)
                    });
                    list.children.push((id, child));
                }
                changed = true;
            }
            for (_, child) in &mut list.children {
                changed |= child.sync_children(pending, commands);
                self.intrinsic |= child.intrinsic;
            }
        }
        changed
    }

    // Move commands without cloning actions, labels or subscription handles.
    pub fn pack(&mut self, old: &mut [Option<Command<A>>], commands: &mut Vec<Command<A>>) {
        for slot in &mut self.slots {
            match slot {
                Slot::Leaf(leaf) => {
                    let command = old[leaf.index].take().expect("unique command index");
                    leaf.index = commands.len();
                    if let Some(binding) = &leaf.binding {
                        binding.index.set(leaf.index);
                    }
                    commands.push(command);
                }
                Slot::Collection(list) => {
                    for (_, child) in &mut list.children {
                        child.pack(old, commands);
                    }
                }
            }
        }
    }

    pub fn measure(&self, limits: Constraints, commands: &[Command<A>]) -> Size {
        self.arrange.measure(limits, &mut |i, limits| {
            self.slots[i].measure(limits, commands)
        })
    }

    pub fn layout(&mut self, area: Rect, commands: &mut [Command<A>]) {
        self.arrange.apply(
            area,
            &mut |i, limits| self.slots[i].measure(limits, commands),
            &mut self.cells,
        );
        for (slot, &cell) in self.slots.iter_mut().zip(&self.cells) {
            match slot {
                Slot::Leaf(leaf) => commands[leaf.index].area = cell,
                Slot::Collection(list) => {
                    let cells = layout::uniform(cell, list.gap, list.children.len(), list.vertical);
                    for ((_, child), r) in list.children.iter_mut().zip(cells) {
                        child.layout(r, commands);
                    }
                }
            }
        }
    }
}

impl<A> Slot<A> {
    fn measure(&self, limits: Constraints, commands: &[Command<A>]) -> Size {
        let list = match self {
            Self::Leaf(leaf) => return commands[leaf.index].measure(limits),
            Self::Collection(list) => list,
        };
        let n = list.children.len() as f32;
        if n == 0. {
            return limits.min_size();
        }
        let gaps = (n - 1.) * list.gap.max(0.);
        let mut max = limits.max_size();
        let axis = if list.vertical {
            &mut max.height
        } else {
            &mut max.width
        };
        *axis = (*axis - gaps).max(0.) / n;
        let child = Constraints::new(Size::default(), max);
        let mut size = Size::default();
        for (_, plan) in &list.children {
            let desired = plan.measure(child, commands);
            size.width = size.width.max(desired.width);
            size.height = size.height.max(desired.height);
        }
        let extent = if list.vertical {
            &mut size.height
        } else {
            &mut size.width
        };
        *extent = *extent * n + gaps;
        limits.constrain(size)
    }
}

/// Text and keyed children can move neighboring controls in a measured
/// container. State-only changes (e.g. a slider) never move a neighbor.
#[derive(Clone, Copy)]
pub(super) enum Reflow {
    Fixed,
    Container(Rect),
    External,
}

impl<A: Copy + PartialEq> Plan<A> {
    pub fn replay<P: Copy + PartialEq>(
        &self,
        input: &mut WindowRuntime<A, P>,
        commands: &[Command<A>],
        scale: Option<f32>,
        reflow: Reflow,
        paint: &mut impl FnMut(&Command<A>, super::projection::Projection),
    ) {
        let mut radio = None;
        let track = |input: &WindowRuntime<A, P>, region: &PaintRegion, cell, scale| match reflow {
            Reflow::Fixed => input.track_region(region, cell, scale),
            Reflow::Container(area) => input.track_region(region, area, scale),
            Reflow::External => region.set(Damage::Full),
        };
        for (i, slot) in self.slots.iter().enumerate() {
            let leaf = match slot {
                Slot::Leaf(leaf) => leaf,
                Slot::Collection(list) => {
                    if let Some(scale) = scale {
                        // Even an empty collection needs an invalidation target.
                        // Reorders, removals and additions redraw the entire slot.
                        track(input, &list.region, self.cells[i], scale);
                    }
                    input.collection_scope(self.first_leaf + i as u64, |input| {
                        for (id, child) in &list.children {
                            input.keyed(Key("item", *id), |input| {
                                child.replay(input, commands, scale, reflow, paint);
                            });
                        }
                    });
                    continue;
                }
            };
            let cmd = &commands[leaf.index];
            if let (Some(scale), Some(binding)) = (scale, &leaf.binding) {
                if let Some(region) = &binding.text {
                    track(input, region, cmd.area, scale);
                }
                if let Some(region) = &binding.state {
                    input.track_region(region, cmd.area, scale);
                }
            }
            let id = self.first_leaf + i as u64;
            if let Some((count, name)) = &leaf.radio_group {
                input.begin_region(
                    Key("radio", id),
                    name,
                    crate::accessibility::Container::Selection,
                );
                radio = Some((i + count, input.cursor()));
            }
            if let Some(state) = cmd.project(input, id)
                && input.needs_paint(cmd.area)
            {
                paint(cmd, state);
            }
            if let Some((end, start)) = radio
                && end == i + 1
            {
                input.finish_group(start, true);
                input.end_region();
                radio = None;
            }
        }
    }
}
