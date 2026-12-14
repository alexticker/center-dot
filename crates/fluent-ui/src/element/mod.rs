//! The application's only view contract. A declaration owns its children and
//! may borrow the model until presentation. No drawing or input registration
//! takes place during construction or measurement.
mod controls;
pub mod custom;
mod layout;
pub(crate) mod live;
mod observe;
mod settings;
mod shell;
use crate::{
    Key, Surface, Ui,
    draw::rect_f,
    layout::{Constraints, Size},
    reactive::Runtime,
    theme::ThemePalette,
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
    pub fn card_width(&self) -> f32 {
        (self.right() - self.left).max(0.)
    }
    pub fn bounds(&self) -> Rect {
        rect_f(0., 0., self.width, self.height)
    }
}

type Present<'a, A, P> = Box<dyn FnOnce(&mut Ui<'_, A, P>, Rect) + 'a>;
type Measure<'a> = Box<dyn Fn(Constraints) -> Size + 'a>;
type Arrange<'a, A, P> =
    Box<dyn for<'b> Fn(Constraints, &[Element<'b, A, P>], layout::Pass) -> (Size, Vec<Rect>) + 'a>;

enum Content<'a, A, P> {
    Widget(Present<'a, A, P>),
    Live(Box<live::Binding<A>>),
    Column(Vec<live::Binding<A>>, f32),
    Measured(Box<dyn layout::Measured<A, P> + 'a>),
    Panel {
        children: Vec<Element<'a, A, P>>,
        arrange: Arrange<'a, A, P>,
    },
}

/// A declarative subtree. Geometry belongs to the parent. Use `at` for an
/// absolute slot, e.g. a graph overlay, and panels for adaptive layouts.
#[must_use = "return the element or include it in a panel"]
pub struct Element<'a, A, P = ()> {
    trace: crate::input::inspector::Measurement,
    content: Content<'a, A, P>,
    key: Option<Key>,
    slot: Option<Rect>,
    measure: Option<Measure<'a>>,
}

