//! Fine-grained bound rows. The column owns only values and paint records.
//! The scopes live in the regular keyed node arena and retire with their rows.
use super::{Content, Element, Rect};
use crate::{
    Key, Ui,
    damage::{Damage, DamageSet, PaintRegion},
    layout::{Constraints, Size, Stack},
    rendering::{Command, Kind, projection::Projection},
};
use std::{
    cell::{Cell, RefCell},
    rc::{Rc, Weak},
};

type Value = (String, Kind);
type Queue = RefCell<Vec<usize>>;
pub(super) struct Binding<A> {
    key: Key,
    action: A,
    accent: bool,
    intrinsic_width: Cell<bool>,
    read: RefCell<Box<dyn FnMut() -> Value>>,
}
impl<A: Copy> Binding<A> {
    fn command(&self, (label, kind): Value) -> Command<A> {
        Command {
            kind,
            label,
            area: Rect::default(),
            action: Some(self.action),
            accent: self.accent,
            secondary: false,
            size: 14.,
            description: None,
        }
    }
    pub(super) fn measure(&self, c: Constraints) -> Size {
        if c.max_size().width > c.min_size().width {
            self.intrinsic_width.set(true);
        }
        self.command((self.read.borrow_mut())()).measure(c)
    }
}

impl<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a> Element<'a, A, P> {
    fn live(
        key: impl Into<Key>,
        action: A,
        accent: bool,
        read: impl FnMut() -> Value + 'static,
    ) -> Self {
        crate::diagnostics::build();
        Self {
            content: Content::Live(Box::new(Binding {
                key: key.into(),
                action,
                accent,
                intrinsic_width: Cell::new(false),
                read: RefCell::new(Box::new(read)),
            })),
            key: None,
            slot: None,
            measure: None,
            trace: Default::default(),
        }
    }
    /// Subscribe a button to its label. A new declaration replaces its dependencies.
    pub fn button_text(
        key: impl Into<Key>,
        action: A,
        accent: bool,
        mut read: impl FnMut() -> String + 'static,
    ) -> Self {
        Self::live(key, action, accent, move || (read(), Kind::Button))
    }
    /// Intrinsically measured text with an accessibility action.
    pub fn text_value(
        key: impl Into<Key>,
        action: A,
        mut read: impl FnMut() -> String + 'static,
    ) -> Self {
        Self::live(key, action, false, move || (read(), Kind::Text))
    }
    pub fn slider_value(
        key: impl Into<Key>,
        action: A,
        name: impl Into<String>,
        (lo, hi): (i32, i32),
        mut read: impl FnMut() -> i32 + 'static,
    ) -> Self {
        let name = name.into();
        Self::live(key, action, false, move || {
            (name.clone(), Kind::Slider(lo, hi, read().clamp(lo, hi)))
        })
    }
    pub fn progress_value(
        key: impl Into<Key>,
        action: A,
        name: impl Into<String>,
        ring: bool,
        mut read: impl FnMut() -> i32 + 'static,
    ) -> Self {
        let name = name.into();
        Self::live(key, action, false, move || {
            let v = read().clamp(0, 100);
            (
                name.clone(),
                if ring {
                    Kind::ProgressRing(v)
                } else {
                    Kind::Progress(v)
                },
            )
        })
    }
    pub fn button_enabled(
        key: impl Into<Key>,
        action: A,
        name: impl Into<String>,
        mut read: impl FnMut() -> bool + 'static,
    ) -> Self {
        let name = name.into();
        Self::live(key, action, false, move || {
            (
                name.clone(),
                if read() {
                    Kind::Button
                } else {
                    Kind::DisabledButton
                },
            )
        })
    }
    pub fn toggle_value(
        key: impl Into<Key>,
        action: A,
        name: impl Into<String>,
        labels: crate::ToggleLabels<'static>,
        mut read: impl FnMut() -> bool + 'static,
    ) -> Self {
        let name = name.into();
        Self::live(key, action, false, move || {
            (name.clone(), Kind::Toggle(read(), labels.on, labels.off))
        })
    }
    pub fn check_state(
        key: impl Into<Key>,
        action: A,
        name: impl Into<String>,
        mut read: impl FnMut() -> Option<bool> + 'static,
    ) -> Self {
        let name = name.into();
        Self::live(key, action, false, move || {
            (name.clone(), Kind::CheckBox(read()))
        })
    }
}

