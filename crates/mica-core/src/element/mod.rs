//! The application's only view contract. A declaration owns its children and
//! may borrow the model until presentation. No drawing or input registration
//! takes place during construction or measurement.

pub mod builders;
mod component;
pub mod custom;
mod layout;
pub(crate) use layout::during_presentation;
mod observe;
mod repeater;
mod retained;
pub use repeater::ItemsRepeater;

use crate::{
    Key, Surface, WidgetContext,
    layout::{Constraints, Size},
    uia::Kind,
};
pub use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F as Rect;

type Measure<'a> = Box<dyn Fn(Constraints) -> Size + 'a>;
/// A declarative subtree. Geometry belongs to the parent. Use `at` for an
/// absolute slot, e.g. a graph overlay, and panels for adaptive layouts.
#[must_use = "return the element or include it in a panel"]
pub struct Element<'a, A, P = ()> {
    trace: crate::input::inspector::Measurement,
    pending: std::cell::Cell<bool>,
    // Conservative summary computed at construction. A pure static tree
    // can paint directly without retaining a second copy of its visuals.
    pub(crate) may_bind: bool,
    node: Box<dyn layout::Node<A, P> + 'a>,
    key: Option<Key>,
    slot: Option<Rect>,
    measure: Option<Measure<'a>>,
}

impl<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a> Element<'a, A, P> {
    /// Declare a leaf with access to input and paint resources during projection.
    /// Use [Self::with_content] when its desired size depends on borrowed state.
    pub fn widget(present: impl FnOnce(&mut WidgetContext<'_, A, P>, Rect) + 'a) -> Self {
        Self::with_content((), |_, _| Size::default(), move |(), ui, r| present(ui, r))
    }
    pub fn empty() -> Self {
        Self::overlay([])
    }
    pub fn key(mut self, key: impl Into<Key>) -> Self {
        self.key = Some(key.into());
        self
    }
    pub fn at(mut self, area: Rect) -> Self {
        self.slot = Some(area);
        self
    }
    pub fn sized(self, w: f32, h: f32) -> Self {
        self.measured(move |c| c.constrain(Size::new(w, h)))
    }
    pub fn measured(mut self, measure: impl Fn(Constraints) -> Size + 'a) -> Self {
        self.measure = Some(Box::new(measure));
        self
    }
    pub fn measure(&self, limits: Constraints) -> Size {
        crate::diagnostics::measure();
        let desired = self.measure_content(limits);
        self.trace.record(limits, desired);
        desired
    }
    fn measure_content(&self, limits: Constraints) -> Size {
        if let Some(r) = self.slot {
            return limits.constrain(Size::new(r.right - r.left, r.bottom - r.top));
        }
        if let Some(measure) = &self.measure {
            return limits.constrain(measure(limits));
        }
        limits.constrain(self.node.measure(limits))
    }
    pub fn height_for(&self, width: f32) -> f32 {
        self.measure(Constraints::for_width(width)).height
    }

    pub fn section(&self, key: Key, parent: Rect) -> Option<Rect> {
        let area = self.slot.unwrap_or(parent);
        if self.key == Some(key) {
            return Some(area);
        }
        self.node.section(key, area)
    }

    /// Resolve local state before a custom host asks for intrinsic sizes.
    /// Ordinary panels and decorators propagate this step automatically.
    pub fn prepare(&self, ui: &mut WidgetContext<'_, A, P>) {
        if self.pending.get() {
            let parent = crate::input::mount::Parent::of(ui.input.parent);
            self.prepare_under(ui.input, parent);
        }
    }

    fn prepare_under(
        &self,
        input: &mut crate::WindowRuntime<A, P>,
        parent: crate::input::mount::Parent,
    ) {
        if !self.pending.replace(false) {
            return;
        }
        let parent = match self.key {
            Some(key) => parent.child(input, crate::runtime::Identity::Region(key)),
            None => parent,
        };
        self.node.prepare(input, parent);
    }

    pub fn present(self, ui: &mut WidgetContext<'_, A, P>, parent: Rect) {
        self.prepare(ui);
        let area = self.slot.unwrap_or(parent);
        ui.input.frame.stats.visited += 1;
        let damage = ui.input.project_area(area);
        let paint = self.node.paint();
        if matches!(paint, layout::Paint::Immediate) {
            ui.input.mark_immediate(damage);
        }
        let painted = ui
            .input
            .frame
            .paint_clip
            .is_none_or(|clip| damage.intersects(clip))
            && !matches!(paint, layout::Paint::Children);
        if ui.input.inspector_enabled() {
            ui.input.trace_element(self.key, area, self.trace, painted);
        }
        if painted {
            ui.input.frame.stats.painted += 1;
        }
        let render = |ui: &mut WidgetContext<'_, A, P>| self.node.present(ui, area, damage);
        if let Some(key) = self.key {
            ui.keyed(key, render)
        } else {
            render(ui)
        }
    }

    /// A custom visual has no access to input registration. The renderer
    /// can skip it entirely when the invalid region misses its bounds.
    pub fn canvas(paint: impl FnOnce(Surface<'_>, Rect) + 'a) -> Self {
        Self::with_content(
            (),
            |_, _| Default::default(),
            move |(), ui, r| {
                if ui.input.needs_paint(r) {
                    paint(ui.surface(), r)
                }
            },
        )
    }
    pub fn viewport(self, dx: f32, dy: f32, clip: Rect) -> Self {
        self.scope(move |child, ui, r| ui.viewport(dx, dy, clip, |ui| child.present(ui, r)))
    }
    pub fn margins(self, left: f32, padding: f32) -> Self {
        self.scope(move |child, ui, r| {
            let old = (ui.left, ui.padding);
            (ui.left, ui.padding) = (left, padding);
            child.present(ui, r);
            (ui.left, ui.padding) = old;
        })
    }
    /// Declare an external paint dependency, e.g. an application-owned
    /// setting shared by a slider and a preview. Every dependent on the
    /// window receives the same invalidation via WindowRuntime::invalidate_keys.
    pub fn invalidate_on(mut self, key: impl Into<Key>) -> Self {
        let key = key.into();
        let slot = self.slot.take();
        let mut result = self.scope(move |child, ui, area| {
            ui.project_dependency(Some(key), area, |ui| child.present(ui, area));
        });
        result.slot = slot;
        result
    }
    pub fn passive(self, id: A, name: impl Into<String>, kind: Kind) -> Self {
        let text = name.into();
        self.scope(move |child, ui, r| {
            child.present(ui, r);
            ui.input.passive(r, id, || (text, kind));
        })
    }
    pub fn interactive(
        id: A,
        name: impl Into<String>,
        kind: Kind,
        paint: impl FnOnce(Surface<'_>, Rect, f32, bool) + 'a,
    ) -> Self {
        let text = name.into();
        Self::with_content(
            (),
            |_, _| Default::default(),
            move |(), ui, r| {
                let (over, down) = ui.input.register(r, id, || (text, kind));
                if ui.input.needs_paint(r) {
                    paint(ui.surface(), r, over, down)
                }
            },
        )
    }
}
