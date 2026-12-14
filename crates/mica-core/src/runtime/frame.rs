//! Shared lifecycle for native windows, custom render targets and the test host.
use super::{FramePath, FrameStats, Surface, WidgetContext, diagnostics::Work};
use crate::{
    Element,
    damage::DamageSet,
    draw::rect_f,
    element::Rect,
    reactive::Runtime,
    rendering::scene::{self, Scene},
    theme::ThemePalette,
};

/// Window-local state that survives a retained update. A declaration clears
/// the old scene and projection together before recording a replacement.
pub(crate) struct FrameState<A> {
    pub(crate) paint_clip: Option<DamageSet>,
    pub(crate) client_pixels: Option<(i32, i32)>,
    pub(crate) scene: Option<Scene<A>>,
    pub(crate) changed: Vec<usize>,
    pub(crate) patch_target: Option<usize>,
    pub(crate) stats: FrameStats,
    pub(crate) clock: Option<std::time::Instant>,
    pub(crate) commits: Vec<Box<dyn FnOnce()>>,
}
impl<A> Default for FrameState<A> {
    fn default() -> Self {
        Self {
            paint_clip: None,
            client_pixels: None,
            scene: None,
            changed: Vec::new(),
            patch_target: None,
            stats: FrameStats::default(),
            clock: None,
            commits: Vec::new(),
        }
    }
}
impl<A> FrameState<A> {
    pub(crate) fn reset(&mut self) {
        *self = Self {
            clock: self.clock,
            ..Self::default()
        };
    }
    pub(crate) fn plan(&self, dirty: DamageSet, stable: bool) -> FramePath {
        self.scene
            .as_ref()
            .map_or(FramePath::Declare, |scene| scene.path(dirty, stable))
    }
    pub(crate) fn begin(&mut self, dirty: DamageSet, path: FramePath) {
        self.paint_clip = Some(dirty);
        self.stats = FrameStats {
            path,
            ..FrameStats::default()
        };
        self.changed.clear();
    }
    pub(crate) fn changed_targets(&self) -> Option<&[usize]> {
        (self.stats.path == FramePath::Replay).then_some(&self.changed)
    }
}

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

impl<A: Copy + PartialEq, P: Copy + PartialEq> WidgetContext<'_, A, P> {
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
        self.input.motion.start_frame(
            self.input
                .frame
                .clock
                .unwrap_or_else(std::time::Instant::now),
        );
        let area = rect_f(0., 0., self.width, self.height);
        self.input.frame.client_pixels = Some((
            (self.width * self.scale).round() as i32,
            (self.height * self.scale).round() as i32,
        ));
        // A pressed visual becomes stale on release even if a different
        // binding is the only pending write. Capture frames are transient.
        self.input.frame.scene = (root.may_bind
            && !self.input.captured()
            && !self.input.inspector_enabled()
            && self.input.top_layer().is_none())
        .then(|| Scene::new(self));
        root.present(self, area);
        self.finish(fixed);
        Scene::commit(self);
    }
}

/// One presentation on a custom Direct2D host. Only the completed
/// declaration reaches the renderer. A frame can be consumed exactly once.
pub struct Frame<'r, A, P>(WidgetContext<'r, A, P>);
impl<'r, A: Copy + PartialEq, P: Copy + PartialEq> Frame<'r, A, P> {
    pub fn new(
        surface: Surface<'r>,
        input: &'r mut crate::WindowRuntime<A, P>,
        width: f32,
        height: f32,
        scale: f32,
    ) -> Self {
        Self(WidgetContext::new(surface, input, width, height, scale))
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
impl<A: Copy + PartialEq, P: Copy + PartialEq> WidgetContext<'_, A, P> {
    pub(crate) fn show<'a>(
        &mut self,
        scroll: f32,
        fixed: fn(A) -> bool,
        view: impl FnOnce(ViewContext<A>) -> Element<'a, A, P>,
    ) where
        A: 'a,
        P: 'a,
    {
        self.input.reactive().drain_tasks();
        let work = Work::start();
        crate::style::with_text_scale(self.pal.text_scale, || {
            if scene::update(self, fixed, scroll) {
                return;
            }
            crate::element::during_presentation(|| {
                let root = view(self.context(scroll));
                self.present(root, fixed);
            });
        });
        work.finish(&mut self.input.frame.stats);
    }
}
