//! Track client-space bounds at the same point as input projection. These
//! coordinates include scrolling and nested transforms, never the paint tile.
use super::{Rect, WindowRuntime};
use crate::{
    Key, NodeId, WidgetContext,
    damage::{self, Damage, DamageSet, PaintRegion},
    motion::FrameQueue,
};
use std::collections::HashMap;
use windows::Win32::Foundation::{HWND, RECT};

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Dependency {
    Field(Key),
    Observer(NodeId),
    Scroll { index: Option<usize>, offset: u64 },
}

/// Declarations can change geometry after the host has committed its paint
/// clip. Remember the actual projected bounds until the next full projection.
/// Property-only updates retain this map, just like the input targets.
#[derive(Default)]
pub(super) struct Dependencies {
    previous: HashMap<Dependency, Damage>,
    current: HashMap<Dependency, Damage>,
    collecting: Option<Damage>,
    follow_up: bool,
}

impl Dependencies {
    pub(super) fn begin(&mut self) {
        std::mem::swap(&mut self.previous, &mut self.current);
        self.current.clear();
        self.collecting = None;
        self.follow_up = false;
    }

    fn include(&mut self, damage: Damage) {
        if let Some(parent) = &mut self.collecting {
            parent.include(damage);
        }
    }

    fn uncovered(&self, dirty: DamageSet, size: (i32, i32)) -> Damage {
        let client = RECT {
            right: size.0,
            bottom: size.1,
            ..Default::default()
        };
        if dirty.covers(client) {
            return Damage::Empty;
        }
        let mut missing = Damage::Empty;
        // Look in both directions for moves, newly inserted and removed
        // content. Stable scopes never expand an unrelated paint request.
        for (from, to) in [
            (&self.previous, &self.current),
            (&self.current, &self.previous),
        ] {
            for (source, damage) in from {
                if Some(damage) == to.get(source) {
                    continue;
                }
                let Some(areas) = damage.regions() else {
                    return Damage::Full;
                };
                for &area in areas.clipped(size).rects() {
                    if !dirty.covers(area) {
                        missing.include(Damage::Area(area));
                    }
                }
            }
        }
        missing
    }
}

impl<A, P> WidgetContext<'_, A, P> {
    /// A subtree can paint outside its assigned slot. Accumulate all
    /// projected slots in client pixels before restoring the parent scope.
    pub(crate) fn project_dependency(
        &mut self,
        field: Option<Key>,
        area: Rect,
        project: impl FnOnce(&mut Self),
    ) -> Damage {
        let source = match field {
            Some(key) => Dependency::Field(key),
            None => Dependency::Observer(self.input.parent.expect("mounted observer")),
        };
        let initial = self.input.mapped_damage(area, self.scale);
        let outer = self.input.dependencies.collecting.replace(initial);
        project(self);
        let client = self.input.frame.client_pixels;
        let scopes = &mut self.input.dependencies;
        let bounds = std::mem::replace(&mut scopes.collecting, outer).unwrap();
        scopes.include(bounds);
        // An initially invisible subtree can move back into the client.
        // Even without UIA it needs a paint event to discover that geometry.
        let bounds = if let Some(size) = client
            && let Some(areas) = bounds.regions()
            && areas.clipped(size).rects().is_empty()
        {
            Damage::Area(RECT {
                right: 1,
                bottom: 1,
                ..Default::default()
            })
        } else {
            bounds
        };
        scopes.current.entry(source).or_default().include(bounds);
        bounds
    }
}

impl<A, P> WindowRuntime<A, P> {
    fn mapped_damage(&self, area: Rect, scale: f32) -> Damage {
        let vp = self.viewport();
        Damage::area(vp.intersect(vp.map(area)), scale)
    }

    pub(crate) fn project_area(&mut self, area: Rect) -> Damage {
        let damage = self.mapped_damage(area, self.scale);
        self.dependencies.include(damage);
        damage
    }

    /// A partial frame can discover a changed scroll position after its
    /// dirty clip has been selected. Retain the old and new viewports just
    /// like any other moving subtree. The unscrolled position needs no entry.
    pub(super) fn track_scroll(&mut self, index: Option<usize>, offset: f64, area: Rect) {
        if offset > 0. {
            let key = Dependency::Scroll {
                index,
                offset: offset.to_bits(),
            };
            let damage = self.mapped_damage(area, self.scale);
            self.dependencies.current.insert(key, damage);
        }
    }

