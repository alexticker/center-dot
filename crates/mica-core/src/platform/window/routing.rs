//! One event sequence for native and offscreen windows. Routing may queue
//! damage, but a host must not present until the sequence has completed.
use super::Event;
use crate::{
    Hit, Pointer, ScrollBar, WindowRuntime,
    damage::Damage,
    element::Rect,
    input::{EventResponse, Navigation, Phase, PointerDevice, PointerEvent, PointerKind, Shortcut},
    uia::Request,
};

impl<A: Copy + PartialEq, P: Copy + PartialEq> WindowRuntime<A, P> {
    /// Compare projected identities, not commands. Two controls with the
    /// same command can occupy disjoint regions, including their focus rings.
    pub(crate) fn track_interaction<R>(&mut self, change: impl FnOnce(&mut Self) -> R) -> R {
        let nodes = |i: &Self| [i.hovered_node(), i.pressed_node(), i.focused_node()];
        let global = |i: &Self| (i.top_layer(), i.scrollbar_hovered(), i.scrolling());
        let before = nodes(self);
        let previous = global(self);
        let result = change(self);
        let mut damage = Damage::Empty;
        if previous != global(self) {
            damage = Damage::Full;
        } else {
            for (from, to) in before.into_iter().zip(nodes(self)) {
                if from != to {
                    for id in [from, to].into_iter().flatten() {
                        damage.include(self.node_damage(id));
                    }
                }
            }
        }
        self.reactive().wake(damage);
        result
    }
}

/// Borrow the current projection and root viewport together. In particular
/// revealing a provider target must not replace the projection that owns it.
pub(crate) struct Route<'a, A, P> {
    pub input: &'a mut WindowRuntime<A, P>,
    pub offset: &'a mut f32,
    pub size: (f32, f32),
    pub fixed: fn(A) -> bool,
}

impl<A: Copy + PartialEq, P: Copy + PartialEq> Route<'_, A, P> {
    pub fn bar(&self) -> ScrollBar {
        self.input.scrollbar(self.size.1, *self.offset)
    }

    fn scroll_to(&mut self, offset: f32) {
        self.move_root(offset, None);
    }

    fn move_root(&mut self, offset: f32, viewport: Option<Rect>) {
        let next = offset.clamp(0., self.bar().limit);
        if *self.offset != next {
            *self.offset = next;
            if let Some(area) = viewport {
                self.input.invalidate(area);
            } else {
                self.input.reactive().wake(Damage::Full);
            }
        }
    }

    /// Apply only the delta that escaped nested viewports. A stationary
    /// pointer no longer owns the row that just scrolled away.
    pub fn wheel(&mut self, delta: f32, viewport: Option<Rect>) -> f32 {
        let before = *self.offset;
        self.move_root(before + delta, viewport);
        if *self.offset != before {
            self.input.track_interaction(WindowRuntime::mouse_leave);
        }
        delta - (*self.offset - before)
    }

    fn reveal(&mut self, index: usize, action: A) {
        if !(self.fixed)(action) && self.input.top_layer().is_none() {
            let area = self.input.reveal_nested_at(index);
            self.scroll_to(self.bar().reveal(*self.offset, self.size.1, area));
        }
    }
}

pub(crate) trait EventHost<A: Copy + PartialEq, P: Copy + PartialEq> {
    fn route(&mut self) -> Route<'_, A, P>;
    fn deliver(&mut self, event: Event<A>) -> bool;
    fn pointer_input(&mut self, phase: Phase, event: PointerEvent) -> Pointer<A>;
    fn native_window(&self) -> Option<windows::Win32::Foundation::HWND> {
        None
    }
    fn prepare_press(&mut self) {}

    fn route_event(&mut self, event: Event<A>) -> bool {
        self.route_event_at(event, None)
    }

