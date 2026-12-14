//! The application's only view contract. A declaration owns its children and
//! may borrow the model until presentation. No drawing or input registration
//! takes place during construction or measurement.

pub mod builders;
mod component;
pub mod custom;
mod layout;
pub(crate) mod live;
mod observe;
mod repeater;
pub use repeater::ItemsRepeater;

use crate::{
    Key, Surface, Ui,
    draw::rect_f,
    layout::{Constraints, Size},
    reactive::Runtime,
    theme::ThemePalette,
    uia::Kind,
};
pub use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F as Rect;

/// Immutable inputs for building a view. No native drawing target or mutable
/// input state is available to application code during this phase.
#[derive(Clone)]
pub struct ViewContext<A> {
    pub width: f32,
    pub height: f32,
    pub left: f32,
    pub padding: f32,
    pub scale: f32,
    pub pal: ThemePalette,
    pub focus: Option<A>,
    pub runtime: Runtime,
    pub scroll: f32,
}
impl<A> ViewContext<A> {
    pub fn right(&self) -> f32 {
        self.width - self.padding
    }
    pub fn content_width(&self) -> f32 {
        (self.right() - self.left).max(0.)
    }
    pub fn bounds(&self) -> Rect {
        rect_f(0., 0., self.width, self.height)
    }
}

type Measure<'a> = Box<dyn Fn(Constraints) -> Size + 'a>;
/// A declarative subtree. Geometry belongs to the parent. Use `at` for an
/// absolute slot, e.g. a graph overlay, and panels for adaptive layouts.
#[must_use = "return the element or include it in a panel"]
pub struct Element<'a, A, P = ()> {
    trace: crate::input::inspector::Measurement,
    pending: std::cell::Cell<bool>,
    node: Box<dyn layout::Node<A, P> + 'a>,
    key: Option<Key>,
    slot: Option<Rect>,
    measure: Option<Measure<'a>>,
}

impl<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a> Element<'a, A, P> {
    /// Declare a leaf with access to input and paint resources during projection.
    /// Use [Self::with_content] when its desired size depends on borrowed state.
    pub fn widget(present: impl FnOnce(&mut Ui<'_, A, P>, Rect) + 'a) -> Self {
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
    pub fn prepare(&self, ui: &mut Ui<'_, A, P>) {
        if self.pending.get() {
            let parent = crate::input::mount::Parent::of(ui.input.parent);
            self.prepare_under(ui.input, parent);
        }
    }

    fn prepare_under(&self, input: &mut crate::Input<A, P>, parent: crate::input::mount::Parent) {
        if !self.pending.replace(false) {
            return;
        }
        let parent = match self.key {
            Some(key) => parent.child(input, crate::runtime::Identity::Region(key)),
            None => parent,
        };
        self.node.prepare(input, parent);
    }

    pub fn present(self, ui: &mut Ui<'_, A, P>, parent: Rect) {
        self.prepare(ui);
        let area = self.slot.unwrap_or(parent);
        ui.input.stats.visited += 1;
        let damage = ui.input.project_area(area);
        let paint = self.node.paint();
        if matches!(paint, layout::Paint::Immediate) {
            ui.input.mark_immediate(damage);
        }
        let painted = ui
            .input
            .paint_clip
            .is_none_or(|clip| damage.intersects(clip))
            && !matches!(paint, layout::Paint::Children);
        if ui.input.inspector_enabled() {
            ui.input.trace_element(self.key, area, self.trace, painted);
        }
        if painted {
            ui.input.stats.painted += 1;
        }
        let render = |ui: &mut Ui<'_, A, P>| self.node.present(ui, area, damage);
        if let Some(key) = self.key {
            ui.keyed(key, render)
        } else {
            render(ui)
        }
    }

    /// A custom visual has no access to input registration. The renderer
    /// can skip it entirely when the invalid region misses its bounds.
    pub fn canvas(paint: impl FnOnce(Surface<'_>, Rect) + 'a) -> Self {
        Self::widget(move |ui, r| {
            if ui.input.needs_paint(r) {
                paint(ui.surface(), r)
            }
        })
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
        Self::widget(move |ui, r| {
            let (over, down) = ui.input.register(r, id, || (text, kind));
            if ui.input.needs_paint(r) {
                paint(ui.surface(), r, over, down)
            }
        })
    }
}

impl<A: Copy + PartialEq, P: Copy + PartialEq> Ui<'_, A, P> {
    pub fn context(&self, scroll: f32) -> ViewContext<A> {
        ViewContext {
            width: self.width,
            height: self.height,
            left: self.left,
            padding: self.padding,
            scale: self.scale,
            pal: *self.pal,
            focus: self.input.focus,
            runtime: self.input.reactive().clone(),
            scroll: scroll.max(0.),
        }
    }
    pub(crate) fn present<'a>(&mut self, root: Element<'a, A, P>, fixed: fn(A) -> bool)
    where
        A: 'a,
        P: 'a,
    {
        self.input
            .motion
            .start_frame(self.input.clock.unwrap_or_else(std::time::Instant::now));
        let area = rect_f(0., 0., self.width, self.height);
        self.input.client_pixels = Some((
            (self.width * self.scale).round() as i32,
            (self.height * self.scale).round() as i32,
        ));
        self.input.scene = Some(live::Scene::new(self));
        layout::during_presentation(|| root.present(self, area));
        self.finish(fixed);
        live::Scene::commit(self);
    }
}

/// One presentation on a custom Direct2D host. Only the completed
/// declaration reaches the renderer. A frame can be consumed exactly once.
pub struct Frame<'r, A, P>(Ui<'r, A, P>);
impl<'r, A: Copy + PartialEq, P: Copy + PartialEq> Frame<'r, A, P> {
    pub fn new(
        surface: Surface<'r>,
        input: &'r mut crate::Input<A, P>,
        width: f32,
        height: f32,
        scale: f32,
    ) -> Self {
        Self(Ui::new(surface, input, width, height, scale))
    }
    pub fn margins(mut self, left: f32, padding: f32) -> Self {
        self.0.left = left;
        self.0.padding = padding;
        self
    }
    pub fn show<'a>(
        mut self,
        scroll: f32,
        fixed: fn(A) -> bool,
        view: impl FnOnce(ViewContext<A>) -> Element<'a, A, P>,
    ) where
        A: 'a,
        P: 'a,
    {
        self.0.show(scroll, fixed, view);
    }
}
