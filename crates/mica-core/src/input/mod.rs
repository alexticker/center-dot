//! Per-window interaction state, hit targets and UI Automation publication.
mod geometry;
pub(crate) mod inspector;
mod keyboard;
pub(crate) mod mount;
mod regions;
mod routing;
mod scroll;
pub use routing::{Behavior, ControlEvent};
pub use scroll::ScrollOffset;
mod semantics;
#[cfg(test)]
mod tests;
use crate::platform::wake::WindowWake;
use crate::{
    reactive,
    runtime::{Identity, InputRole, Key, NodeId, Tree},
};
pub(crate) use geometry::Viewport;
type Rect = D2D_RECT_F;
mod pointer;
pub use keyboard::Navigation;
pub use pointer::Phase;

use crate::{
    draw::hit_test,
    motion::{Motion, Track},
    uia::{self, Kind},
};
use windows::Win32::{
    Foundation::HWND,
    Graphics::Direct2D::Common::{D2D_RECT_F, D2D1_COLOR_F as Color},
};

mod interaction;
mod range;
pub use interaction::{ButtonState, SliderState, ToggleState};
pub(crate) use range::range_step;
pub use range::{SliderGeometry, fraction};

#[derive(Clone, Copy)]
pub struct Hit<A> {
    pub area: D2D_RECT_F,
    pub action: A,
}
/// Output of a pointer event. Slider values already account for the thumb radius.
#[derive(Debug, PartialEq)]
pub enum Pointer<A> {
    Idle,
    Activate(A),
    Set(A, i32),
    Scroll(f32),
    /// Normalized coordinates in the captured rectangle, clamped on both axes.
    Point(A, f32, f32),
}

#[derive(Clone, Copy)]
pub enum Drag {
    Click,
    Slider(i32, i32, i32, SliderGeometry),
    Plane,
}
impl Drag {
    fn role(self) -> InputRole {
        match self {
            Self::Click => InputRole::Button,
            Self::Slider(..) => InputRole::Slider,
            Self::Plane => InputRole::Plane,
        }
    }
}
#[derive(Clone, Copy)]
struct Control<A> {
    id: NodeId,
    hit: Hit<A>,
    drag: Drag,
    viewport: Viewport,
    layer: Option<NodeId>,
}

struct Target<A> {
    passive: bool,
    paint_bounds: Rect,
    control: Control<A>,
    description: Option<(String, Kind)>,
    editor: Option<std::sync::Arc<crate::text::Editor>>,
    item: Option<usize>,
    key: Option<Key>,
    group: Option<usize>,
    semantic_parent: Option<usize>,
}

/// A keyboard choice is already committed when the host receives it. It
/// need not have a projected row (the originating control may be closed).
enum Activation<A> {
    Node(NodeId),
    Choice(A),
}

/// One runtime per window, shared by the built-in host, custom hosts and tests.
/// The tree owns lifetimes, the projection determines traversal and paint order.
pub struct WindowRuntime<A, P = ()> {
    wake: Option<WindowWake>,
    inspector: Option<Box<inspector::Inspector>>,
    text_caret: Option<Rect>,
    scale: f32,
    pub(crate) paint_clip: Option<crate::damage::DamageSet>,
    pub(crate) client_pixels: Option<(i32, i32)>,
    animation: crate::damage::Damage,
    dependencies: regions::Dependencies,
    pub(crate) native_capture: Option<crate::platform::NativeCapture>,
    tree: Tree<A>,
    pub(crate) layers: crate::layers::Stack,
    pub(crate) parent: Option<NodeId>,
    activation: Option<Activation<A>>,
    graph: reactive::Runtime,
    viewports: Vec<Viewport>,
    scrolls: scroll::Scrolls,
    regions: Vec<semantics::Region>,
    region: Option<usize>,
    routes: Vec<routing::Route<A, P>>,
    actions: Vec<A>,
    pub clip_top: f32,
    targets: Vec<Target<A>>,
    // The last projection index for each arena slot. Entries survive a pass
    // reset or overlay truncation. index_of checks the full live identity.
    target_by_slot: Vec<u32>,
    pub(crate) changed: Option<Vec<usize>>,
    pub(crate) scene: Option<crate::element::live::Scene<A>>,
    pub(crate) patch_target: Option<usize>,
    pub(crate) stats: crate::FrameStats,
    pub(crate) clock: Option<std::time::Instant>,
    accessible: bool,
    groups: Vec<(std::ops::Range<usize>, keyboard::Group)>,
    thumb_offset: f32,
    thumb_start: Option<f32>,
    custom_focus: Option<NodeId>,
    focus_colors: Vec<(std::ops::Range<usize>, Color)>,
    focus_id: Option<NodeId>,
    hover_id: Option<NodeId>,
    pub motion: Motion<A, P>,
    pub hover: Option<A>,
    down: Option<Control<A>>,
    scroll_grab: Option<f32>,
    pub(crate) scroll_hover: bool,
    /// The command at the focus stop. Use focus_node for repeated commands.
    pub focus: Option<A>,
}
pub use WindowRuntime as Input;