    pub(crate) fn track_damage(&self, region: &PaintRegion, damage: Damage) {
        // A completely off-client rectangle does not schedule WM_PAINT.
        // UIA still needs a successful frame before publishing its new value.
        // Wake with the smallest valid region and replay its background.
        if let Some((width, height)) = self.frame.client_pixels
            && let Damage::Area(r) = damage
            && (r.left >= width || r.top >= height || r.bottom <= 0 || r.right <= 0)
        {
            region.set(if self.accessible {
                Damage::Area(RECT {
                    right: 1,
                    bottom: 1,
                    ..Default::default()
                })
            } else {
                Damage::Empty
            });
            return;
        }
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
        self.frame
            .paint_clip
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
        self.set_damage_waker(move |damage| wake(damage.map(|regions| regions.bounds())));
    }

    /// Observe disjoint invalidations in physical pixels. None means a full frame.
    pub fn set_damage_waker(&self, wake: impl Fn(Option<DamageSet>) + 'static) {
        assert!(
            self.wake.is_none(),
            "detach the native window before observing offscreen damage"
        );
        self.graph
            .set_damage_waker(move |damage| wake(damage.regions()));
    }

    // Explicit invalidation means that view-owned data may have changed.
    // Even if a signal wakes the same frame, it cannot replay old visuals.
    fn invalidate_model(&self, damage: Damage) {
        if let Some(scene) = &self.frame.scene {
            scene.invalidate();
        }
        self.graph.wake(damage);
    }

    /// Request a repaint of local DIPs. Native windows merge overlapping requests.
    pub fn invalidate(&self, area: Rect) {
        self.invalidate_model(self.mapped_damage(area, self.scale));
    }

    pub(super) fn finish_dependencies(&mut self) {
        if let (Some(clip), Some(size)) = (self.frame.paint_clip, self.frame.client_pixels) {
            let missing = self.dependencies.uncovered(clip, size);
            if missing != Damage::Empty {
                self.dependencies.follow_up = true;
                self.graph.wake(missing);
            }
        }
    }

    pub(crate) fn needs_follow_up(&self) -> bool {
        self.dependencies.follow_up
    }

    /// Repaint all declared dependents in a single wake. Returns false if
    /// a key was missing from the last frame (e.g. during navigation).
    pub fn invalidate_keys(&self, keys: impl IntoIterator<Item = Key>) -> bool {
        let mut damage = Damage::Empty;
        for key in keys {
            let Some(region) = self.dependencies.current.get(&Dependency::Field(key)) else {
                return false;
            };
            damage.include(*region);
        }
        if damage == Damage::Empty && self.accessible {
            // Clipped controls may still need to publish an updated value.
            damage = Damage::Full;
        }
        self.invalidate_model(damage);
        true
    }
}

impl<A: Copy + PartialEq, P: Copy + PartialEq> WindowRuntime<A, P> {
    /// Match the canvas' actual drawing scale, including scaled-down windows.
    pub fn begin_paint(&mut self, hwnd: HWND, dpi: u32, dirty: RECT) {
        self.begin_paint_regions(hwnd, dpi, dirty.into());
    }

    pub fn begin_paint_regions(&mut self, hwnd: HWND, dpi: u32, dirty: DamageSet) {
        self.attach_window(hwnd);
        self.begin_offscreen_regions(crate::uia::active(hwnd), dpi, dirty);
    }

    /// Apply the DPI and physical clip of D2dCanvas::render_region without a window.
    pub fn begin_offscreen(&mut self, accessible: bool, dpi: u32, dirty: RECT) {
        self.begin_offscreen_regions(accessible, dpi, dirty.into());
    }