pub(super) fn measure<A: Copy>(rows: &[Binding<A>], gap: f32, limits: Constraints) -> Size {
    let mut stack = Stack::new(0., gap);
    let mut width = 0f32;
    for row in rows {
        let size = row.measure(Constraints::new(
            Size::default(),
            Size::new(limits.max_size().width, f32::INFINITY),
        ));
        stack.push(size.height);
        width = width.max(size.width);
    }
    limits.constrain(Size::new(width, stack.bottom()))
}

#[derive(Default)]
struct Subscription {
    value: Option<Value>,
    region: PaintRegion,
    sink: Option<(Weak<Queue>, usize)>,
    queued: bool,
    paragraph: Option<(f32, f32, f32)>,
    button_width: Option<(f32, f32)>,
}
impl Subscription {
    fn assign(&mut self, value: Value) {
        if let Some((width, height, scale)) = self.paragraph {
            let next = crate::style::with_text_scale(scale, || {
                crate::draw::text_size(&value.0, 14., width).height
            });
            if next != height {
                self.region.set(Damage::Full);
            }
        }
        if let Some((width, scale)) = self.button_width {
            let next = crate::style::with_text_scale(scale, || button_width(&value.0));
            if next != width {
                self.region.set(Damage::Full);
            }
        }
        if !self.queued
            && let Some((queue, i)) = &self.sink
            && let Some(queue) = queue.upgrade()
        {
            queue.borrow_mut().push(*i);
            self.queued = true;
        }
        self.value = Some(value);
    }
}
fn button_width(label: &str) -> f32 {
    (crate::draw::label_width(label, 14., crate::draw::WEIGHT_NORMAL) + 24.).max(64.)
}
struct Row<A> {
    command: Command<A>,
    value: Rc<RefCell<Subscription>>,
    projection: Projection,
}

pub(crate) struct Column<A> {
    rows: Vec<Row<A>>,
    changes: Rc<Queue>,
    client: (i32, i32),
    focus: Option<crate::NodeId>,
    hover: Option<crate::NodeId>,
    revision: u64,
}
impl<A> Column<A> {
    pub(crate) fn pending(&self, dirty: DamageSet) -> bool {
        let b = dirty.bounds();
        !self.changes.borrow().is_empty()
            && (b.left > 0
                || b.top > 0
                || b.right < self.client.0
                || b.bottom < self.client.1
                || dirty.rects().len() > 1)
    }
}