impl<A, P> Default for WindowRuntime<A, P> {
    fn default() -> Self {
        Self {
            wake: None,
            inspector: None,
            text_caret: None,
            scale: 1.,
            paint_clip: None,
            client_pixels: None,
            animation: Default::default(),
            dependencies: Default::default(),
            native_capture: None,
            tree: Tree::default(),
            layers: Default::default(),
            parent: None,
            activation: None,
            graph: reactive::Runtime::new(),
            viewports: vec![],
            scrolls: Default::default(),
            regions: vec![],
            region: None,
            routes: vec![],
            actions: vec![],
            clip_top: 0.,
            targets: vec![],
            target_by_slot: vec![],
            changed: None,
            scene: None,
            patch_target: None,
            stats: Default::default(),
            clock: None,
            accessible: false,
            groups: vec![],
            thumb_offset: 0.,
            thumb_start: None,
            custom_focus: None,
            focus_colors: Vec::new(),
            focus_id: None,
            hover_id: None,
            motion: Motion::default(),
            hover: None,
            down: None,
            scroll_grab: None,
            scroll_hover: false,
            focus: None,
        }
    }
}

impl<A, P> Drop for WindowRuntime<A, P> {
    fn drop(&mut self) {
        // A cleanup may write a signal. Disconnect native resources and
        // dispose the entire tree before any remaining subscribers run.
        self.wake = None;
        drop(self.native_capture.take());
        self.graph.batch(|| drop(std::mem::take(&mut self.tree)));
    }
}

impl<A: Copy + PartialEq, P: Copy + PartialEq> Input<A, P> {
    pub fn reactive(&self) -> &reactive::Runtime {
        &self.graph
    }
    pub fn hovered_node(&self) -> Option<NodeId> {
        self.hover_id.filter(|_| self.hover.is_some())
    }
    pub fn tree(&self) -> &Tree<A> {
        &self.tree
    }
    pub fn begin_frame(&mut self, hwnd: HWND) {
        self.attach_window(hwnd);
        self.begin_pass(uia::active(hwnd));
        self.scale =
            unsafe { windows::Win32::UI::HiDpi::GetDpiForWindow(hwnd) }.max(96) as f32 / 96.;
    }
    fn attach_window(&mut self, hwnd: HWND) {
        if self
            .native_capture
            .as_ref()
            .is_some_and(|capture| capture.0 != hwnd)
        {
            self.cancel_capture();
        }
        WindowWake::attach(&mut self.wake, &self.graph, hwnd);
    }
    /// Disconnect native invalidation before destroying a custom host that
    /// outlives its window. Dropping the runtime also disconnects it.
    pub fn detach_window(&mut self) {
        self.cancel_capture();
        self.wake = None;
    }
    /// Start a projection without consulting a native window.
    pub(crate) fn changed_targets(&self) -> Option<&[usize]> {
        self.changed.as_deref()
    }
    pub(crate) fn reset_projection(&mut self) {
        let clip = self.paint_clip;
        let scale = self.scale;
        self.begin_pass(self.accessible);
        self.paint_clip = clip;
        self.scale = scale;
    }

