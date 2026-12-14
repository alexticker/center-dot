//! Per-projection routes point at retained control state on the owning node.
//! Only controls with custom input handling register here. Plain targets do
//! not carry a callback or allocate a state object.
use super::{Input, Navigation, NodeId};
use crate::Ui;
use std::{any::TypeId, ops::Range};

#[derive(Clone, Copy)]
pub(crate) enum ControlEvent<A> {
    Key(u32),
    Alt(u32),
    Wheel(i16),
    Activate(Option<NodeId>, A),
    Closed,
}

pub(crate) trait Behavior<A, P>: Default + 'static {
    /// A nonmodal surface keeps text input on its owner while painting
    /// suggestions above siblings and outside the containing scroll clip.
    const NONMODAL: bool = false;
    fn event(input: &mut Input<A, P>, owner: NodeId, event: ControlEvent<A>) -> Navigation<A>;
    fn paint_layer(_ui: &mut Ui<'_, A, P>, _owner: NodeId) {}
}

type Handler<A, P> = fn(&mut Input<A, P>, NodeId, ControlEvent<A>) -> Navigation<A>;

pub(super) struct Route<A, P> {
    pub(super) index: usize,
    owner: NodeId,
    proxy: Option<NodeId>,
    kind: TypeId,
    event: Handler<A, P>,
    paint: fn(&mut Ui<'_, A, P>, NodeId),
    nonmodal: bool,
}

impl<A: Copy + PartialEq, P: Copy + PartialEq> Input<A, P> {
    // Action values may borrow from the host. Keep them in a reusable
    // projection buffer instead of imposing A: 'static on the runtime.
    pub(crate) fn record_actions(&mut self, items: impl Iterator<Item = A>) -> Range<usize> {
        let start = self.actions.len();
        self.actions.extend(items);
        start..self.actions.len()
    }
    pub(crate) fn actions(&self, range: Range<usize>) -> &[A] {
        &self.actions[range]
    }

    pub(crate) fn bind_behavior<B: Behavior<A, P>>(
        &mut self,
        owner: NodeId,
        proxy: Option<NodeId>,
    ) -> &mut B {
        self.routes.push(Route {
            index: self.index_of(owner).expect("registered trigger"),
            owner,
            proxy,
            kind: TypeId::of::<B>(),
            event: B::event,
            paint: B::paint_layer,
            nonmodal: B::NONMODAL,
        });
        if self.tree.state::<B>(owner).is_none() {
            self.tree.put_state(owner, Box::<B>::default());
        }
        self.tree.state_mut(owner).unwrap()
    }
    pub(crate) fn behavior_mut<B: Behavior<A, P>>(&mut self, owner: NodeId) -> &mut B {
        self.tree.state_mut(owner).expect("registered behavior")
    }
    fn route(&self, owner: NodeId) -> Option<&Route<A, P>> {
        self.routes.iter().find(|r| r.owner == owner)
    }
    pub(crate) fn route_kind(&self, owner: NodeId) -> Option<TypeId> {
        Some(self.route(owner)?.kind)
    }
    pub(crate) fn route_closed(&mut self, owner: NodeId) {
        if let Some(route) = self.route(owner) {
            (route.event)(self, owner, ControlEvent::Closed);
        }
    }

    fn route_key_event(&mut self, event: ControlEvent<A>) -> Navigation<A> {
        let route = if let Some(owner) = self.active_trigger() {
            self.route(owner)
        } else if let Some(id) = self.focused_node() {
            self.route(id)
                .or_else(|| self.routes.iter().find(|r| r.proxy == Some(id)))
        } else {
            None
        };
        match route {
            Some(r) => (r.event)(self, r.owner, event),
            None => Navigation::Pass,
        }
    }
    pub(super) fn control_key(&mut self, code: u32) -> Navigation<A> {
        self.route_key_event(ControlEvent::Key(code))
    }
    /// Leave unhandled system shortcuts to the window manager.
    pub fn alt_key(&mut self, code: u32) -> bool {
        self.route_key_event(ControlEvent::Alt(code)) == Navigation::Handled
    }
    pub(crate) fn layer_wheel(&mut self, delta: i16) -> bool {
        self.active_trigger().is_some()
            && self.route_key_event(ControlEvent::Wheel(delta)) == Navigation::Handled
    }
    /// Consume a control trigger or leave the action for the application.
    pub fn activate_control(&mut self, action: A) -> bool {
        let origin = self.targets_for(action);
        let Some(route) = self
            .active_trigger()
            .or(origin)
            .and_then(|id| self.route(id))
        else {
            return false;
        };
        (route.event)(self, route.owner, ControlEvent::Activate(origin, action))
            == Navigation::Handled
    }
}
impl<A: Copy + PartialEq, P: Copy + PartialEq> Ui<'_, A, P> {
    pub(crate) fn finish_layers(&mut self) {
        if self.input.top_layer().is_none() {
            for i in 0..self.input.routes.len() {
                let route = &self.input.routes[i];
                if route.nonmodal {
                    (route.paint)(self, route.owner);
                }
            }
        }
        // Project in stack order, independent of the trigger traversal order.
        for index in 0..self.input.layers.depth() {
            if let Some((owner, kind)) = self.input.layers.trigger_at(index)
                && let Some(route) = self.input.route(owner)
                && route.kind == kind
            {
                (route.paint)(self, owner);
            }
        }
    }
}
