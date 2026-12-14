//! Mounted components declare layout and controls once. A scene caches the
//! layout plan and the ordered commands. [View::keyed_column] and
//! [View::keyed_row] reconcile an ordered sequence of model IDs at prepare time.
//! Structural changes repack the scene and lay it out again. They invalidate
//! the collection slot or its enclosing measured layout. Bound state changes
//! patch just their own command. Replay uses the host controls
//! for input, accessibility, theme and hover/press feedback on every frame.
//!
//! ```
//! use fluent_ui::{draw::rect_f, layout::Track, rendering::View, Ui};
//! fn toolbar(ui: &mut Ui<'_, u8, u8>) {
//!     let area = rect_f(ui.left, 0., 216., 32.);
//!     ui.mount("toolbar", area, || View::row(8., [
//!         (Track::fixed(104.), View::button("Add", 1).accent()),
//!         (Track::fixed(104.), View::button("Reset", 2)),
//!     ]));
//! }
//! ```

mod geometry;
mod plan;
mod projection;
#[cfg(test)]
mod tests;
mod view;
use plan::{Pending, Plan, Reflow};
pub use view::View;

use crate::{
    Key, Ui, WindowRuntime,
    layout::{Constraints, Size},
    reactive::{Runtime, Scope},
};
use std::rc::Rc;
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F as Rect;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Button,
    DisabledButton,
    Hyperlink,
    CheckBox(Option<bool>),
    Radio(bool),
    Toggle(bool, &'static str, &'static str),
    /// Inclusive minimum, maximum and current value.
    Slider(i32, i32, i32),
    /// A read-only percentage in the range 0–100.
    Progress(i32),
    ProgressRing(i32),
    Text,
    Divider,
}

impl Kind {
    fn with_enabled(self, enabled: bool) -> Self {
        assert!(
            matches!(self, Self::Button | Self::DisabledButton),
            "enabled requires a button"
        );
        if enabled {
            Self::Button
        } else {
            Self::DisabledButton
        }
    }
}

/// A reference to an existing control and its resolved properties in DIPs.
#[derive(Clone, Debug)]
pub struct Command<A> {
    pub kind: Kind,
    pub area: Rect,
    pub action: Option<A>,
    pub label: String,
    pub accent: bool,
    pub secondary: bool,
    pub size: f32,
    pub description: Option<String>,
}

impl<A> Command<A> {
    pub fn accessible_name(&self) -> String {
        match &self.description {
            Some(name) => format!("{name}: {}", self.label),
            None => self.label.clone(),
        }
    }
}

#[derive(Default)]
struct Patch {
    label: Option<String>,
    kind: Option<Kind>,
}

impl Patch {
    fn apply<A>(self, command: &mut Command<A>) -> bool {
        let mut changed = false;
        if let Some(label) = self.label
            && label != command.label
        {
            command.label = label;
            changed = true;
        }
        if let Some(kind) = self.kind
            && kind != command.kind
        {
            command.kind = kind;
            changed = true;
        }
        changed
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stats {
    /// Number of layout passes, including the initial one.
    pub layouts: usize,
    /// Changed commands, counting simultaneous label and state updates once.
    pub updates: usize,
}

/// A retained component with windowless measurement. Content tracks and
/// wrapping containers reflow when a label changes. Fixed tracks and ordinary
/// state bindings reuse the existing geometry.
pub struct Scene<A> {
    plan: Plan<A>,
    commands: Vec<Command<A>>,
    pending: Rc<Pending>,
    area: Option<Rect>,
    measured: Option<(Constraints, Size)>,
    externally_sized: bool,
    text_revision: u64,
    stats: Stats,
}

impl<A> Scene<A> {
    pub fn new(runtime: &Runtime, root: View<A>) -> Self {
        let pending = Rc::new(Pending::default());
        let mut commands = Vec::with_capacity(root.slots.len());
        let plan = Plan::mount(runtime.scope(), root, &pending, &mut commands);
        pending.structure.set(true);
        Self {
            plan,
            commands,
            pending,
            area: None,
            measured: None,
            externally_sized: false,
            text_revision: crate::draw::text_revision(),
            stats: Stats::default(),
        }
    }

    /// The last prepared commands, without flushing pending bindings.
    pub fn commands(&self) -> &[Command<A>] {
        &self.commands
    }

    pub fn stats(&self) -> Stats {
        self.stats
    }

    /// True before the first layout or when a binding has pending changes.
    pub fn is_dirty(&self) -> bool {
        self.area.is_none() || self.pending.dirty()
    }

    fn sync(&mut self) {
        let changed = self.pending.structure.replace(false)
            && self.plan.reconcile(&self.pending, &mut self.commands);
        if changed {
            let mut old: Vec<_> = self.commands.drain(..).map(Some).collect();
            self.plan.pack(&mut old, &mut self.commands);
        }
        let (updates, text) = self.pending.flush(&mut self.commands);
        self.stats.updates += updates;
        let revision = crate::draw::text_revision();
        if changed || text || self.text_revision != revision {
            self.text_revision = revision;
            self.measured = None;
            if changed || self.plan.intrinsic {
                self.area = None;
            }
        }
    }

    /// Resolve content and wrapping without painting or changing the last
    /// arranged bounds. A parent using this size may move other controls, so
    /// future text and structure changes request a full host repaint.
    pub fn measure(&mut self, limits: Constraints) -> Size {
        self.sync();
        self.externally_sized = true;
        if let Some((previous, size)) = self.measured
            && previous == limits
        {
            return size;
        }
        let size = self.plan.measure(limits, &self.commands);
        self.measured = Some((limits, size));
        size
    }

    /// Apply property changes before measuring the layout. Moving, resizing
    /// and structural changes also invalidate the last arrangement.
    pub fn prepare(&mut self, area: Rect) -> &[Command<A>] {
        self.sync();
        if self.area != Some(area) {
            self.plan.layout(area, &mut self.commands);
            self.area = Some(area);
            self.stats.layouts += 1;
        }
        &self.commands
    }
}

impl<A: Copy + PartialEq> Scene<A> {
    pub fn paint<P: Copy + PartialEq>(&mut self, ui: &mut Ui<'_, A, P>, area: Rect) {
        let surface = ui.surface();
        self.replay(ui.input, area, Some(ui.scale), |cmd, state| {
            state.paint(surface, cmd)
        });
    }

    /// The native and headless hosts share the full projection. Only painting
    /// can be skipped outside the host's damage region.
    pub(crate) fn replay<P: Copy + PartialEq>(
        &mut self,
        input: &mut WindowRuntime<A, P>,
        area: Rect,
        native_scale: Option<f32>,
        mut paint: impl FnMut(&Command<A>, projection::Projection),
    ) {
        self.prepare(area);
        let reflow = if self.externally_sized {
            Reflow::External
        } else if self.plan.intrinsic {
            Reflow::Container(area)
        } else {
            Reflow::Fixed
        };
        self.plan
            .replay(input, &self.commands, native_scale, reflow, &mut paint);
    }
}

impl<A: Copy + PartialEq + 'static, P: Copy + PartialEq> Ui<'_, A, P> {
    /// Build once per parent and key. Capture signals in bindings for changing
    /// values. Changing the key replaces the component and drops its scope.
    pub fn mount(
        &mut self,
        key: impl Into<Key>,
        area: Rect,
        build: impl FnOnce() -> View<A>,
    ) -> Stats {
        self.retained(
            key,
            |scope| Scene::new(scope.runtime(), build()),
            |ui, scene| {
                scene.paint(ui, area);
                scene.stats()
            },
        )
    }
}