    pub fn begin_pass(&mut self, accessible: bool) {
        self.client_pixels = None;
        self.patch_target = None;
        self.scene = None;
        self.changed = None;
        self.stats = Default::default();
        self.activation = None;
        self.paint_clip = None;
        self.scale = 1.;
        self.text_caret = None;
        self.animation = Default::default();
        self.tree.begin();
        self.layers.begin();
        self.parent = None;
        self.region = None;
        self.regions.clear();
        self.viewports.clear();
        self.scrolls.begin();
        self.dependencies.begin();
        self.routes.clear();
        self.actions.clear();
        if self
            .focus_id
            .is_some_and(|id| self.command(id) != self.focus)
        {
            self.focus_id = None;
        }
        if self
            .hover_id
            .is_some_and(|id| self.command(id) != self.hover)
        {
            self.hover_id = None;
        }
        self.targets.clear();
        self.groups.clear();
        self.clip_top = 0.;
        self.custom_focus = None;
        self.focus_colors.clear();
        self.accessible = accessible;
    }
    /// Commit after all overlays, before publishing the accessibility snapshot.
    pub fn end_pass(&mut self) {
        debug_assert!(self.viewports.is_empty() && self.parent.is_none() && self.region.is_none());
        // Child cleanup can write signals. Notify only after every retiring
        // scope has been disconnected, including its now-absent parent.
        self.graph.batch(|| self.tree.finish());
        self.retain_layers();
        self.reconcile_scroll_drag();
        if let Some(id) = self.focus_id {
            match self.command(id) {
                None if self.focus.is_some() && self.focused().is_none() => self.clear_focus(),
                value if value != self.focus => self.focus_id = None,
                _ => {}
            }
        }
        if self.hover_id.is_some_and(|id| !self.tree.contains(id)) {
            self.mouse_leave();
        }
        if let Some(held) = self.down {
            // Keep the new bounds and range, never transfer a gesture to
            // a different binding or input mode on the same retained node.
            if let Some(c) = self.active_control(held.id)
                && c.continues(held)
            {
                self.down = Some(*c);
            } else {
                self.cancel_capture();
            }
        }
        self.finish_dependencies();
    }
    pub fn get(&self, index: usize) -> Option<Hit<A>> {
        self.targets.get(index).map(|t| t.control.hit)
    }
    pub fn node_at(&self, index: usize) -> Option<NodeId> {
        self.targets.get(index).map(|t| t.control.id)
    }
    pub(crate) fn can_open(&self, id: NodeId) -> bool {
        self.active_control(id).is_some()
    }
    fn active_control(&self, id: NodeId) -> Option<&Control<A>> {
        let target = &self.targets[self.index_of(id)?];
        (!target.passive && self.layers.admits(target.control.layer)).then_some(&target.control)
    }
    pub fn index_of(&self, id: NodeId) -> Option<usize> {
        let i = *self.target_by_slot.get(id.slot())? as usize;
        (self.node_at(i)? == id).then_some(i)
    }
    pub fn command(&self, id: NodeId) -> Option<A> {
        Some(self.targets[self.index_of(id)?].control.hit.action)
    }
    fn active_index(&self, action: A) -> Option<usize> {
        self.targets.iter().position(|t| {
            !t.passive && self.layers.admits(t.control.layer) && t.control.hit.action == action
        })
    }
    pub(crate) fn focused_index(&self) -> Option<usize> {
        let a = self.focus?;
        if let Some(id) = self.focus_id {
            let i = self.index_of(id)?;
            let t = &self.targets[i];
            if t.control.hit.action == a {
                return (!t.passive && self.layers.admits(t.control.layer)).then_some(i);
            }
        }
        self.active_index(a)
    }
    pub fn focused_node(&self) -> Option<NodeId> {
        self.node_at(self.focused_index()?)
    }
    pub fn focus_node(&mut self, id: NodeId) -> bool {
        let Some(c) = self.active_control(id) else {
            return false;
        };
        self.focus = Some(c.hit.action);
        self.focus_id = Some(id);
        true
    }
    pub fn clear_focus(&mut self) {
        self.focus = None;
        self.focus_id = None;
    }
    pub fn focus_action(&mut self, action: A) {
        self.focus = Some(action);
        self.focus_id = self.active_index(action).and_then(|i| self.node_at(i));
    }
    pub fn custom_focus(&mut self, action: A) -> bool {
        if self.focus == Some(action)
            && let Some(id) = self.focused_node()
            && self
                .targets
                .last()
                .is_none_or(|t| t.control.hit.action != action || t.control.id == id)
        {
            self.custom_focus = Some(id);
            return true;
        }
        false
    }
    pub fn focus_ring_target(&self) -> Option<Hit<A>> {
        self.styled_focus_ring().map(|(hit, _)| hit)
    }
    /// The ring is drawn after the layers. Child scopes close first, so the
    /// first matching range is the nearest ancestor with an explicit color.
    pub(crate) fn record_focus_color(&mut self, start: usize, color: Color) {
        let end = self.cursor();
        if start < end {
            self.focus_colors.push((start..end, color));
        }
    }
    pub(crate) fn styled_focus_ring(&self) -> Option<(Hit<A>, Option<Color>)> {
        let i = self.focused_index()?;
        let t = &self.targets[i];
        if Some(t.control.id) == self.custom_focus {
            return None;
        }
        let hit = t.control.hit;
        let area = t.control.viewport.intersect(hit.area);
        let color = self
            .focus_colors
            .iter()
            .find_map(|(range, color)| range.contains(&i).then_some(*color));
        (area == hit.area).then_some((hit, color))
    }
    pub fn focused(&self) -> Option<Hit<A>> {
        self.get(self.focused_index()?)
    }
    pub(crate) fn targets_for(&mut self, action: A) -> Option<NodeId> {
        match self.activation.take() {
            Some(Activation::Choice(a)) if a == action => return None,
            Some(Activation::Node(id)) if self.command(id) == Some(action) => return Some(id),
            _ => {}
        }
        self.hovered_node()
            .filter(|id| self.command(*id) == Some(action) && self.can_open(*id))
            .or_else(|| {
                self.focused_node()
                    .filter(|id| self.command(*id) == Some(action))
            })
            .or_else(|| self.node_at(self.active_index(action)?))
    }
    /// Visible fragment of an active control, suitable for a popup anchor.
    /// Overscan rows keep their identity but have no anchor outside the viewport.
    pub fn node_anchor(&self, node: NodeId) -> Option<Hit<A>> {
        let c = self.active_control(node)?;
        let area = c.viewport.intersect(c.hit.area);
        (area.left < area.right && area.top < area.bottom).then_some(Hit {
            area,
            action: c.hit.action,
        })
    }
    pub fn at(&self, x: f32, y: f32, fixed: impl Fn(A) -> bool) -> Option<Hit<A>> {
        self.control_at(x, y, fixed).map(|c| c.hit)
    }
    pub(crate) fn target_at(&self, x: f32, y: f32, fixed: impl Fn(A) -> bool) -> Option<NodeId> {
        self.control_at(x, y, fixed).map(|c| c.id)
    }
    fn control_at(&self, x: f32, y: f32, fixed: impl Fn(A) -> bool) -> Option<Control<A>> {
        self.targets
            .iter()
            .rev()
            .filter(|t| !t.passive)
            .map(|t| t.control)
            .find(|c| {
                hit_test(c.hit.area, x, y)
                    && c.viewport.clip.is_none_or(|r| {
                        (r.left..r.right).contains(&x) && (r.top..r.bottom).contains(&y)
                    })
                    && self.layers.admits(c.layer)
                    && (c.layer.is_some()
                        || c.viewport.clip.is_some()
                        || y >= self.clip_top
                        || fixed(c.hit.action))
            })
    }
    pub fn set_semantic_parent(&mut self, index: usize, parent: usize) {
        assert!(index != parent);
        self.targets[index].semantic_parent = Some(parent);
    }
    /// Parent key scope for children declared in the current projection.
    pub fn parent_node(&self) -> Option<NodeId> {
        self.parent
    }
    pub fn scrollbar_hovered(&self) -> bool {
        self.scroll_hover
    }

