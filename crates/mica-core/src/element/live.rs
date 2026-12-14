//! A bound stack caches the interaction and paint state of each row. The
//! callbacks live in the keyed node arena and retire with their controls.
use super::{Content, Element, Rect};
use crate::{
    Key, Surface, Ui,
    accessibility::Kind,
    damage::{Damage, DamageSet, PaintRegion},
    input::Drag,
    layout::{Constraints, Size, Stack},
    reactive::{Effect, Scope},
    rendering::{self, Interaction, Retained},
};
use std::{
    any::TypeId,
    cell::{Cell, RefCell},
    rc::{Rc, Weak},
};

type Queue = RefCell<Vec<usize>>;
type Shared = Rc<RefCell<dyn Record>>;

pub(super) struct Binding<A> {
    key: Key,
    action: A,
    layout: Cell<Layout>,
    source: Box<dyn Source>,
}

impl<A> Binding<A> {
    pub(super) fn measure(&self, limits: Constraints) -> Size {
        let size = self.source.measure(limits);
        let mut layout = self.layout.take();
        layout.track(limits, size);
        self.layout.set(layout);
        size
    }
}

impl<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a> Element<'a, A, P> {
    /// Bind a custom leaf to signals read by a pure function. Its measured
    /// size, paint state, input and accessibility share one identity. A root
    /// [stack](Self::stack) of these leaves can patch changed rows in place.
    pub fn bound<T: Retained>(
        key: impl Into<Key>,
        action: A,
        read: impl FnMut() -> T + 'static,
    ) -> Self {
        crate::diagnostics::build();
        Self {
            content: Content::Live(Box::new(Binding {
                key: key.into(),
                action,
                layout: Cell::default(),
                source: Box::new(RefCell::new(read)),
            })),
            key: None,
            slot: None,
            measure: None,
            trace: Default::default(),
        }
    }
}

pub(super) fn measure<A>(rows: &[Binding<A>], gap: f32, limits: Constraints) -> Size {
    let mut stack = Stack::new(0., gap);
    let mut width = 0f32;
    for row in rows {
        let size = row.measure(Constraints::new(
            Size::default(),
            Size::new(limits.max_size().width, f32::INFINITY),
        ));
        stack.push(size.height);
        width = width.max(size.width);
    }
    limits.constrain(Size::new(width, stack.bottom()))
}

// Keep the common single measurement inline. A grid or adaptive card may
// depend on both the natural width and the height at a narrower width.
#[derive(Default)]
enum Layout {
    #[default]
    Fixed,
    One(Measurement),
    Multiple(Vec<Measurement>),
    Reflow,
}

#[derive(Clone, Copy)]
struct Measurement {
    limits: Constraints,
    scale: f32,
    size: Size,
}

impl Layout {
    // Leave room for width and height probes during both measure and
    // arrange. Custom panels can try arbitrarily many candidate widths.
    const MAX_QUERIES: usize = 4;

    fn track(&mut self, limits: Constraints, size: Size) {
        if matches!(self, Self::Reflow) || limits.min_size() == limits.max_size() {
            return;
        }
        let scale = crate::style::text_scale();
        let same = |m: &Measurement| m.limits == limits && m.scale == scale;
        let query = Measurement {
            limits,
            scale,
            size,
        };
        match self {
            Self::One(old) if !same(old) => {
                *self = Self::Multiple(vec![*old, query]);
            }
            Self::Multiple(queries) => {
                if let Some(old) = queries.iter_mut().find(|m| same(m)) {
                    *old = query;
                } else if queries.len() < Self::MAX_QUERIES {
                    queries.push(query);
                } else {
                    // Never drop a dependency and then reuse stale geometry.
                    *self = Self::Reflow;
                }
            }
            _ => *self = Self::One(query),
        }
    }

    fn changed<T: Retained>(&self, previous: &T, next: &T) -> bool {
        let changed = |m: &Measurement| {
            crate::style::with_text_scale(m.scale, || {
                !next.same_layout(previous, m.limits)
                    && m.limits.constrain(next.measure(m.limits)) != m.size
            })
        };
        match self {
            Self::Fixed => false,
            Self::One(m) => changed(m),
            Self::Multiple(queries) => queries.iter().any(changed),
            Self::Reflow => true,
        }
    }
}

// Erase the source only at the heterogeneous element boundary. Neither an
// update nor a paint replay needs to allocate or downcast a visual.
trait Source {
    fn measure(&self, limits: Constraints) -> Size;
    fn bind(
        self: Box<Self>,
        scope: &Scope,
        layout: Layout,
        region: PaintRegion,
    ) -> (Effect, Shared);
}

