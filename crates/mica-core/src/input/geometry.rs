//! Transform and clip stack shared by hit testing, focus and semantics.
use super::{Rect, WindowRuntime};

#[derive(Clone, Copy, Default)]
pub(crate) struct Viewport {
    pub x: f32,
    pub y: f32,
    pub clip: Option<Rect>,
}
impl Viewport {
    pub fn map(self, mut rect: Rect) -> Rect {
        rect.left += self.x;
        rect.right += self.x;
        rect.top += self.y;
        rect.bottom += self.y;
        rect
    }
    pub fn intersect(self, mut r: Rect) -> Rect {
        if let Some(clip) = self.clip {
            r.left = r.left.max(clip.left);
            r.top = r.top.max(clip.top);
            r.right = r.right.min(clip.right);
            r.bottom = r.bottom.min(clip.bottom);
        }
        r
    }
}
impl<A, P> WindowRuntime<A, P> {
    pub(crate) fn viewport(&self) -> Viewport {
        self.viewports.last().copied().unwrap_or_default()
    }
    /// A viewport has its own window-space clip. Only the root relies on
    /// the caller's fallback, since nested layouts can change WidgetContext::height.
    pub fn visible_bounds(&self, area: Rect, fallback: Rect) -> Option<Rect> {
        let mut viewport = self.viewport();
        viewport.clip.get_or_insert(fallback);
        let bounds = viewport.intersect(viewport.map(area));
        (bounds.left < bounds.right && bounds.top < bounds.bottom).then_some(bounds)
    }
    /// The clip is relative to the parent, the translation places the child.
    pub fn push_viewport(&mut self, dx: f32, dy: f32, clip: Rect) {
        let parent = self.viewport();
        self.viewports.push(Viewport {
            x: parent.x + dx,
            y: parent.y + dy,
            clip: Some(parent.intersect(parent.map(clip))),
        });
    }
    pub fn pop_viewport(&mut self) {
        self.viewports.pop().expect("no viewport to close");
    }
}
