//! Per-projection routes point at retained control state on the owning node.
//! Only controls with custom input handling register here. Plain targets do
//! not carry a callback or allocate a state object.
use super::{Navigation, NodeId, WindowRuntime};
use crate::{WidgetContext, theme::ThemePalette};
use std::{any::TypeId, ops::Range, rc::Rc};

#[derive(Clone, Copy)]
pub enum ControlEvent<A> {
    Key(u32),
    Alt(u32),
    Wheel(i16),
    Activate(Option<NodeId>, A),
    Closed,
}

pub trait Behavior<A, P>: Default + 'static {
    /// A nonmodal surface keeps text input on its owner while painting
    /// suggestions above siblings and outside the containing scroll clip.
    const NONMODAL: bool = false;
    fn event(
        input: &mut WindowRuntime<A, P>,
        owner: NodeId,
        event: ControlEvent<A>,
    ) -> Navigation<A>;
    fn paint_layer(_ui: &mut WidgetContext<'_, A, P>, _owner: NodeId) {}
}

type Handler<A, P> = fn(&mut WindowRuntime<A, P>, NodeId, ControlEvent<A>) -> Navigation<A>;

#[derive(Clone)]
pub(super) struct Route<A, P> {
    pub(super) index: usize,
    owner: NodeId,
    proxy: Option<NodeId>,
    kind: TypeId,
    event: Handler<A, P>,
    paint: fn(&mut WidgetContext<'_, A, P>, NodeId),
    nonmodal: bool,
    palette: Option<Rc<ThemePalette>>,
}

impl<A: Copy + PartialEq, P: Copy + PartialEq> WindowRuntime<A, P> {
    // Action values may borrow from the host. Keep them in a reusable
    // projection buffer instead of imposing A: 'static on the runtime.
    pub fn record_actions(&mut self, items: impl Iterator<Item = A>) -> Range<usize> {
        let start = self.actions.len();
        self.actions.extend(items);
        start..self.actions.len()
    }
    pub fn actions(&self, range: Range<usize>) -> &[A] {
        &self.actions[range]
    }