impl<T: Retained, F: FnMut() -> T + 'static> Source for RefCell<F> {
    fn measure(&self, limits: Constraints) -> Size {
        limits.constrain((self.borrow_mut())().measure(limits))
    }

    fn bind(
        self: Box<Self>,
        scope: &Scope,
        layout: Layout,
        region: PaintRegion,
    ) -> (Effect, Shared) {
        let slot = Rc::new(RefCell::new(Subscription::<T> {
            value: None,
            visual: None,
            layout,
            region: region.clone(),
            sink: None,
            queued: false,
        }));
        let writer = slot.clone();
        let effect = scope.bind(self.into_inner(), move |value| {
            writer.borrow_mut().assign(value)
        });
        effect.in_region(region);
        (effect, slot)
    }
}

trait Record {
    fn measure(&mut self, limits: Constraints) -> Size;
    fn listen(&mut self, sink: Weak<Queue>, index: usize);
    fn target(&self) -> (TypeId, Option<Drag>);
    fn describe(&self) -> (String, Kind);
    fn project(&mut self, input: &mut dyn Interaction);
    fn paint(&self, surface: Surface<'_>, area: Rect);
}

struct Subscription<T: Retained> {
    value: Option<T>,
    visual: Option<T::Visual>,
    layout: Layout,
    region: PaintRegion,
    sink: Option<(Weak<Queue>, usize)>,
    queued: bool,
}

impl<T: Retained> Subscription<T> {
    fn value(&self) -> &T {
        self.value.as_ref().expect("synchronous initial binding")
    }

    fn assign(&mut self, value: T) {
        if let Some(previous) = &self.value
            && self.layout.changed(previous, &value)
        {
            self.region.set(Damage::Full);
        }
        if !self.queued
            && let Some((queue, i)) = &self.sink
            && let Some(queue) = queue.upgrade()
        {
            queue.borrow_mut().push(*i);
            self.queued = true;
        }
        self.value = Some(value);
    }
}

impl<T: Retained> Record for Subscription<T> {
    fn measure(&mut self, limits: Constraints) -> Size {
        let size = limits.constrain(self.value().measure(limits));
        self.layout.track(limits, size);
        size
    }
    fn listen(&mut self, sink: Weak<Queue>, index: usize) {
        self.sink = Some((sink, index));
    }
    fn target(&self) -> (TypeId, Option<Drag>) {
        (TypeId::of::<T>(), self.value().interaction())
    }
    fn describe(&self) -> (String, Kind) {
        self.value().describe()
    }
    fn project(&mut self, input: &mut dyn Interaction) {
        self.queued = false;
        self.visual = Some(self.value().project(input));
    }
    fn paint(&self, surface: Surface<'_>, area: Rect) {
        self.value().paint(
            self.visual.as_ref().expect("project before paint"),
            surface,
            area,
        )
    }
}

struct Row<A> {
    action: A,
    area: Rect,
    state: Shared,
}

impl<A: Copy + PartialEq> Row<A> {
    fn project<P: Copy + PartialEq>(&self, ui: &mut Ui<'_, A, P>) {
        let mut state = self.state.borrow_mut();
        let (ty, mode) = state.target();
        let mut input = rendering::project(ui.input, self.action, self.area, ty, mode, || {
            state.describe()
        });
        state.project(&mut input);
    }

