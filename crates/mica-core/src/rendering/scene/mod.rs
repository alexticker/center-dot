//! Projection cache in declaration order. Keep geometry, input indices and
//! style with each leaf so replay does not depend on a particular container.
mod index;
use super::{Drag, Interaction, Kind, Rect};
use crate::{FramePath, RebuildReason};
use index::BoundsIndex;
use std::{
    any::TypeId,
    cell::{Cell, RefCell},
    rc::Weak,
};

#[derive(Default)]
struct Queue {
    playing: RefCell<Vec<usize>>,
    leaves: RefCell<Vec<usize>>,
    rebuild: Cell<bool>,
}

/// Weak reference to a particular frame. The first write enqueues this
/// leaf, subsequent writes before projection only replace its latest value.
pub(crate) struct Ticket {
    queue: Weak<Queue>,
    index: usize,
    queued: bool,
}
impl Ticket {
    pub(crate) fn enqueue(&mut self) {
        if !self.queued
            && let Some(queue) = self.queue.upgrade()
        {
            queue.leaves.borrow_mut().push(self.index);
            self.queued = true;
        }
    }
    pub(crate) fn acknowledge(&mut self) {
        self.queued = false;
    }
}

pub(crate) type Shared = Rc<RefCell<dyn Record>>;

pub(crate) trait Record {
    fn acknowledge(&mut self) {}
    fn implicit(&self) -> bool {
        false
    }
    fn fits(&self, area: Rect) -> bool;
    fn listen(&mut self, ticket: Ticket);
    fn target(&self) -> (TypeId, Option<Drag>);
    fn describe(&self) -> (String, Kind);
    fn project(&mut self, input: &mut dyn Interaction);
    fn paint(&self, surface: Surface<'_>, area: Rect);
}

use crate::{
    NodeId, Surface, WidgetContext,
    damage::{Damage, DamageSet},
    input::Viewport,
    rendering, style,
    theme::ThemePalette,
};
use std::rc::Rc;
use windows::Win32::Foundation::RECT;

enum Command<A> {
    Control {
        action: A,
        state: Shared,
        target: usize,
    },
    Decoration(Shared),
    Visual(Box<dyn Fn(Surface<'_>, Rect)>),
}

struct Leaf<A> {
    context: crate::Context,
    command: Command<A>,
    area: Rect,
    viewport: Viewport,
    palette: usize,
    bounds: RECT,
}

impl<A: Copy + PartialEq> Leaf<A> {
    fn project<P: Copy + PartialEq>(&self, ui: &mut WidgetContext<'_, A, P>) {
        let Command::Control { action, state, .. } = &self.command else {
            return;
        };
        let mut state = state.borrow_mut();
        let (ty, mode) = state.target();
        let mut input = rendering::project(
            ui.input,
            *action,
            self.area,
            if state.implicit() {
                crate::runtime::Identity::Static(*action, ty)
            } else {
                crate::runtime::Identity::Leaf(ty)
            },
            mode,
            || state.describe(),
        );
        state.project(&mut input);
    }
    fn paint(&self, s: Surface<'_>) {
        match &self.command {
            Command::Control { state, .. } | Command::Decoration(state) => {
                state.borrow().paint(s, self.area)
            }
            Command::Visual(draw) => draw(s, self.area),
        }
    }
    fn replay<P: Copy + PartialEq>(&self, ui: &mut WidgetContext<'_, A, P>, pal: &ThemePalette) {
        let paint = |ui: &mut WidgetContext<'_, A, P>| {
            self.context.run(|| {
                self.paint(Surface {
                    pal,
                    ..ui.surface()
                })
            });
        };
        style::with_text_scale(pal.text_scale, || {
            if let Some(clip) = self.viewport.clip {
                ui.viewport(self.viewport.x, self.viewport.y, clip, paint);
            } else {
                paint(ui);
            }
        });
    }
}

struct Playback {
    context: crate::Context,
    active: Rc<Cell<bool>>,
    bounds: Damage,
    tick: Box<dyn FnMut(std::time::Instant, bool) -> bool>,
}

pub(crate) struct Scene<A> {
    animated: Vec<Playback>,
    live: bool,
    leaves: Vec<Leaf<A>>,
    index: BoundsIndex,
    changes: Rc<Queue>,
    palettes: Vec<ThemePalette>,
    // A one-shot callback cannot be replayed after its borrowed model is
    // released. Only damage intersecting that content needs a fresh view.
    immediate: Vec<RECT>,
    immediate_index: BoundsIndex,
    by_target: Vec<usize>,
    client: (i32, i32),
    motion_enabled: bool,
    focus: Option<NodeId>,
    hover: Option<NodeId>,
    revision: u64,
}

impl<A> Scene<A> {
    pub(crate) fn animation_damage(&self) -> Damage {
        let mut damage = Damage::Empty;
        for &id in self.changes.playing.borrow().iter() {
            damage.include(self.animated[id].bounds);
        }
        damage
    }
    /// Structural subscriptions and explicit model invalidations win over
    /// leaf updates in the same batch, even for disjoint dirty rectangles.
    pub(crate) fn invalidate(&self) {
        self.changes.rebuild.set(true);
    }
    pub(crate) fn invalidator(&self) -> impl Fn() + 'static + use<A> {
        let queue = Rc::downgrade(&self.changes);
        move || {
            if let Some(queue) = queue.upgrade() {
                queue.rebuild.set(true)
            }
        }
    }
    pub(crate) fn path(&self, dirty: DamageSet, stable: bool) -> FramePath {
        if self.changes.playing.borrow().is_empty() && self.changes.leaves.borrow().is_empty() {
            return FramePath::Declare;
        }
        if !stable {
            return FramePath::Rebuild(RebuildReason::Environment);
        }
        if self.changes.rebuild.get() {
            return FramePath::Rebuild(RebuildReason::Structure);
        }
        let b = dirty.bounds();
        if dirty.rects().len() == 1
            && b.left <= 0
            && b.top <= 0
            && b.right >= self.client.0
            && b.bottom >= self.client.1
        {
            return FramePath::Rebuild(RebuildReason::FullDamage);
        }
        if self
            .immediate_index
            .query(&self.immediate, &dirty, |block| {
                block.iter().any(|&r| Damage::Area(r).intersects(dirty))
            })
        {
            return FramePath::Rebuild(RebuildReason::ImmediatePaint);
        }
        FramePath::Replay
    }
}

impl<A: Copy + PartialEq> Scene<A> {
    /// A hover change touches at most two projections. An animation can
    /// share this fast path only when every track belongs to a recorded leaf.
    pub(crate) fn interactions<P: Copy + PartialEq>(
        &self,
        input: &crate::WindowRuntime<A, P>,
        custom_motion: bool,
        dirty: DamageSet,
    ) {
        let mut queue = self.changes.leaves.borrow_mut();
        let mut enqueue = |id: Option<NodeId>| match id
            .and_then(|id| input.index_of(id))
            .and_then(|i| self.by_target.get(i))
        {
            Some(&i) if i != usize::MAX => queue.push(i),
            _ => self.invalidate(),
        };
        let hover = input.hovered_node();
        if hover != self.hover {
            for id in [self.hover, hover].into_iter().flatten() {
                enqueue(Some(id));
            }
        }
        if input.motion.active {
            let mut tracked = false;
            input.motion.visit_active(|node| {
                tracked = true;
                if node.is_none_or(|id| covers_visible(dirty, input.node_damage(id), self.client)) {
                    enqueue(node);
                }
            });
            if custom_motion || !tracked {
                self.invalidate();
            }
        }
    }
    pub(crate) fn new<P: Copy + PartialEq>(ui: &WidgetContext<'_, A, P>) -> Self {
        Self {
            animated: Vec::new(),
            live: false,
            leaves: Vec::new(),
            index: BoundsIndex::default(),
            changes: Rc::default(),
            palettes: vec![*ui.pal],
            immediate: Vec::new(),
            immediate_index: BoundsIndex::default(),
            by_target: Vec::new(),
            client: ui.input.frame.client_pixels.unwrap(),
            motion_enabled: ui.input.motion.enabled,
            focus: None,
            hover: None,
            revision: crate::draw::text_revision(),
        }
    }
    pub(crate) fn commit<P: Copy + PartialEq>(ui: &mut WidgetContext<'_, A, P>) {
        let Some(mut scene) = ui.input.frame.scene.take() else {
            return;
        };
        if (!scene.live && scene.animated.is_empty())
            || ui.input.top_layer().is_some()
            || ui.input.inspector_enabled()
        {
            return;
        }
        scene.index.build(&scene.leaves, |leaf| leaf.bounds);
        scene.immediate_index.build(&scene.immediate, |r| *r);
        ui.input.frame.stats.cached_commands = scene.leaves.len();
        scene.focus = ui.input.focused_node();
        scene.hover = ui.input.hovered_node();
        ui.input.frame.scene = Some(scene);
    }
}

impl<A, P> crate::WindowRuntime<A, P> {
    /// Mark a one-shot visual, e.g. a scrollbar drawn over retained children.
    pub fn immediate_paint(&mut self, area: Rect) {
        let damage = self.project_area(area);
        self.mark_immediate(damage);
    }
    pub(crate) fn mark_immediate(&mut self, damage: Damage) {
        if let Some(scene) = &mut self.frame.scene {
            // A damage set may merge gaps or collapse on overflow. A borrowed
            // painter must only block replay where it can actually draw.
            match damage {
                Damage::Empty => {}
                Damage::Area(r) => scene.immediate.push(r),
                Damage::Areas(set) => scene.immediate.extend_from_slice(set.rects()),
                Damage::Full => scene.invalidate(),
            }
        }
    }
}

impl<A: Copy + PartialEq, P: Copy + PartialEq> WidgetContext<'_, A, P> {
    /// Record a visual in the same paint order and viewport as controls.
    /// Capture immutable drawing parameters, never the model or window.
    pub fn retained_paint(&mut self, area: Rect, draw: impl Fn(Surface<'_>, Rect) + 'static) {
        let damage = self.input.project_area(area);
        record_visual(self, area, damage, draw);
    }
}

pub(crate) fn record_visual<A: Copy + PartialEq, P: Copy + PartialEq>(
    ui: &mut WidgetContext<'_, A, P>,
    area: Rect,
    damage: Damage,
    draw: impl Fn(Surface<'_>, Rect) + 'static,
) {
    if ui.input.frame.scene.is_some() {
        record_command(ui, area, damage, Command::Visual(Box::new(draw)));
    } else if ui
        .input
        .frame
        .paint_clip
        .is_none_or(|clip| damage.intersects(clip))
    {
        draw(ui.surface(), area);
    }
}

/// A track owns its frame callback. The notifier only keeps a weak reference
/// to this scene. Idle tracks incur no per-frame scan or wakeup.
pub(crate) fn animate<A: Copy + PartialEq, P: Copy + PartialEq>(
    ui: &mut WidgetContext<'_, A, P>,
    area: Rect,
    bounds: Damage,
    running: bool,
    tick: impl FnMut(std::time::Instant, bool) -> bool + 'static,
) -> Box<dyn Fn()> {
    let mut slot = None;
    if let Some(scene) = &mut ui.input.frame.scene {
        let index = scene.animated.len();
        let active = Rc::new(Cell::new(running));
        if running {
            scene.changes.playing.borrow_mut().push(index);
        }
        slot = Some((Rc::downgrade(&scene.changes), index, active.clone()));
        scene.animated.push(Playback {
            context: crate::Context::current(),
            active,
            bounds,
            tick: Box::new(tick),
        });
    } else if running {
        ui.input.animate_region(area);
    }
    Box::new(move || {
        if let Some((queue, index, active)) = &slot
            && !active.replace(true)
            && let Some(queue) = queue.upgrade()
        {
            queue.playing.borrow_mut().push(*index);
        }
    })
}

pub(crate) fn record_decoration<A: Copy + PartialEq, P: Copy + PartialEq>(
    ui: &mut WidgetContext<'_, A, P>,
    area: Rect,
    state: Shared,
    damage: Damage,
) {
    record_command(ui, area, damage, Command::Decoration(state));
}

pub(crate) fn record<A: Copy + PartialEq, P: Copy + PartialEq>(
    ui: &mut WidgetContext<'_, A, P>,
    action: A,
    area: Rect,
    state: Shared,
    damage: Damage,
) {
    let target = ui.input.cursor();
    record_command(
        ui,
        area,
        damage,
        Command::Control {
            action,
            state,
            target,
        },
    );
}

fn record_command<A: Copy + PartialEq, P: Copy + PartialEq>(
    ui: &mut WidgetContext<'_, A, P>,
    area: Rect,
    damage: Damage,
    command: Command<A>,
) {
    let viewport = ui.input.viewport();
    let bounds = match damage {
        Damage::Area(r) => r,
        Damage::Empty => RECT::default(),
        _ => {
            ui.input.mark_immediate(Damage::Full);
            RECT::default()
        }
    };
    let mut leaf = Leaf {
        context: crate::Context::current(),
        command,
        area,
        viewport,
        palette: 0,
        bounds,
    };
    leaf.project(ui);
    if ui
        .input
        .frame
        .paint_clip
        .is_none_or(|clip| damage.intersects(clip))
    {
        leaf.paint(ui.surface());
    }
    if let Some(scene) = &mut ui.input.frame.scene {
        // Most leaves share the last palette. Check a short tail for
        // alternating local styles without a linear scan of unique styles.
        let len = scene.palettes.len();
        leaf.palette = scene
            .palettes
            .iter()
            .rev()
            .take(4)
            .position(|p| p == ui.pal)
            .map(|distance| len - 1 - distance)
            .unwrap_or_else(|| {
                scene.palettes.push(*ui.pal);
                len
            });
        if let Command::Control { target, .. } = &leaf.command {
            scene.by_target.resize(*target + 1, usize::MAX);
            scene.by_target[*target] = scene.leaves.len();
        }
        if let Command::Control { state, .. } | Command::Decoration(state) = &leaf.command {
            scene.live = true;
            state.borrow_mut().listen(Ticket {
                queue: Rc::downgrade(&scene.changes),
                index: scene.leaves.len(),
                queued: false,
            });
        }
        scene.leaves.push(leaf);
    }
}

// Don't advance a track on a partial overlap from an unrelated update. Its
// final sample could otherwise be painted on just one side of the visual.
fn covers_visible(dirty: DamageSet, bounds: Damage, client: (i32, i32)) -> bool {
    bounds.regions().is_some_and(|areas| {
        areas
            .clipped(client)
            .rects()
            .iter()
            .all(|&r| dirty.covers(r))
    })
}

pub(crate) fn update<A: Copy + PartialEq, P: Copy + PartialEq>(
    ui: &mut WidgetContext<'_, A, P>,
    fixed: fn(A) -> bool,
    scroll: f32,
) -> bool {
    if ui.input.frame.stats.path != FramePath::Replay {
        return false;
    }
    let Some(mut scene) = ui.input.frame.scene.take() else {
        return false;
    };
    let dirty = ui.input.frame.paint_clip.unwrap();
    let reason = if scene.client
        != (
            (ui.width * ui.scale).round() as i32,
            (ui.height * ui.scale).round() as i32,
        )
        || scene.motion_enabled != ui.input.motion.enabled
        || !ui.input.scroll_unchanged(scroll)
        || scene.palettes[0] != *ui.pal
        || scene.revision != crate::draw::text_revision()
    {
        Some(RebuildReason::Environment)
    } else if ui.input.focused_node() != scene.focus
        || ui.input.captured()
        || ui.input.top_layer().is_some()
        || ui.input.inspector_enabled()
    {
        Some(RebuildReason::Interaction)
    } else {
        None
    };
    if let Some(reason) = reason {
        ui.input.reset_projection();
        ui.input.frame.stats.path = FramePath::Rebuild(reason);
        return false;
    }
    let now = ui.input.frame.clock.unwrap_or_else(std::time::Instant::now);
    ui.input.motion.start_patch(now);
    scene.changes.playing.borrow_mut().retain(|&index| {
        let track = &mut scene.animated[index];
        if !covers_visible(dirty, track.bounds, scene.client) {
            return true;
        }
        let active = track
            .context
            .run(|| (track.tick)(now, ui.input.motion.enabled));
        track.active.set(active);
        active
    });
    let mut changed = scene
        .changes
        .leaves
        .replace(std::mem::take(&mut ui.input.frame.changed));
    changed.sort_unstable();
    changed.dedup();
    scene.hover = ui.input.hovered_node();
    changed.retain_mut(|index| {
        let leaf = &scene.leaves[*index];
        if let Command::Decoration(state) = &leaf.command {
            state.borrow_mut().acknowledge();
            return false;
        }
        let Command::Control { target, .. } = leaf.command else {
            unreachable!("only retained controls enqueue changes")
        };
        ui.input.frame.patch_target = Some(target);
        leaf.context.run(|| {
            style::with_text_scale(scene.palettes[leaf.palette].text_scale, || leaf.project(ui))
        });
        ui.input.frame.patch_target = None;
        *index = target;
        true
    });
    ui.input.motion.finish_patch();
    ui.input.frame.changed = changed;
    scene.index.query(&scene.leaves, &dirty, |block| {
        for leaf in block {
            if Damage::Area(leaf.bounds).intersects(dirty) {
                ui.input.frame.stats.visited += 1;
                leaf.replay(ui, &scene.palettes[leaf.palette]);
                ui.input.frame.stats.painted += 1;
            }
        }
        false
    });
    ui.input.frame.stats.cached_commands = scene.leaves.len();
    ui.input.frame.scene = Some(scene);
    ui.focus_ring(fixed);
    true
}