    pub fn bind_behavior<B: Behavior<A, P>>(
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
            palette: None,
        });
        if self.tree.state::<B>(owner).is_none() {
            self.tree.put_state(owner, Box::<B>::default());
        }
        self.tree.state_mut(owner).unwrap()
    }
    pub fn behavior_mut<B: Behavior<A, P>>(&mut self, owner: NodeId) -> &mut B {
        self.tree.state_mut(owner).expect("registered behavior")
    }
    pub(crate) fn route_count(&self) -> usize {
        self.routes.len()
    }
    /// Nested scopes finish first. Allocate once for siblings that defer
    /// painting, and leave routes with a closer palette untouched.
    pub(crate) fn record_route_theme(&mut self, start: usize, palette: &ThemePalette) {
        let mut shared = None;
        for route in self.routes.iter_mut().skip(start) {
            if route.palette.is_none() {
                route.palette = Some(Rc::clone(shared.get_or_insert_with(|| Rc::new(*palette))));
            }
        }
    }
    fn route(&self, owner: NodeId) -> Option<&Route<A, P>> {
        self.routes.iter().find(|r| r.owner == owner)
    }
    pub fn route_kind(&self, owner: NodeId) -> Option<TypeId> {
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
    pub fn layer_wheel(&mut self, delta: i16) -> bool {
        self.active_trigger().is_some()
            && self.route_key_event(ControlEvent::Wheel(delta)) == Navigation::Handled
    }
    /// Consume a control trigger or leave the action for the application.
    pub fn activate_control(&mut self, action: A) -> bool {
        let origin = self.targets_for(action);
        self.activate_control_at(action, origin)
    }

    pub(crate) fn activate_control_at(&mut self, action: A, origin: Option<NodeId>) -> bool {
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
impl<A: Copy + PartialEq, P: Copy + PartialEq> WidgetContext<'_, A, P> {
    fn paint_route(&mut self, route: Route<A, P>) {
        // Deferred panels are still children of their declarative trigger.
        let parent = self.input.events.current;
        self.input.events.current = self.input.listener(route.owner);
        if let Some(palette) = route.palette {
            self.with_palette(&palette, |ui| (route.paint)(ui, route.owner));
        } else {
            (route.paint)(self, route.owner);
        }
        self.input.events.current = parent;
    }

    pub(crate) fn finish_layers(&mut self) {
        if self.input.top_layer().is_none() {
            for i in 0..self.input.routes.len() {
                let route = &self.input.routes[i];
                if route.nonmodal {
                    self.paint_route(route.clone());
                }
            }
        }
        // Project in stack order, independent of the trigger traversal order.
        for index in 0..self.input.layers.depth() {
            if let Some((owner, kind)) = self.input.layers.trigger_at(index)
                && let Some(route) = self.input.route(owner)
                && route.kind == kind
            {
                self.paint_route(route.clone());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Element,
        accessibility::Kind,
        draw::{fill_rect, rect_f},
        layers::Policy,
        rgb,
        style::{ControlColors, Resources, text_size},
        testing::TestApp,
    };

    #[derive(Default)]
    struct Popup<const NONMODAL: bool>;

    impl<const FLOAT: bool> Behavior<u8, ()> for Popup<FLOAT> {
        const NONMODAL: bool = FLOAT;

        fn event(_: &mut WindowRuntime<u8>, _: NodeId, _: ControlEvent<u8>) -> Navigation<u8> {
            Navigation::Pass
        }

        fn paint_layer(ui: &mut WidgetContext<'_, u8, ()>, owner: NodeId) {
            let column = ui.input.command(owner).unwrap();
            let area = rect_f(8. + f32::from(column) * 40., 64., 24., text_size(10.));
            fill_rect(ui.rt, area, ui.pal.accent);
            if !FLOAT {
                ui.layer(owner, |ui| {
                    ui.input
                        .register(area, 3, || ("Close".into(), Kind::Button));
                    ui.input.focus_action(3);
                });
            }
        }
    }

    fn trigger<const FLOAT: bool>(command: u8) -> Element<'static, u8> {
        Element::control(
            (),
            |_, _| Default::default(),
            move |(), ui, area| {
                let owner = ui
                    .input
                    .button_base(area, command, || ("Show".into(), Kind::Button))
                    .node;
                ui.input.bind_behavior::<Popup<FLOAT>>(owner, None);
                if !FLOAT {
                    ui.input.open_control_layer(owner, Policy::FLYOUT);
                }
            },
        )
        .sized(30., 16.)
    }

    #[test]
    fn nonmodal_layers_use_the_nearest_palette_and_restore_the_window_scale() {
        let app = TestApp::new(128., 100., |_| {
            let group = Element::stack(
                0.,
                [
                    trigger::<true>(0).style(Resources {
                        accent: Some(rgb(0xaa0000)),
                        ..Default::default()
                    }),
                    trigger::<true>(1),
                ],
            )
            .style(Resources {
                accent: Some(rgb(0x00aa00)),
                text_scale: Some(2.),
                ..Default::default()
            });
            Element::stack(0., [group, trigger::<true>(2)])
        });
        assert_eq!(app.pixel(16, 80), 0xaa0000);
        assert_eq!(app.pixel(56, 80), 0x00aa00);
        assert_ne!(app.pixel(96, 80), app.pixel(96, 70));
    }

    #[test]
    fn a_modal_layer_inherits_its_trigger_theme_including_new_focus_targets() {
        let app = TestApp::new(128., 100., |_| {
            trigger::<false>(0).style(Resources {
                accent: Some(rgb(0x005522)),
                text_scale: Some(2.),
                states: ControlColors {
                    focus: Some(rgb(0xaa0033)),
                    ..Default::default()
                },
                ..Default::default()
            })
        });
        assert_eq!(app.pixel(16, 80), 0x005522);
        assert_eq!(app.pixel(16, 62), 0xaa0033);
    }
}
