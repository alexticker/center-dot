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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        accessibility::Kind,
        draw::rect_f,
        layout::Track,
        rendering::{Scene, View},
    };
    use std::{cell::Cell, rc::Rc};

    #[test]
    fn reentrant_damage_is_merged_and_delivered_after_the_current_callback() {
        let input = Rc::new(Input::<u8>::default());
        let events = Rc::new(std::cell::RefCell::new(Vec::new()));
        input.set_offscreen_waker({
            let target = Rc::downgrade(&input);
            let events = events.clone();
            move |area| {
                // Holding the borrow also checks that delivery is not recursive.
                let mut events = events.borrow_mut();
                events.push(area);
                if events.len() == 1 {
                    let target = target.upgrade().unwrap();
                    target.invalidate(rect_f(280., 10., 12., 12.));
                    target.invalidate(rect_f(310., 30., 10., 15.));
                }
            }
        });
        input.invalidate(rect_f(10., 10., 12., 12.));
        assert_eq!(
            &*events.borrow(),
            &[
                Some(RECT {
                    left: 4,
                    top: 4,
                    right: 28,
                    bottom: 28
                }),
                Some(RECT {
                    left: 274,
                    top: 4,
                    right: 326,
                    bottom: 51
                }),
            ]
        );
    }

    #[test]
    fn a_dirty_binding_paints_one_leaf_and_keeps_both_input_and_uia_nodes() {
        let mut input = Input::<u8>::default();
        let rt = input.reactive().clone();
        let value = rt.signal(0);
        let source = value.clone();
        let mut scene = Scene::new(
            &rt,
            View::row(
                20.,
                [
                    (Track::fixed(80.), View::button("Open", 1)),
                    (
                        Track::fixed(100.),
                        View::button("Count", 2).bind_text(move || source.get().to_string()),
                    ),
                ],
            ),
        );
        let wake = Rc::new(Cell::new(Damage::Empty));
        rt.set_damage_waker({
            let wake = wake.clone();
            move |rect| wake.set(rect)
        });
        let draw = |input: &mut Input<u8>, scene: &mut Scene<u8>, clip| {
            input.begin_pass(true);
            input.scale = 2.25;
            input.paint_clip = clip;
            input.push_viewport(10., -30., rect_f(10., 0., 200., 100.));
            let mut painted = Vec::new();
            scene.replay(input, rect_f(0., 40., 200., 32.), Some(2.25), |cmd, _| {
                painted.push(cmd.action.unwrap())
            });
            input.pop_viewport();
            input.end_pass();
            painted
        };
        assert_eq!(draw(&mut input, &mut scene, None), [1, 2]);
        let first = input.node_at(0).unwrap();
        let before = scene.stats();
        assert!(input.focus_node(first));
        value.set(1);
        let Damage::Area(clip) = wake.get() else {
            panic!("missing leaf invalidation")
        };
        assert_eq!(
            clip,
            RECT {
                left: 234,
                top: 9,
                right: 486,
                bottom: 108
            }
        );
        assert_eq!(draw(&mut input, &mut scene, Some(clip)), [2]);
        assert_eq!(input.focused_node(), Some(first));
        assert_eq!(input.at(25., 21., |_| false).unwrap().action, 1);
        let nodes = input.semantic_nodes(|a| a.to_string(), |_| false, |_| None);
        assert_eq!((nodes.len(), nodes[1].name()), (2, "1"));
        assert_eq!(
            (scene.stats().layouts, scene.stats().updates),
            (before.layouts, before.updates + 1)
        );
    }

    #[test]
    fn batches_union_moved_bounds_and_unbounded_effects_win() {
        let mut input = Input::<u8>::default();
        let rt = input.reactive().clone();
        let owner = rt.scope();
        let log = Rc::new(std::cell::RefCell::new(Vec::new()));
        rt.set_damage_waker({
            let log = log.clone();
            move |d| log.borrow_mut().push(d)
        });
        let a = rt.signal(0);
        let b = rt.signal(false);
        let bind = |source: crate::reactive::Signal<i32>, rect| {
            let region = PaintRegion::default();
            input.track_region(&region, rect, 1.5);
            owner
                .bind(move || source.get(), |_| {})
                .in_region(region.clone());
            region
        };
        let first = bind(a.clone(), rect_f(10., 10., 10., 10.));
        bind(a.clone(), rect_f(60., 20., 12., 14.));
        let general = b.clone();
        owner.effect(move || {
            general.get();
        });
        rt.batch(|| {
            a.set(1);
            a.set(2);
        });
        input.push_viewport(-6., -12., rect_f(0., 0., 80., 40.));
        input.track_region(&first, rect_f(10., 10., 10., 10.), 1.5);
        input.pop_viewport();
        a.set(3);
        rt.batch(|| {
            b.set(true);
            a.set(4);
        });
        assert_eq!(
            &*log.borrow(),
            &[
                Damage::Area(RECT {
                    left: 6,
                    top: 6,
                    right: 117,
                    bottom: 60
                }),
                Damage::Area(RECT {
                    left: -3,
                    top: -9,
                    right: 117,
                    bottom: 60
                }),
                Damage::Full,
            ]
        );
    }

    #[test]
    fn active_group_and_busy_progress_share_a_frame_without_full_invalidation() {
        let mut input = Input::<u8>::default();
        input.begin_pass(false);
        input.motion.enabled = true;
        for id in 0..3 {
            input.register(rect_f(30. * id as f32, 5., 30., 24.), id, || {
                ("Star".into(), Kind::Button)
            });
        }
        input.set_paint_bounds(rect_f(0., 5., 90., 24.));
        input.finish_group(0, false);
        input.end_pass();
        assert_eq!(input.next_frame(), Damage::Empty);
        assert_eq!(
            input.node_damage(input.node_at(0).unwrap()),
            Damage::area(rect_f(0., 5., 30., 24.), 1.)
        );
        let id = input.node_at(2).unwrap();
        input
            .motion
            .sample_node(id, crate::motion::Track::Hover(2), 1.);
        assert_eq!(
            input.next_frame(),
            Damage::Area(RECT {
                left: -6,
                top: -1,
                right: 96,
                bottom: 35
            })
        );
        input.animate_region(rect_f(22., 45., 140., 5.));
        assert_eq!(
            input.next_frame(),
            Damage::Area(RECT {
                left: -6,
                top: -1,
                right: 168,
                bottom: 56
            })
        );
        input
            .motion
            .sample_node(id, crate::motion::Track::Reveal(1), 0.);
        input
            .motion
            .sample_node(id, crate::motion::Track::Reveal(1), 1.);
        assert_eq!(input.next_frame(), Damage::Full);
    }

    #[test]
    fn clipped_hover_does_not_force_full_animation_frames() {
        let mut input = Input::<u8>::default();
        input.begin_pass(false);
        input.motion.enabled = true;
        input.push_viewport(0., -50., rect_f(0., 0., 200., 100.));
        input.register(rect_f(10., 2., 48., 32.), 1, || {
            ("Open".into(), Kind::Button)
        });
        input.pop_viewport();
        input.end_pass();
        let id = input.node_at(0).unwrap();
        input
            .motion
            .sample_node(id, crate::motion::Track::Hover(1), 1.);
        assert!(input.motion.active);
        assert_eq!(input.next_frame(), Damage::Empty);
    }

    #[test]
    fn caret_uses_client_dpi_and_clips_scrolled_text_before_rounding() {
        let mut input = Input::<u8>::default();
        input.begin_pass(false);
        input.scale = 1.5;
        input.push_viewport(10., -10., rect_f(10., 3., 80., 27.));
        input.set_text_caret(rect_f(4.5, 10., 1., 18.));
        assert_eq!(
            input.text_caret(),
            Some(RECT {
                left: 21,
                top: 4,
                right: 24,
                bottom: 27
            })
        );
        input.set_text_caret(rect_f(105., 10., 1., 18.));
        assert!(input.text_caret().is_none());
        input.pop_viewport();
        input.set_text_caret(rect_f(14., 10., 1., 18.));
        input.end_pass();
        input.begin_pass(false);
        assert!(input.text_caret().is_none());
    }
}
