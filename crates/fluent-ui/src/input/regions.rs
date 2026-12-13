//! Track client-space bounds at the same point as input projection. These
//! coordinates include scrolling and nested transforms, never the paint tile.
use super::{Input, Rect};
use crate::{
    NodeId,
    damage::{self, Damage, PaintRegion},
    motion::FrameQueue,
};
use windows::Win32::Foundation::{HWND, RECT};

impl<A, P> Input<A, P> {
    fn mapped_damage(&self, area: Rect, scale: f32) -> Damage {
        let vp = self.viewport();
        Damage::area(vp.intersect(vp.map(area)), scale)
    }

    pub(crate) fn track_region(&self, region: &PaintRegion, area: Rect, scale: f32) {
        let damage = self.mapped_damage(area, scale);
        // A clipped control may still need to publish a new UIA value.
        region.set(if self.accessible && damage == Damage::Empty {
            Damage::Full
        } else {
            damage
        });
    }

    /// Use after registering nodes and sampling animations. A skipped visual
    /// must still participate in tab order, input, and accessibility.
    pub fn needs_paint(&self, area: Rect) -> bool {
        self.paint_clip
            .is_none_or(|clip| self.mapped_damage(area, self.scale).intersects(clip))
    }

    /// Register the visible caret of the active editor in local DIPs.
    pub fn set_text_caret(&mut self, area: Rect) {
        let vp = self.viewport();
        let r = vp.intersect(vp.map(area));
        self.text_caret = (r.right > r.left && r.bottom > r.top).then_some(r);
    }

    /// The active text caret, in physical client pixels for the input method.
    pub fn text_caret(&self) -> Option<RECT> {
        self.text_caret.map(|r| damage::pixels(r, self.scale, 0.))
    }

    /// Schedule a local animation in the current viewport.
    pub fn animate_region(&mut self, area: Rect) {
        if self.motion.enabled {
            self.animation.include(self.mapped_damage(area, self.scale));
            self.motion.active = true;
        }
    }

    /// Request a redraw from a background worker after sending new data.
    /// The notifier becomes inert when this runtime detaches its window.
    pub fn repaint_notifier(&self) -> Option<impl Fn() + Send + 'static + use<A, P>> {
        self.wake.as_ref().map(|wake| wake.notifier())
    }

    /// Observe explicit invalidations and binding damage on an offscreen runtime. A missing
    /// rectangle requests a full frame. Native hosts install their own waker.
    pub fn set_offscreen_waker(&self, wake: impl Fn(Option<RECT>) + 'static) {
        assert!(
            self.wake.is_none(),
            "detach the native window before observing offscreen damage"
        );
        self.graph.set_damage_waker(move |damage| match damage {
            Damage::Area(area) => wake(Some(area)),
            Damage::Full => wake(None),
            Damage::Empty => {}
        });
    }

    /// Request a repaint of local DIPs. Native windows merge overlapping requests.
    pub fn invalidate(&self, area: Rect) {
        self.graph.wake(self.mapped_damage(area, self.scale));
    }
}

impl<A: Copy + PartialEq, P: Copy + PartialEq> Input<A, P> {
    /// Match the canvas' actual drawing scale, including scaled-down windows.
    pub fn begin_paint(&mut self, hwnd: HWND, dpi: u32, dirty: RECT) {
        self.attach_window(hwnd);
        self.begin_offscreen(crate::uia::active(hwnd), dpi, dirty);
    }

    /// Apply the DPI and physical clip of D2dCanvas::render_region without a window.
    pub fn begin_offscreen(&mut self, accessible: bool, dpi: u32, dirty: RECT) {
        self.begin_pass(accessible);
        self.scale = dpi.max(1) as f32 / 96.;
        self.paint_clip = Some(dirty);
    }

    pub(crate) fn node_damage(&self, id: NodeId) -> Damage {
        let Some(i) = self.index_of(id) else {
            return Damage::Full;
        };
        let target = &self.targets[i];
        Damage::area(
            target.control.viewport.intersect(target.paint_bounds),
            self.scale,
        )
    }

    fn next_frame(&self) -> Damage {
        if !self.motion.active {
            return Damage::Empty;
        }
        let mut damage = self.animation;
        let mut tracked = false;
        self.motion.visit_active(|id| {
            tracked = true;
            damage.include(id.map_or(Damage::Full, |id| self.node_damage(id)));
        });
        // Older custom controls can still request an unbounded animation.
        if !tracked && damage == Damage::Empty {
            Damage::Full
        } else {
            damage
        }
    }

    /// Call once after projection. Idle windows do not wake the frame worker.
    pub fn schedule_frame(&self, frames: &FrameQueue) {
        frames.request(self.next_frame());
    }
}