pub(super) fn present<A: Copy + PartialEq, P: Copy + PartialEq>(
    ui: &mut Ui<'_, A, P>,
    area: Rect,
    items: Vec<Binding<A>>,
    gap: f32,
    root: bool,
    stacked: bool,
) {
    let mut stack = Stack::new(area.top, gap);
    let width = (area.right - area.left).max(0.);
    let count = items.len();
    let mut rows = Vec::new();
    let queue = Rc::new(Queue::default());
    for (i, item) in items.into_iter().enumerate() {
        let key = item.key;
        let cmd = item.command((String::new(), Kind::Text));
        let intrinsic_width = item.intrinsic_width.get();
        let read = item.read.into_inner();
        ui.subscribe(
            key,
            |scope| {
                let value = Rc::new(RefCell::new(Subscription::default()));
                let writer = value.clone();
                let effect = scope.bind(read, move |v| writer.borrow_mut().assign(v));
                effect.in_region(value.borrow().region.clone());
                (effect, value)
            },
            |ui, state| {
                let mut cmd = cmd;
                let mut sub = state.borrow_mut();
                (cmd.label, cmd.kind) = sub.value.clone().expect("synchronous initial binding");
                let height = if stacked {
                    crate::diagnostics::measure();
                    cmd.measure(Constraints::for_width(width)).height
                } else {
                    area.bottom - area.top
                };
                let y = stack.push(height);
                cmd.area = crate::draw::rect_f(area.left, y, width, height);
                // A nested intrinsic track may grow horizontally or vertically.
                if !root && cmd.kind == Kind::Text {
                    sub.region.set(Damage::Full);
                } else {
                    ui.input.track_region(&sub.region, cmd.area, ui.scale);
                    if intrinsic_width && matches!(cmd.kind, Kind::Button | Kind::DisabledButton) {
                        sub.button_width =
                            Some((button_width(&cmd.label), crate::style::text_scale()));
                    }
                    if cmd.kind == Kind::Text {
                        sub.paragraph = Some((width, height, crate::style::text_scale()));
                    }
                }
                sub.sink = root.then(|| (Rc::downgrade(&queue), i));
                drop(sub);
                if let Some(projection) = cmd.project(ui.input) {
                    if ui.input.needs_paint(cmd.area) {
                        projection.paint(ui.surface(), &cmd);
                        ui.input.stats.painted += 1;
                    }
                    if root {
                        rows.push(Row {
                            command: cmd,
                            value: state,
                            projection,
                        });
                    }
                }
            },
        );
    }
    ui.input.stats.arranged += 1;
    ui.input.stats.visited += count;
    if root && rows.len() == count && ui.input.cursor() == count {
        ui.input.column = Some(Column {
            rows,
            changes: queue,
            client: (
                (ui.width * ui.scale).round() as i32,
                (ui.height * ui.scale).round() as i32,
            ),
            focus: ui.input.focused_node(),
            hover: ui.input.hovered_node(),
            revision: crate::draw::text_revision(),
        });
    }
}

/// Handle a property-only frame without calling Tree::begin, scanning live
/// siblings or losing input capture. A different environment uses a full pass.
pub(crate) fn update<A: Copy + PartialEq, P: Copy + PartialEq>(
    ui: &mut Ui<'_, A, P>,
    fixed: fn(A) -> bool,
) -> bool {
    if ui.input.changed.is_none() {
        return false;
    }
    let Some(mut column) = ui.input.column.take() else {
        return false;
    };
    let dirty = ui.input.paint_clip.unwrap();
    if column.client
        != (
            (ui.width * ui.scale).round() as i32,
            (ui.height * ui.scale).round() as i32,
        )
        || ui.input.focused_node() != column.focus
        || ui.input.hovered_node() != column.hover
        || ui.input.motion.active
        || ui.input.captured()
        || column.revision != crate::draw::text_revision()
    {
        ui.input.reset_projection();
        return false;
    }
    let mut changed = column.changes.take();
    changed.sort_unstable();
    for &index in &changed {
        let row = &mut column.rows[index];
        let mut sub = row.value.borrow_mut();
        sub.queued = false;
        (row.command.label, row.command.kind) = sub.value.clone().unwrap();
        drop(sub);
        ui.input.patch_target = Some(index);
        row.projection = row.command.project(ui.input).unwrap();
        ui.input.patch_target = None;
    }
    ui.input.changed = Some(changed);
    // Bleed can cover an adjacent row. Replay its already projected visual
    // without invoking any builder, measure or registration function.
    let mut through = 0;
    let mut ranges = dirty
        .rects()
        .iter()
        .map(|r| (r.top, r.bottom))
        .collect::<Vec<_>>();
    ranges.sort_unstable();
    for (top, bottom) in ranges {
        let start = column
            .rows
            .partition_point(|row| row.command.area.bottom * ui.scale < (top - 6) as f32)
            .max(through);
        for row in &column.rows[start..] {
            if row.command.area.top * ui.scale > (bottom + 6) as f32 {
                break;
            }
            ui.input.stats.visited += 1;
            row.projection.paint(ui.surface(), &row.command);
            ui.input.stats.painted += 1;
            through = through.max(start) + 1;
        }
    }
    ui.input.column = Some(column);
    ui.focus_ring(fixed);
    true
}