    pub fn begin_offscreen_regions(&mut self, accessible: bool, dpi: u32, dirty: DamageSet) {
        let scale = dpi.max(1) as f32 / 96.;
        let stable =
            self.accessible == accessible && self.scale == scale && !self.needs_follow_up();
        if stable && let Some(scene) = &self.frame.scene {
            scene.interactions(self, self.animation != Damage::Empty, dirty);
        }
        let path = self.frame.plan(dirty, stable);
        if path != crate::FramePath::Replay {
            self.begin_pass(accessible);
            self.scale = scale;
        }
        self.frame.begin(dirty, path);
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

    /// Request the projected paint bounds of one control, including shadows.
    pub fn invalidate_node(&self, id: NodeId) {
        self.invalidate_model(self.node_damage(id));
    }

    pub(crate) fn next_frame(&self) -> Damage {
        let mut damage = self
            .frame
            .scene
            .as_ref()
            .map_or(Damage::Empty, |s| s.animation_damage());
        if !self.motion.active {
            return damage;
        }
        damage.include(self.animation);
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
    use crate::{Element, accessibility::Kind, draw::rect_f, layout::Track};
    use std::{cell::Cell, rc::Rc};

    #[test]
    fn reentrant_damage_is_merged_and_delivered_after_the_current_callback() {
        let input = Rc::new(WindowRuntime::<u8>::default());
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
        let mut input = WindowRuntime::<u8>::default();
        let rt = input.reactive().clone();
        let value = rt.signal(0);
        let wake = Rc::new(Cell::new(Damage::Empty));
        rt.set_damage_waker({
            let wake = wake.clone();
            move |rect| wake.set(rect)
        });
        let draw = |input: &mut WindowRuntime<u8>, clip: Option<RECT>| {
            let source = value.clone();
            let mut canvas = crate::draw::D2dCanvas::new().unwrap();
            let mut destination = crate::draw::D2dCanvas::new().unwrap();
            assert!(destination.ensure_size(510, 270));
            let pal = crate::theme::ThemePalette::standard(false, crate::rgb(0x444488));
            let dirty = clip.unwrap_or(RECT {
                left: 0,
                top: 0,
                right: 510,
                bottom: 270,
            });
            input.begin_offscreen(true, 216, dirty);
            assert!(canvas.render_region(
                destination.device_context(),
                (510, 270),
                216,
                Some(pal.window_bg),
                dirty,
                |rt, dw, _, w, h| {
                    crate::Frame::new(crate::Surface { rt, dw, pal: &pal }, input, w, h, 2.25)
                        .show(
                            0.,
                            |_| false,
                            |_| {
                                Element::row(
                                    20.,
                                    [
                                        (
                                            Track::fixed(80.),
                                            Element::interactive(
                                                1,
                                                "Open",
                                                Kind::Button,
                                                |s, r, _, _| {
                                                    s.label("Open", r, 14., s.pal.text_primary)
                                                },
                                            ),
                                        ),
                                        (
                                            Track::fixed(100.),
                                            Element::bound("count", 2, move || {
                                                crate::rendering::tests::Label(
                                                    source.get().to_string(),
                                                )
                                            }),
                                        ),
                                    ],
                                )
                                .at(rect_f(0., 40., 200., 32.))
                                .viewport(
                                    10.,
                                    -30.,
                                    rect_f(10., 0., 200., 100.),
                                )
                            },
                        );
                }
            ));
        };
        draw(&mut input, None);
        let first = input.node_at(0).unwrap();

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
        draw(&mut input, Some(clip));
        assert_eq!(input.focused_node(), Some(first));
        assert_eq!(input.at(25., 21., |_| false).unwrap().action, 1);
        let nodes = input.semantic_nodes(|a| a.to_string(), |_| false, |_| None);
        assert_eq!((nodes.len(), nodes[1].name()), (2, "1"));
        assert_eq!(input.frame_stats().projected, 2);
    }

    #[test]
    fn batches_keep_distant_regions_and_unbounded_effects_win() {
        let mut input = WindowRuntime::<u8>::default();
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
            input.track_damage(&region, input.mapped_damage(rect, 1.5));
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
        input.track_damage(&first, input.mapped_damage(rect_f(10., 10., 10., 10.), 1.5));
        input.pop_viewport();
        a.set(3);
        rt.batch(|| {
            b.set(true);
            a.set(4);
        });
        let updates = log.borrow();
        assert_eq!(updates.len(), 3);
        let other = RECT {
            left: 81,
            top: 21,
            right: 117,
            bottom: 60,
        };
        for (event, a) in updates.iter().zip([
            RECT {
                left: 6,
                top: 6,
                right: 39,
                bottom: 39,
            },
            RECT {
                left: -3,
                top: -9,
                right: 30,
                bottom: 21,
            },
        ]) {
            let damage = event.regions().unwrap();
            assert_eq!(damage.rects().len(), 2);
            assert!(damage.rects().contains(&other));
            assert!(damage.rects().contains(&a));
        }
        assert_eq!(updates[2], Damage::Full);
    }

    #[test]
    fn active_group_and_busy_progress_share_a_frame_without_full_invalidation() {
        let mut input = WindowRuntime::<u8>::default();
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
            input.next_frame().regions().unwrap().bounds(),
            RECT {
                left: -6,
                top: -1,
                right: 168,
                bottom: 56
            }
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
        let mut input = WindowRuntime::<u8>::default();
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
        let mut input = WindowRuntime::<u8>::default();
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