    fn paint(&self, surface: Surface<'_>) {
        self.state.borrow().paint(surface, self.area);
    }
}

pub(crate) struct Column<A> {
    rows: Vec<Row<A>>,
    changes: Rc<Queue>,
    client: (i32, i32),
    focus: Option<crate::NodeId>,
    hover: Option<crate::NodeId>,
    revision: u64,
}
impl<A> Column<A> {
    pub(crate) fn pending(&self, dirty: DamageSet) -> bool {
        let b = dirty.bounds();
        !self.changes.borrow().is_empty()
            && (b.left > 0
                || b.top > 0
                || b.right < self.client.0
                || b.bottom < self.client.1
                || dirty.rects().len() > 1)
    }
}

pub(super) fn present<A: Copy + PartialEq, P: Copy + PartialEq>(
    ui: &mut Ui<'_, A, P>,
    area: Rect,
    items: Vec<Binding<A>>,
    gap: f32,
    root: bool,
    stacked: bool,
) {
    let mut stack = Stack::new(area.top, gap);
    let width = (area.right - area.left).max(0.);
    let count = items.len();
    let mut rows = Vec::with_capacity(if root { count } else { 0 });
    let queue = root.then(|| Rc::new(Queue::default()));
    for (i, item) in items.into_iter().enumerate() {
        let region = PaintRegion::default();
        ui.subscribe(
            item.key,
            |scope| item.source.bind(scope, item.layout.take(), region.clone()),
            |ui, state| {
                let height = if stacked {
                    crate::diagnostics::measure();
                    state
                        .borrow_mut()
                        .measure(Constraints::for_width(width))
                        .height
                } else {
                    area.bottom - area.top
                };
                let y = stack.push(height);
                let area = crate::draw::rect_f(area.left, y, width, height);
                ui.input.track_region(&region, area, ui.scale);
                if area.right <= area.left || area.bottom <= area.top {
                    return;
                }
                if let Some(queue) = &queue {
                    state.borrow_mut().listen(Rc::downgrade(queue), i);
                }
                let row = Row {
                    action: item.action,
                    area,
                    state,
                };
                row.project(ui);
                if ui.input.needs_paint(area) {
                    row.paint(ui.surface());
                    ui.input.stats.painted += 1;
                }
                if root {
                    rows.push(row);
                }
            },
        );
    }
    ui.input.stats.arranged += 1;
    ui.input.stats.visited += count;
    if let Some(changes) = queue
        && rows.len() == count
        && ui.input.cursor() == count
    {
        ui.input.column = Some(Column {
            rows,
            changes,
            client: (
                (ui.width * ui.scale).round() as i32,
                (ui.height * ui.scale).round() as i32,
            ),
            focus: ui.input.focused_node(),
            hover: ui.input.hovered_node(),
            revision: crate::draw::text_revision(),
        });
    }
}

/// Handle a property-only frame without calling Tree::begin, scanning live
/// siblings or losing input capture. A different environment uses a full pass.
pub(crate) fn update<A: Copy + PartialEq, P: Copy + PartialEq>(
    ui: &mut Ui<'_, A, P>,
    fixed: fn(A) -> bool,
) -> bool {
    if ui.input.changed.is_none() {
        return false;
    }
    let Some(column) = ui.input.column.take() else {
        return false;
    };
    let dirty = ui.input.paint_clip.unwrap();
    if column.client
        != (
            (ui.width * ui.scale).round() as i32,
            (ui.height * ui.scale).round() as i32,
        )
        || ui.input.focused_node() != column.focus
        || ui.input.hovered_node() != column.hover
        || ui.input.motion.active
        || ui.input.captured()
        || column.revision != crate::draw::text_revision()
    {
        ui.input.reset_projection();
        return false;
    }
    if ui.input.motion.enabled {
        ui.input
            .motion
            .start_patch(ui.input.clock.unwrap_or_else(std::time::Instant::now));
    }
    let mut changed = column.changes.take();
    changed.sort_unstable();
    for &index in &changed {
        ui.input.patch_target = Some(index);
        column.rows[index].project(ui);
        ui.input.patch_target = None;
    }
    ui.input.changed = Some(changed);
    // Bleed can cover an adjacent row. Replay its already projected visual
    // without invoking any builder, measure or registration function.
    let mut through = 0;
    let mut ranges = dirty
        .rects()
        .iter()
        .map(|r| (r.top, r.bottom))
        .collect::<Vec<_>>();
    ranges.sort_unstable();
    for (top, bottom) in ranges {
        let start = column
            .rows
            .partition_point(|row| row.area.bottom * ui.scale < (top - 6) as f32)
            .max(through);
        for row in &column.rows[start..] {
            if row.area.top * ui.scale > (bottom + 6) as f32 {
                break;
            }
            ui.input.stats.visited += 1;
            row.paint(ui.surface());
            ui.input.stats.painted += 1;
            through = through.max(start) + 1;
        }
    }
    ui.input.column = Some(column);
    ui.focus_ring(fixed);
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn repeated_width_probes_share_slots_and_many_distinct_widths_force_reflow() {
        use crate::rendering::tests::Label;
        let mut layout = Layout::default();
        let label = Label("same measurement".into());
        for i in 0..1000 {
            let width = 80. + (i % 2) as f32;
            let limits = Constraints::for_width(width);
            layout.track(limits, Size::new(width, 24.));
        }
        assert!(matches!(&layout, Layout::Multiple(queries) if queries.len() == 2));
        for i in 1..=1000 {
            let limits = Constraints::for_width(i as f32);
            layout.track(limits, Size::new(i as f32, 24.));
        }
        assert!(matches!(layout, Layout::Reflow));
        assert!(layout.changed(&label, &Label("new text".into())));
    }
}
