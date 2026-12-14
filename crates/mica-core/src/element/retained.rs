//! A binding owns property evaluation and layout dependencies. The scene
//! records final leaf projections independently of their parent layout.
use super::{
    Element, Rect,
    layout::{Node, Paint},
};
use crate::rendering::scene::{self, Record, Shared, Ticket};
use crate::{
    Key, Surface, WidgetContext,
    accessibility::Kind,
    damage::{Damage, PaintRegion},
    input::Drag,
    layout::{Constraints, Size},
    reactive::{Effect, Scope},
    rendering::{Interaction, Retained},
};

use std::{
    any::TypeId,
    cell::{Cell, RefCell},
    rc::Rc,
};

struct Visual<F>(F);

impl<A: Copy + PartialEq, P: Copy + PartialEq, F: Fn(Surface<'_>, Rect) + 'static> Node<A, P>
    for Visual<F>
{
    fn may_bind(&self) -> bool {
        false
    }
    fn can_measure_children(&self) -> bool {
        false
    }
    fn paint(&self) -> Paint {
        Paint::Retained
    }
    fn measure(&self, _: Constraints) -> Size {
        Size::default()
    }
    fn present(self: Box<Self>, ui: &mut WidgetContext<'_, A, P>, area: Rect, damage: Damage) {
        scene::record_visual(ui, area, damage, self.0);
    }
}

struct Static<A, T> {
    action: A,
    value: T,
}

impl<A: Copy + PartialEq, P: Copy + PartialEq, T: Retained> Node<A, P> for Static<A, T> {
    fn may_bind(&self) -> bool {
        false
    }
    fn can_measure_children(&self) -> bool {
        false
    }
    fn paint(&self) -> Paint {
        Paint::Retained
    }
    fn measure(&self, limits: Constraints) -> Size {
        self.value.measure(limits)
    }
    fn present(self: Box<Self>, ui: &mut WidgetContext<'_, A, P>, area: Rect, damage: Damage) {
        if !T::MIN_SIZE.fits_in(area) {
            return;
        }
        let Self { action, value } = *self;
        let mut target = crate::rendering::project(
            ui.input,
            action,
            area,
            crate::runtime::Identity::Static(action, TypeId::of::<T>()),
            value.interaction(),
            || value.describe(),
        );
        let visual = value.project(&mut target);
        scene::record_visual(ui, area, damage, move |s, r| value.paint(&visual, s, r));
    }
}

struct Binding<A> {
    key: Key,
    action: A,
    layout: Cell<Layout>,
    source: Box<dyn Source>,
}

impl<A: Copy + PartialEq, P: Copy + PartialEq> Node<A, P> for Binding<A> {
    fn can_measure_children(&self) -> bool {
        false
    }
    fn paint(&self) -> Paint {
        Paint::Retained
    }
    fn section(&self, key: Key, area: Rect) -> Option<Rect> {
        (key == self.key).then_some(area)
    }
    fn present(self: Box<Self>, ui: &mut WidgetContext<'_, A, P>, area: Rect, damage: Damage) {
        let item = *self;
        let region = PaintRegion::default();
        ui.subscribe(
            item.key,
            |scope| item.source.bind(scope, item.layout.take(), region.clone()),
            |ui, state| {
                ui.input.track_damage(&region, damage);
                if state.borrow().fits(area) {
                    scene::record(ui, item.action, area, state, damage);
                }
            },
        );
    }
    fn measure(&self, limits: Constraints) -> Size {
        let size = self.source.measure(limits);
        let mut layout = self.layout.take();
        layout.track(limits, size);
        self.layout.set(layout);
        size
    }
}

impl<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a> Element<'a, A, P> {
    /// A replayable decoration, with no semantic or input target. Capture
    /// owned data and draw within the assigned rectangle. Use [Self::canvas]
    /// when the painter needs to borrow from the application for one frame.
    pub fn visual(paint: impl Fn(Surface<'_>, Rect) + 'static) -> Self {
        Self::node(Visual(paint), false)
    }

    /// Declare a replayable control without a reactive subscription. The
    /// command and concrete control type identify the target within its parent.
    /// Supply a stable key for repeated commands using [Self::key].
    pub fn retained(action: A, value: impl Retained) -> Self {
        Self::node(Static { action, value }, false)
    }

    /// Bind a custom leaf to signals read by a pure function. Its measured
    /// size, paint state, input and accessibility share one identity. Stable
    /// geometry permits updating this leaf in place under any panel.
    pub fn bound<T: Retained>(
        key: impl Into<Key>,
        action: A,
        read: impl FnMut() -> T + 'static,
    ) -> Self {
        Self::node(
            Binding {
                key: key.into(),
                action,
                layout: Cell::default(),
                source: Box::new(RefCell::new(read)),
            },
            false,
        )
    }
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
            ticket: None,
        }));
        let writer = slot.clone();
        let effect = scope.bind(self.into_inner(), move |value| {
            writer.borrow_mut().assign(value)
        });
        effect.in_region(region);
        (effect, slot)
    }
}

struct Subscription<T: Retained> {
    value: Option<T>,
    visual: Option<T::Visual>,
    layout: Layout,
    region: PaintRegion,
    ticket: Option<Ticket>,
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
        if let Some(ticket) = &mut self.ticket {
            ticket.enqueue();
        }
        self.value = Some(value);
    }
}

impl<T: Retained> Record for Subscription<T> {
    fn fits(&self, area: Rect) -> bool {
        T::MIN_SIZE.fits_in(area)
    }
    fn listen(&mut self, ticket: Ticket) {
        self.ticket = Some(ticket);
    }
    fn target(&self) -> (TypeId, Option<Drag>) {
        (TypeId::of::<T>(), self.value().interaction())
    }
    fn describe(&self) -> (String, Kind) {
        self.value().describe()
    }
    fn project(&mut self, input: &mut dyn Interaction) {
        if let Some(ticket) = &mut self.ticket {
            ticket.acknowledge();
        }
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