    fn route_event_at(&mut self, event: Event<A>, target: Option<crate::NodeId>) -> bool {
        let input = self.route().input;
        let layer = input.top_layer();
        let origin = match event {
            Event::Activate(action) => input.targets_for(action),
            _ => target,
        };
        match input.local_event(&event, origin) {
            EventResponse::Handled => return true,
            EventResponse::Emit(action) => {
                self.route_model(Event::Activate(action));
                return true;
            }
            EventResponse::Pass => {}
        }
        if layer.is_some() && event.page_input() {
            return !matches!(event, Event::Key { .. });
        }
        if let Event::Activate(action) = event {
            let used = input.activate_control_at(action, origin);
            // A choice can dismiss the layer and still reach the model.
            if used || layer != input.top_layer() {
                input.reactive().wake(Damage::Full);
            }
            if used {
                return true;
            }
        }
        self.route_model(event)
    }

    fn route_model(&mut self, event: Event<A>) -> bool {
        let runtime = self.route().input.reactive().clone();
        // Losing the native window can hide a hint or a modal surface.
        // An ignored key or focus notification needs no model redraw.
        let fallback = matches!(event, Event::Blur);
        runtime.window_event(|| self.deliver(event), fallback)
    }

    fn route_key(&mut self, key: Shortcut) -> Navigation<A> {
        if let Some(action) = self.route().input.shortcut_target(key) {
            self.route_event(Event::Activate(action));
            return Navigation::Activate(action);
        }
        let code = key.code;
        let crate::input::Modifiers { ctrl, shift, alt } = key.modifiers;
        if alt {
            if self.route().input.alt_key(code) {
                self.route().input.reactive().wake(Damage::Full);
                return Navigation::Handled;
            }
            return Navigation::Pass;
        }
        if self.route_event(Event::Key { code, ctrl, shift }) {
            return Navigation::Handled;
        }
        let mut route = self.route();
        let navigation = route.input.track_interaction(|input| {
            let navigation = input.navigate(code, shift);
            // A behavior can request focus directly. Keep the exact node
            // chosen by built-in navigation when commands are duplicated.
            match navigation {
                Navigation::Select(a) | Navigation::Focus(Some(a)) if input.focus != Some(a) => {
                    input.focus_action(a)
                }
                Navigation::Focus(None) => input.clear_focus(),
                _ => {}
            }
            navigation
        });
        match navigation {
            Navigation::Pass => {}
            Navigation::Handled => route.input.reactive().wake(Damage::Full),
            Navigation::Activate(action) => {
                self.route_event(Event::Activate(action));
            }
            Navigation::Set(action, value) => {
                self.route_event(Event::Set(action, value));
            }
            Navigation::Focus(_) | Navigation::Select(_) => {
                if let Navigation::Select(action) = navigation {
                    self.route_event(Event::Activate(action));
                }
                let mut route = self.route();
                if let Some(action) = route.input.focus
                    && let Some(index) = route.input.focused_index()
                {
                    route.reveal(index, action);
                }
                let action = route.input.focus;
                self.route_event(Event::Focus(action));
            }
            Navigation::Page(dir) => {
                route.scroll_to(*route.offset + dir as f32 * route.bar().page_step())
            }
            Navigation::Start => route.scroll_to(0.),
            Navigation::End => route.scroll_to(route.bar().limit),
        }
        navigation
    }

    fn apply_request(&mut self, index: usize, request: Request) -> Option<(Hit<A>, Request)> {
        self.route()
            .input
            .track_interaction(|i| i.apply_request(index, request, false))
    }

    fn route_request(&mut self, index: usize, request: Request) -> bool {
        let Some((hit, request)) = self.apply_request(index, request) else {
            return false;
        };
        self.route().reveal(index, hit.action);
        let action = hit.action;
        let event = match request {
            Request::Scroll | Request::TextScroll(..) => return true,
            Request::Activate => Event::Activate(action),
            Request::Focus => Event::Focus(Some(action)),
            Request::Set(value) => Event::Set(action, value),
            Request::Text(text) => Event::Text(action, text),
            Request::TextSelection(range, _) => Event::TextSelection(action, range),
        };
        let target = self.route().input.node_at(index);
        self.route_event_at(event, target);
        true
    }

