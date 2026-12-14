//! Clock-driven custom visuals independent of target interpolation.
use super::{
    Element, Rect,
    layout::{Node, Paint},
};
use crate::{
    Surface, WidgetContext,
    animation::Sample,
    damage::Damage,
    layout::{Constraints, Size},
    rendering::scene,
};
use std::{cell::Cell, rc::Rc, time::Instant};

struct Canvas<S, F> {
    sample: S,
    paint: F,
}

impl<A: Copy + PartialEq, P: Copy + PartialEq, T: Copy + 'static, S, F> Node<A, P> for Canvas<S, F>
where
    S: Fn(Instant, bool) -> Sample<T> + 'static,
    F: Fn(Surface<'_>, Rect, T) + 'static,
{
    fn paint(&self) -> Paint {
        Paint::Retained
    }
    fn can_measure_children(&self) -> bool {
        false
    }
    fn measure(&self, _: Constraints) -> Size {
        Size::default()
    }
    fn present(self: Box<Self>, ui: &mut WidgetContext<'_, A, P>, area: Rect, damage: Damage) {
        let viewport = crate::draw::rect_f(0., 0., ui.width, ui.height);
        if ui.input.visible_bounds(area, viewport).is_none() {
            return;
        }
        let Self { sample, paint } = *self;
        let enabled = ui.input.motion.enabled;
        let initial = sample(ui.input.motion.now(), enabled);
        if !enabled || !initial.running {
            scene::record_visual(ui, area, damage, move |s, bounds| {
                paint(s, bounds, initial.value)
            });
            return;
        }
        let value = Rc::new(Cell::new(initial.value));
        let current = value.clone();
        scene::record_visual(ui, area, damage, move |s, bounds| {
            paint(s, bounds, current.get())
        });
        let _schedule = scene::animate(ui, area, damage, true, move |now, enabled| {
            let next = sample(now, enabled);
            value.set(next.value);
            enabled && next.running
        });
    }
}

impl<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a> Element<'a, A, P> {
    /// Sample a custom visual from the host clock and motion preference.
    /// Return a resting value when motion is disabled. Visible, running
    /// samples request another frame only within the assigned rectangle.
    /// Repainting a neighbor reuses the latest value without advancing time.
    pub fn animated_canvas<T: Copy + 'static>(
        sample: impl Fn(Instant, bool) -> Sample<T> + 'static,
        paint: impl Fn(Surface<'_>, Rect, T) + 'static,
    ) -> Self {
        Self::node(Canvas { sample, paint }, false)
    }
}