    pub fn cursor(&self) -> usize {
        self.patch_target.unwrap_or(self.targets.len())
    }
    pub(crate) fn remove_overlay(&mut self, start: usize) {
        self.routes.retain(|route| route.index < start);
        self.targets.truncate(start);
        self.focus_colors.retain_mut(|(range, _)| {
            range.end = range.end.min(start);
            range.start < range.end
        });
        self.groups.retain(|(range, _)| range.end <= start);
    }
    pub fn register(
        &mut self,
        area: Rect,
        action: A,
        describe: impl FnOnce() -> (String, Kind),
    ) -> (f32, bool) {
        self.register_control(area, action, Drag::Click, describe)
    }
    /// Explicit sibling key. The same message can be sent by many controls.
    pub fn register_keyed(
        &mut self,
        key: impl Into<Key>,
        area: Rect,
        action: A,
        describe: impl FnOnce() -> (String, Kind),
    ) -> (f32, bool) {
        self.add(
            Identity::Named(key.into()),
            area,
            action,
            Some(Drag::Click),
            |_| describe(),
        )
        .feedback()
    }
    /// Set visual bounds when the most recently registered control paints
    /// beyond its hit target. Input and accessibility keep the original bounds.
    pub fn set_paint_bounds(&mut self, area: Rect) {
        let bounds = self.viewport().map(area);
        if let Some(t) = self.targets.last_mut() {
            t.paint_bounds = bounds;
        }
    }

