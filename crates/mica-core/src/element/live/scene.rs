//! Projection cache in declaration order. Keep geometry, input indices and
//! style with each leaf so replay does not depend on a particular container.
use super::{Queue, Rect, Shared};
use crate::{
    NodeId, Surface, Ui,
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
    Visual(Box<dyn Fn(Surface<'_>, Rect)>),
}

struct Leaf<A> {
    command: Command<A>,
    area: Rect,
    viewport: Viewport,
    palette: usize,
    bounds: RECT,
}

impl<A: Copy + PartialEq> Leaf<A> {
    fn project<P: Copy + PartialEq>(&self, ui: &mut Ui<'_, A, P>) {
        let Command::Control { action, state, .. } = &self.command else {
            return;
        };
        let mut state = state.borrow_mut();
        let (ty, mode) = state.target();
        let mut input =
            rendering::project(ui.input, *action, self.area, ty, mode, || state.describe());
        state.project(&mut input);
    }
    fn paint(&self, s: Surface<'_>) {
        match &self.command {
            Command::Control { state, .. } => state.borrow().paint(s, self.area),
            Command::Visual(draw) => draw(s, self.area),
        }
    }
    fn replay<P: Copy + PartialEq>(&self, ui: &mut Ui<'_, A, P>, pal: &ThemePalette) {
        let paint = |ui: &mut Ui<'_, A, P>| {
            self.paint(Surface {
                pal,
                ..ui.surface()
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

// Balanced bounds over consecutive paint commands. Unlike a y-sorted list,
// this also handles horizontal layouts and overlapping or reordered slots.
// A block is small enough to scan and keeps the index below 8 bytes per leaf.
const BLOCK: usize = 8;
#[derive(Default)]
struct BoundsIndex(Vec<RECT>);
impl BoundsIndex {
    fn build<A>(&mut self, leaves: &[Leaf<A>]) {
        let base = leaves.len().div_ceil(BLOCK).next_power_of_two();
        self.0.resize(2 * base, RECT::default());
        for (slot, block) in self.0[base..].iter_mut().zip(leaves.chunks(BLOCK)) {
            *slot = block.iter().fold(RECT::default(), |r, leaf| {
                crate::damage::union(r, leaf.bounds)
            });
        }
        for i in (1..base).rev() {
            self.0[i] = crate::damage::union(self.0[i * 2], self.0[i * 2 + 1]);
        }
    }
    fn visit(&self, i: usize, clip: &DamageSet, visit: &mut impl FnMut(usize)) {
        let area = self.0[i];
        if area.left >= area.right
            || area.top >= area.bottom
            || !Damage::Area(area).intersects(*clip)
        {
            return;
        }
        let base = self.0.len() / 2;
        if i >= base {
            visit((i - base) * BLOCK);
        } else {
            self.visit(i * 2, clip, visit);
            self.visit(i * 2 + 1, clip, visit);
        }
    }
}

pub(crate) struct Scene<A> {
    leaves: Vec<Leaf<A>>,
    index: BoundsIndex,
    changes: Rc<Queue>,
    palettes: Vec<ThemePalette>,
    // A one-shot callback cannot be replayed after its borrowed model is
    // released. Only damage intersecting that content needs a fresh view.
    opaque: Damage,
    client: (i32, i32),
    focus: Option<NodeId>,
    hover: Option<NodeId>,
    revision: u64,
}

impl<A> Scene<A> {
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
    pub(crate) fn pending(&self, dirty: DamageSet) -> bool {
        let b = dirty.bounds();
        !self.changes.rebuild.get()
            && !self.changes.leaves.borrow().is_empty()
            && !self.opaque.intersects(dirty)
            && (b.left > 0
                || b.top > 0
                || b.right < self.client.0
                || b.bottom < self.client.1
                || dirty.rects().len() > 1)
    }
}

impl<A: Copy + PartialEq> Scene<A> {
    pub(crate) fn new<P: Copy + PartialEq>(ui: &Ui<'_, A, P>) -> Self {
        Self {
            leaves: Vec::new(),
            index: BoundsIndex::default(),
            changes: Rc::default(),
            palettes: vec![*ui.pal],
            opaque: Damage::Empty,
            client: ui.input.client_pixels.unwrap(),
            focus: None,
            hover: None,
            revision: crate::draw::text_revision(),
        }
    }
    pub(crate) fn commit<P: Copy + PartialEq>(ui: &mut Ui<'_, A, P>) {
        let Some(mut scene) = ui.input.scene.take() else {
            return;
        };
        if scene.leaves.is_empty() || ui.input.top_layer().is_some() || ui.input.inspector_enabled()
        {
            return;
        }
        scene.index.build(&scene.leaves);
        scene.focus = ui.input.focused_node();
        scene.hover = ui.input.hovered_node();
        ui.input.scene = Some(scene);
    }
}

impl<A, P> crate::Input<A, P> {
    /// Mark a one-shot visual, e.g. a scrollbar drawn over retained children.
    pub fn immediate_paint(&mut self, area: Rect) {
        let damage = self.project_area(area);
        self.mark_immediate(damage);
    }
    pub(crate) fn mark_immediate(&mut self, damage: Damage) {
        if let Some(scene) = &mut self.scene {
            scene.opaque.include(damage);
        }
    }
}

impl<A: Copy + PartialEq, P: Copy + PartialEq> Ui<'_, A, P> {
    /// Record a visual in the same paint order and viewport as controls.
    /// Capture immutable drawing parameters, never the model or window.
    pub fn retained_paint(&mut self, area: Rect, draw: impl Fn(Surface<'_>, Rect) + 'static) {
        let damage = self.input.project_area(area);
        record_command(self, area, damage, Command::Visual(Box::new(draw)));
    }
}

pub(super) fn record<A: Copy + PartialEq, P: Copy + PartialEq>(
    ui: &mut Ui<'_, A, P>,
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
    ui: &mut Ui<'_, A, P>,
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
        command,
        area,
        viewport,
        palette: 0,
        bounds,
    };
    leaf.project(ui);
    if ui
        .input
        .paint_clip
        .is_none_or(|clip| damage.intersects(clip))
    {
        leaf.paint(ui.surface());
    }
    if let Some(scene) = &mut ui.input.scene {
        if scene.palettes.last() != Some(ui.pal) {
            scene.palettes.push(*ui.pal);
        }
        leaf.palette = scene.palettes.len() - 1;
        if let Command::Control { state, .. } = &leaf.command {
            state
                .borrow_mut()
                .listen(Rc::downgrade(&scene.changes), scene.leaves.len());
        }
        scene.leaves.push(leaf);
    }
}

pub(crate) fn update<A: Copy + PartialEq, P: Copy + PartialEq>(
    ui: &mut Ui<'_, A, P>,
    fixed: fn(A) -> bool,
    scroll: f32,
) -> bool {
    if ui.input.changed.is_none() {
        return false;
    }
    let Some(scene) = ui.input.scene.take() else {
        return false;
    };
    let dirty = ui.input.paint_clip.unwrap();
    if scene.client
        != (
            (ui.width * ui.scale).round() as i32,
            (ui.height * ui.scale).round() as i32,
        )
        || ui.input.focused_node() != scene.focus
        || ui.input.hovered_node() != scene.hover
        || !ui.input.scroll_unchanged(scroll)
        || ui.input.motion.active
        || ui.input.captured()
        || ui.input.top_layer().is_some()
        || ui.input.inspector_enabled()
        || scene.palettes[0] != *ui.pal
        || scene.revision != crate::draw::text_revision()
    {
        ui.input.reset_projection();
        return false;
    }
    if ui.input.motion.enabled {
        ui.input
            .motion
            .start_patch(ui.input.clock.unwrap_or_else(std::time::Instant::now));
    }
    let mut changed = scene.changes.leaves.take();
    changed.sort_unstable();
    for index in &mut changed {
        let leaf = &scene.leaves[*index];
        let Command::Control { target, .. } = leaf.command else {
            unreachable!("only bound controls enqueue changes")
        };
        ui.input.patch_target = Some(target);
        style::with_text_scale(scene.palettes[leaf.palette].text_scale, || leaf.project(ui));
        ui.input.patch_target = None;
        *index = target;
    }
    ui.input.changed = Some(changed);
    scene.index.visit(1, &dirty, &mut |start| {
        for leaf in scene.leaves[start..].iter().take(BLOCK) {
            if Damage::Area(leaf.bounds).intersects(dirty) {
                ui.input.stats.visited += 1;
                leaf.replay(ui, &scene.palettes[leaf.palette]);
                ui.input.stats.painted += 1;
            }
        }
    });
    ui.input.scene = Some(scene);
    ui.focus_ring(fixed);
    true
}