impl<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a> Element<'a, A, P> {
    pub(crate) fn widget(present: impl FnOnce(&mut Ui<'_, A, P>, Rect) + 'a) -> Self {
        Self {
            trace: Default::default(),
            content: {
                crate::diagnostics::build();
                Content::Widget(Box::new(present))
            },
            key: None,
            slot: None,
            measure: None,
        }
    }
    pub fn empty() -> Self {
        Self::widget(|_, _| {})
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
        match &self.content {
            Content::Live(item) => item.measure(limits),
            Content::Column(rows, gap) => live::measure(rows, *gap, limits),
            Content::Widget(_) => limits.constrain(Size::default()),
            Content::Measured(node) => limits.constrain(node.measure(limits)),
            Content::Panel { children, arrange } => {
                arrange(limits, children, layout::Pass::Measure).0
            }
        }
    }
    pub fn height_for(&self, width: f32) -> f32 {
        self.measure(Constraints::for_width(width)).height
    }

    fn slots(
        area: Rect,
        children: &[Self],
        arrange: &Arrange<'a, A, P>,
    ) -> impl Iterator<Item = Rect> + use<A, P> {
        let size = Size::new(area.right - area.left, area.bottom - area.top);
        let (_, slots) = arrange(
            Constraints::new(size, size),
            children,
            layout::Pass::Arrange,
        );
        slots.into_iter().map(move |mut slot| {
            slot.left += area.left;
            slot.right += area.left;
            slot.top += area.top;
            slot.bottom += area.top;
            slot
        })
    }

    fn section(&self, key: Key, parent: Rect) -> Option<Rect> {
        let area = self.slot.unwrap_or(parent);
        if self.key == Some(key) {
            return Some(area);
        }
        let Content::Panel { children, arrange } = &self.content else {
            return None;
        };
        children
            .iter()
            .zip(Self::slots(area, children, arrange))
            .find_map(|(child, slot)| child.section(key, slot))
    }

    pub(super) fn present(self, ui: &mut Ui<'_, A, P>, parent: Rect) {
        let area = self.slot.unwrap_or(parent);
        ui.input.stats.visited += 1;
        let painted = ui.input.needs_paint(area) && !matches!(self.content, Content::Panel { .. });
        if ui.input.inspector_enabled() {
            ui.input.trace_element(self.key, area, self.trace, painted);
        }
        if painted {
            ui.input.stats.painted += 1;
        }
        let render = |ui: &mut Ui<'_, A, P>| match self.content {
            Content::Live(item) => live::present(ui, area, vec![*item], 0., false, false),
            Content::Column(rows, gap) => live::present(ui, area, rows, gap, false, true),
            Content::Widget(show) => show(ui, area),
            Content::Measured(node) => node.present(ui, area),
            Content::Panel { children, arrange } => {
                ui.input.stats.arranged += 1;
                let slots = Self::slots(area, &children, &arrange);
                for (child, slot) in children.into_iter().zip(slots) {
                    child.present(ui, slot);
                }
            }
        };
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
    /// Project contents only if this owner still has an open layer.
    pub fn layer(self, owner: crate::NodeId) -> Self {
        self.decorate(move |child, ui, r| {
            ui.layer(owner, |ui| child.present(ui, r));
        })
    }
    pub fn selection_group(self, vertical: bool) -> Self {
        self.decorate(move |child, ui, r| ui.selection_group(vertical, |ui| child.present(ui, r)))
    }
    pub fn viewport(self, dx: f32, dy: f32, clip: Rect) -> Self {
        self.decorate(move |child, ui, r| ui.viewport(dx, dy, clip, |ui| child.present(ui, r)))
    }
    pub fn margins(self, left: f32, padding: f32) -> Self {
        self.decorate(move |child, ui, r| {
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
        let mut result = self.decorate(move |child, ui, area| {
            ui.input.track_dependency(key, area);
            child.present(ui, area)
        });
        result.slot = slot;
        result
    }
    pub fn scrolling(
        self,
        page: P,
        fixed: fn(A) -> bool,
        header_height: f32,
        offset: f32,
        chrome: Self,
    ) -> Self {
        Self::widget(move |ui, r| {
            let animation = ui.input.motion.transition(page, fixed);
            chrome.present(ui, r);
            let height = self.height_for(ui.width);
            let body = rect_f(0., 0., ui.width, height);
            let (bar, offset) =
                ui.input
                    .measure_scrollbar(ui.height, header_height, height, offset, |key| {
                        self.section(key, body)
                    });
            ui.scroll_body(bar, offset, animation, |ui| self.present(ui, body));
        })
    }
    /// Standard settings window with a navigation rail and pinned preview.
    pub fn page(
        self,
        page: P,
        fixed: fn(A) -> bool,
        ctx: &ViewContext<A>,
        title: &'a str,
        chrome: Self,
        header: Self,
    ) -> Self {
        let scroll = ctx.scroll;
        Self::widget(move |ui, r| {
            let animation = ui.input.motion.transition(page, fixed);
            chrome.present(ui, r);
            // Settings body coordinates include the pinned header.
            let top = header.height_for(ui.width);
            let height = self.height_for(ui.width);
            let body = rect_f(0., 0., ui.width, height);
            let (bar, scroll) =
                ui.input
                    .measure_scrollbar(ui.height, top, height - top, scroll, |key| {
                        let mut r = self.section(key, body)?;
                        r.top -= top;
                        r.bottom -= top;
                        Some(r)
                    });
            ui.page(
                crate::PageLayout {
                    title,
                    bar,
                    scroll,
                    dragging: ui.input.scrolling(),
                    animation,
                },
                |ui| header.present(ui, r),
                |ui| self.present(ui, body),
            );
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
    pub fn present<'a>(&mut self, root: Element<'a, A, P>, fixed: fn(A) -> bool)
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
        layout::during_presentation(|| match root {
            Element {
                content: Content::Column(rows, gap),
                key: None,
                slot: None,
                measure: None,
                ..
            } => live::present(self, area, rows, gap, true, true),
            other => other.present(self, area),
        });
        self.finish(fixed);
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
        let Surface { rt, dw, pal } = surface;
        Self(Ui {
            rt,
            dw,
            pal,
            input,
            width,
            height,
            scale,
            left: 0.,
            padding: 0.,
        })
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