    pub fn passive(&mut self, area: Rect, action: A, describe: impl FnOnce() -> (String, Kind)) {
        self.add(
            Identity::Control(action, InputRole::Passive),
            area,
            action,
            None,
            |_| describe(),
        );
    }
    pub fn register_control(
        &mut self,
        area: Rect,
        action: A,
        drag: Drag,
        describe: impl FnOnce() -> (String, Kind),
    ) -> (f32, bool) {
        self.interaction(area, action, drag, describe).feedback()
    }
    /// An editor handles clicks but owns a different keyboard and caret
    /// lifetime from a command button that may occupy the same slot.
    pub fn register_editor(
        &mut self,
        area: Rect,
        action: A,
        describe: impl FnOnce() -> (String, Kind),
    ) -> (f32, bool) {
        self.add(
            Identity::Control(action, InputRole::Editor),
            area,
            action,
            Some(Drag::Click),
            |_| describe(),
        )
        .feedback()
    }
    pub fn register_node(
        &mut self,
        area: Rect,
        action: A,
        describe: impl FnOnce(NodeId) -> (String, Kind),
    ) -> (f32, bool) {
        self.add(
            Identity::Control(action, InputRole::Trigger),
            area,
            action,
            Some(Drag::Click),
            describe,
        )
        .feedback()
    }
    fn add(
        &mut self,
        identity: Identity<A>,
        area: Rect,
        action: A,
        drag: Option<Drag>,
        describe: impl FnOnce(NodeId) -> (String, Kind),
    ) -> ButtonState {
        let passive = drag.is_none();
        self.stats.projected += 1;
        let key = match identity {
            Identity::Named(key) => Some(key),
            _ => None,
        };
        // A property update runs outside the original viewport and semantic
        // scopes. Reuse the existing projection's structural context.
        let prior = self.patch_target.map(|i| &self.targets[i]);
        let (id, viewport) = match prior {
            Some(t) => (t.control.id, t.control.viewport),
            None => (self.tree.visit(self.parent, identity), self.viewport()),
        };
        let hit = Hit {
            area: viewport.map(area),
            action,
        };
        // At most one target per node and slots are u32.
        if self.target_by_slot.len() <= id.slot() {
            self.target_by_slot.resize(id.slot() + 1, 0);
        }
        self.target_by_slot[id.slot()] = self.cursor() as u32;
        let target = Target {
            paint_bounds: hit.area,
            control: Control {
                id,
                viewport,
                hit,
                layer: prior.map_or(self.layers.projecting, |t| t.control.layer),
                drag: drag.unwrap_or(Drag::Click),
            },
            key,
            passive,
            group: prior.map_or(self.region, |t| t.group),
            semantic_parent: prior.and_then(|t| t.semantic_parent),
            description: (self.accessible || self.inspector_enabled()).then(|| describe(id)),
            editor: None,
            item: prior.and_then(|t| t.item),
        };
        let pressed = self.down.is_some_and(|held| target.control.continues(held));
        if let Some(index) = self.patch_target {
            self.targets[index] = target;
        } else {
            self.targets.push(target);
        }
        if passive {
            // Disabled retained controls keep their automation identity.
            // Re-enabling them must not resurrect interaction state.
            if self.focus_id == Some(id) {
                self.clear_focus();
            }
            if self.hover_id == Some(id) {
                self.mouse_leave();
            }
            return ButtonState {
                node: id,
                hover: 0.,
                pressed: false,
            };
        }
        if self.focus_id == Some(id) {
            self.focus = Some(action);
        }
        if self.hover_id == Some(id) {
            self.hover = Some(action);
        }
        if self.focus == Some(action)
            && self.focus_id.is_none()
            && self.layers.admits(self.layers.projecting)
        {
            self.focus_id = Some(id);
        }
        let hover = self.hover_id == Some(id) && self.hover == Some(action);
        ButtonState {
            node: id,
            hover: self
                .motion
                .sample_node(id, Track::Hover(action), u8::from(hover) as f32),
            pressed,
        }
    }
}
