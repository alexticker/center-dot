//! Window-local stack of anchored, modal input scopes. Overlay controls own
//! their content. The window runtime owns dismissal, focus and hit isolation.
use crate::{NodeId, WidgetContext, WindowRuntime};
use std::any::TypeId;
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F as Rect;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Policy {
    pub outside: bool,
    pub escape: bool,
}
impl Policy {
    pub const FLYOUT: Self = Self {
        outside: true,
        escape: true,
    };
    pub const DIALOG: Self = Self {
        outside: false,
        escape: true,
    };
}
struct Entry {
    anchor: NodeId,
    policy: Policy,
    first: Option<usize>,
    behavior: Option<TypeId>,
    panel: Option<Rect>,
}

#[derive(Default)]
pub(crate) struct Stack {
    entries: Vec<Entry>,
    pub(crate) projecting: Option<NodeId>,
    scopes: Vec<(Option<NodeId>, Option<NodeId>)>,
}
impl Stack {
    pub(crate) fn depth(&self) -> usize {
        self.entries.len()
    }
    pub(crate) fn trigger_at(&self, index: usize) -> Option<(NodeId, TypeId)> {
        let layer = self.entries.get(index)?;
        Some((layer.anchor, layer.behavior?))
    }
    pub fn top(&self) -> Option<NodeId> {
        self.entries.last().map(|l| l.anchor)
    }
    pub fn admits(&self, layer: Option<NodeId>) -> bool {
        self.top() == layer
    }
    pub fn begin(&mut self) {
        for layer in &mut self.entries {
            layer.first = None;
            layer.panel = None;
        }
        self.projecting = None;
        self.scopes.clear();
    }
}
impl<A: Copy + PartialEq, P: Copy + PartialEq> WindowRuntime<A, P> {
    pub fn top_layer(&self) -> Option<NodeId> {
        self.layers.top()
    }
    // A dialog can cover an expanded trigger. Projection follows the layer
    // stack bottom-up, while input is routed exclusively to the top.
    pub fn pending_trigger<B: 'static>(&self) -> Option<NodeId> {
        let entry = self.layers.entries.iter().find(|e| e.first.is_none())?;
        (entry.behavior == Some(TypeId::of::<B>())).then_some(entry.anchor)
    }
    pub fn active_trigger(&self) -> Option<NodeId> {
        self.layers
            .entries
            .last()
            .filter(|entry| entry.behavior.is_some())
            .map(|e| e.anchor)
    }
    pub fn in_layer_panel(&self, x: f32, y: f32) -> bool {
        self.layers
            .entries
            .last()
            .and_then(|e| e.panel)
            .is_some_and(|rect| crate::draw::hit_test(rect, x, y))
    }
    pub fn set_layer_panel(&mut self, area: Rect) {
        if let Some(entry) = self
            .layers
            .entries
            .iter_mut()
            .find(|e| Some(e.anchor) == self.layers.projecting)
        {
            entry.panel = Some(area);
        }
    }
    pub fn open_control_layer(&mut self, anchor: NodeId, policy: Policy) -> bool {
        let Some(kind) = self.route_kind(anchor) else {
            return false;
        };
        self.push_layer(anchor, policy, Some(kind))
    }
    pub fn open_layer(&mut self, anchor: NodeId, policy: Policy) -> bool {
        self.push_layer(anchor, policy, None)
    }
    fn push_layer(&mut self, anchor: NodeId, policy: Policy, behavior: Option<TypeId>) -> bool {
        if self.layers.entries.iter().any(|l| l.anchor == anchor) || !self.can_open(anchor) {
            return false;
        }
        self.layers.entries.push(Entry {
            anchor,
            policy,
            first: None,
            behavior,
            panel: None,
        });
        self.clear_focus();
        self.mouse_leave();
        self.cancel_capture();
        true
    }
    /// Drop the top layer's projected controls immediately so that Tab and
    /// accessibility commands cannot reach them while a repaint is pending.
    pub fn close_layer(&mut self) -> bool {
        let Some(layer) = self.layers.entries.pop() else {
            return false;
        };
        if layer.behavior.is_some() && layer.behavior == self.route_kind(layer.anchor) {
            self.route_closed(layer.anchor);
        }
        if let Some(first) = layer.first {
            self.remove_overlay(first);
        }
        self.clear_focus();
        self.focus_node(layer.anchor);
        self.mouse_leave();
        self.cancel_capture();
        true
    }
    pub fn outside_press(&mut self) {
        if self.layers.entries.last().is_some_and(|e| e.policy.outside) {
            self.close_layer();
        }
    }
    pub fn dismiss_layers(&mut self) {
        while self.close_layer() {}
    }
    pub fn layer_escape(&mut self) -> bool {
        self.layers.entries.last().is_some_and(|e| e.policy.escape) && self.close_layer()
    }
    pub(crate) fn retain_layers(&mut self) {
        // If an owner disappears, every layer opened from its content goes
        // with it. A new widget with the same command cannot inherit the layer.
        if let Some(first) = self.layers.entries.iter().position(|e| {
            self.index_of(e.anchor).is_none()
                || (e.behavior.is_some() && self.route_kind(e.anchor) != e.behavior)
        }) {
            while self.layers.entries.len() > first {
                self.close_layer();
            }
        }
    }
    pub fn begin_layer(&mut self, owner: NodeId) -> bool {
        // The retained tree still contains last frame's nodes until end_pass.
        // Require a live anchor in this projection before visiting its children.
        if self.index_of(owner).is_none() {
            return false;
        }
        let first = self.cursor();
        let Some(layer) = self.layers.entries.iter_mut().find(|l| l.anchor == owner) else {
            return false;
        };
        if layer.first.is_some() {
            return false;
        }
        layer.first = Some(first);
        let prior = self.layers.projecting.replace(owner);
        self.layers.scopes.push((prior, self.parent.replace(owner)));
        true
    }
    pub fn end_layer(&mut self) {
        let (layer, parent) = self.layers.scopes.pop().expect("no open layer");
        self.layers.projecting = layer;
        self.parent = parent;
    }
    pub fn layer<R>(&mut self, owner: NodeId, content: impl FnOnce(&mut Self) -> R) -> Option<R> {
        if !self.begin_layer(owner) {
            return None;
        }
        let result = content(self);
        self.end_layer();
        Some(result)
    }
}
impl<A: Copy + PartialEq, P: Copy + PartialEq> WidgetContext<'_, A, P> {
    /// Project an already-open layer after base content, bottom to top.
    pub fn layer<R>(&mut self, owner: NodeId, content: impl FnOnce(&mut Self) -> R) -> Option<R> {
        if !self.input.begin_layer(owner) {
            return None;
        }
        let result = content(self);
        self.input.end_layer();
        Some(result)
    }
    /// Finish the frame in the same order for standard and custom hosts.
    pub(crate) fn finish(&mut self, fixed: impl Fn(A) -> bool) {
        self.finish_layers();
        self.input.end_pass();
        self.focus_ring(fixed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{draw::rect_f, input::Phase};

    fn button(input: &mut WindowRuntime<u8>, key: &'static str, x: f32) -> NodeId {
        let index = input.cursor();
        input.register_keyed(key, rect_f(x, 0., 72., 32.), 1, || unreachable!());
        input.node_at(index).unwrap()
    }

    #[test]
    fn command_focus_and_keyboard_stay_in_the_top_layer() {
        use crate::input::Navigation;
        let mut input = WindowRuntime::default();
        input.begin_pass(false);
        let base = button(&mut input, "open", 0.);
        input.register(Default::default(), 2, || unreachable!());
        assert!(input.open_layer(base, Policy::DIALOG));
        let item = input
            .layer(base, |input| button(input, "item", 100.))
            .unwrap();
        input.end_pass();

        input.focus_action(1);
        assert_eq!(input.focused_node(), Some(item));
        assert_eq!(input.navigate(13, false), Navigation::Activate(1));
        assert_eq!(input.targets_for(1), Some(item));
        input.focus_action(2);
        assert!(input.focused().is_none());
        assert!(input.targets_for(2).is_none());
        input.focus = Some(2);
        assert_eq!(input.navigate(13, false), Navigation::Handled);
        assert_eq!(input.navigate(9, false), Navigation::Focus(Some(1)));
        assert_eq!(input.focused_node(), Some(item));
    }
    #[test]
    fn nested_layers_restore_the_exact_owner_and_discard_closed_targets() {
        let mut input = WindowRuntime::default();
        input.begin_pass(false);
        let base = button(&mut input, "base", 0.);
        let owner = button(&mut input, "open", 100.);
        assert!(input.open_layer(owner, Policy::DIALOG));
        assert!(!input.open_layer(base, Policy::FLYOUT));
        let nested = input
            .layer(owner, |input| button(input, "open", 200.))
            .unwrap();
        assert_eq!(input.tree().parent(nested), Some(owner));
        assert!(input.open_layer(nested, Policy::FLYOUT));
        let item = input
            .layer(nested, |input| button(input, "open", 300.))
            .unwrap();
        input.end_pass();
        assert_eq!(input.tree().parent(item), Some(nested));
        input.advance(1);
        assert_eq!(input.focused_node(), Some(item));
        input.pointer(Phase::Down, (310., 10.), None, |_| false);
        assert!(input.captured());

        assert!(input.layer_escape());
        assert!(!input.captured());

        assert_eq!(input.focused_node(), Some(nested));
        assert!(input.command(item).is_none());
        assert!(input.at(310., 10., |_| false).is_none());
        assert!(input.at(10., 10., |_| false).is_none());
        assert!(input.at(210., 10., |_| false).is_some());
        input.dismiss_layers();
        assert_eq!(input.focused_node(), Some(owner));
        assert_eq!(input.top_layer(), None);
        assert!(!input.close_layer());
    }
    #[test]
    fn removing_the_owner_prunes_children_before_they_can_be_projected() {
        let mut input = WindowRuntime::default();
        input.begin_pass(false);
        let owner = button(&mut input, "open", 0.);
        input.open_layer(owner, Policy::DIALOG);
        let nested = input
            .layer(owner, |input| button(input, "open", 100.))
            .unwrap();
        input.open_layer(nested, Policy::FLYOUT);
        input.layer(nested, |input| button(input, "item", 200.));
        input.advance(1);
        input.end_pass();

        input.begin_pass(false);
        let replacement = button(&mut input, "another", 0.);
        assert_ne!(owner, replacement);
        assert_eq!(input.layer(owner, |_| panic!("stale owner")), None::<()>);
        assert_eq!(input.layer(nested, |_| panic!("stale child")), None::<()>);
        input.end_pass();
        assert!(input.focused_node().is_none());
        assert!(input.top_layer().is_none());
        assert!(!input.tree().contains(owner));
        assert!(!input.tree().contains(nested));
        assert!(input.can_open(replacement));
        assert!(!input.open_layer(owner, Policy::DIALOG));
    }

    #[test]
    fn a_flyout_owns_navigation_until_escape_then_the_page_resumes() {
        use crate::input::Navigation;
        let mut input = WindowRuntime::default();
        input.begin_pass(false);
        let owner = button(&mut input, "menu", 0.);
        assert!(input.layer(owner, |_| unreachable!()).is_none());
        assert!(input.open_layer(owner, Policy::FLYOUT));
        input
            .layer(owner, |input| {
                let start = input.cursor();
                for action in 2..=4 {
                    input.register(Default::default(), action, || unreachable!());
                }
                input.finish_group(start, true);
            })
            .unwrap();
        assert!(input.layer(owner, |_| unreachable!()).is_none());
        input.end_pass();

        assert_eq!(input.navigate(9, true), Navigation::Focus(Some(4)));
        assert_eq!(input.navigate(38, false), Navigation::Select(3));
        assert_eq!(input.navigate(36, false), Navigation::Select(2));
        assert_eq!(input.navigate(34, false), Navigation::Handled);
        assert_eq!(input.navigate(27, false), Navigation::Handled);
        assert_eq!(input.focused_node(), Some(owner));
        assert_eq!(input.navigate(33, false), Navigation::Page(-1));
        assert_eq!(input.navigate(34, false), Navigation::Page(1));
        assert_eq!(input.navigate(36, false), Navigation::Start);
        assert_eq!(input.navigate(35, false), Navigation::End);
    }
}