    fn cancel_pointer(&mut self) {
        if let Some(mut event) = self.route().input.contact() {
            event.kind = PointerKind::Cancel;
            self.filter_pointer(event);
        }
        self.route()
            .input
            .track_interaction(WindowRuntime::cancel_capture);
    }

    fn finish_pointer(&mut self, event: PointerEvent) {
        self.route().input.track_interaction(|input| {
            input.cancel_capture();
            if event.device == PointerDevice::Touch {
                input.mouse_leave();
            }
        });
    }

    fn filter_pointer(&mut self, event: PointerEvent) -> bool {
        let route = self.route();
        let response = route.input.local_pointer(event, route.fixed);
        if let EventResponse::Emit(a) = response {
            self.route_model(Event::Activate(a));
        }
        !matches!(response, EventResponse::Pass)
    }

    fn route_pointer(&mut self, event: PointerEvent) -> Pointer<A> {
        if let Some(contact) = self.route().input.contact()
            && (event.id != contact.id || event.device != contact.device)
        {
            return Pointer::Idle;
        }
        if event.kind == PointerKind::Cancel {
            self.cancel_pointer();
            return Pointer::Idle;
        }
        let selection = self.route().input.selection_drag();
        if self.filter_pointer(event) {
            if event.kind == PointerKind::Up {
                self.finish_pointer(event);
            }
            return Pointer::Idle;
        }
        let Some(phase) = event.phase() else {
            return Pointer::Idle;
        };
        let (x, y) = event.position;
        let page_press = phase == Phase::Down && self.route().input.top_layer().is_none();
        if page_press {
            self.prepare_press();
        }
        let route = self.route();
        if phase != Phase::Down
            && let Some((id, previous)) = selection
        {
            if event.position != previous
                && route.input.focused_node() == Some(id)
                && let Some(action) = route.input.command(id)
            {
                self.route_event_at(
                    Event::PlaceCaret {
                        action,
                        x,
                        y,
                        extend: true,
                    },
                    Some(id),
                );
            }
            if phase == Phase::Up {
                self.finish_pointer(event);
            }
            return Pointer::Idle;
        }
        let had_focus =
            page_press && (route.input.focus.is_some() || route.input.text_caret().is_some());
        if page_press
            && let Some(id) = route.input.focused_node()
            && (route.input.text_caret().is_some() || route.input.is_editor(id))
            && route.input.target_at(x, y, route.fixed) == Some(id)
            && let Some(action) = route.input.command(id)
            && self.route_event(Event::PlaceCaret {
                action,
                x,
                y,
                extend: event.modifiers.shift,
            })
        {
            let hwnd = self.native_window();
            self.route().input.track_interaction(|input| {
                let captured = input.captured();
                input.start_selection(id, event);
                if let Some(hwnd) = hwnd
                    && event.device == PointerDevice::Mouse
                {
                    input.sync_native_capture(hwnd, phase, captured);
                }
            });
            return Pointer::Idle;
        }
        let previous_focus = page_press
            .then(|| self.route().input.focused_node())
            .flatten();
        let pressed = self.route().input.pressed_node();
        let result = self.pointer_input(phase, event);
        if phase == Phase::Down {
            self.route().input.start_gesture(event, false);
        }
        // Root and nested scrollbar grabs retain keyboard focus.
        if had_focus && self.route().input.focus.is_none() && !matches!(result, Pointer::Scroll(_))
        {
            self.route_event_at(Event::Focus(None), previous_focus);
        }
        match result {
            Pointer::Idle => {}
            Pointer::Scroll(offset) => self.route().scroll_to(offset),
            Pointer::Activate(action) => {
                self.route_event(Event::Activate(action));
            }
            Pointer::Set(action, value) => {
                self.route_event_at(Event::Set(action, value), pressed);
            }
            Pointer::Point(action, x, y) => {
                self.route_event_at(Event::Point(action, x, y), pressed);
            }
        }
        if phase == Phase::Up && event.device == PointerDevice::Touch {
            self.route()
                .input
                .track_interaction(WindowRuntime::mouse_leave);
        }
        result
    }
}
