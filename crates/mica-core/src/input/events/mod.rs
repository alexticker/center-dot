//! Input scopes are a persistent chain per target. Wrapping a subtree adds one
//! registration, not one closure per descendant or a hit-test-only element.
mod pointer;
use super::{Activation, NodeId, WindowRuntime};
use crate::{Element, window::Event};
pub use pointer::{PointerDevice, PointerEvent, PointerKind};
use std::{num::NonZeroU32, ops::Range};

/// Returning `Emit` replaces the current event with an activation for the
/// remaining bubble handlers and the window. It never re-enters the target.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EventResponse<A> {
    Pass,
    Handled,
    Emit(A),
}

#[derive(Clone, Copy)]
pub struct RoutedEvent<'e, A> {
    /// Always the original target, including after a command was mapped.
    pub target: NodeId,
    pub event: &'e Event<A>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Modifiers {
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
}

/// A window-local accelerator. The virtual key and modifiers must match exactly.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shortcut {
    pub code: u32,
    pub modifiers: Modifiers,
}

impl Shortcut {
    pub const fn new(code: u32) -> Self {
        Self {
            code,
            modifiers: Modifiers {
                ctrl: false,
                shift: false,
                alt: false,
            },
        }
    }
    pub const fn ctrl(mut self) -> Self {
        self.modifiers.ctrl = true;
        self
    }
    pub const fn shift(mut self) -> Self {
        self.modifiers.shift = true;
        self
    }
    pub const fn alt(mut self) -> Self {
        self.modifiers.alt = true;
        self
    }
}

pub(super) type Link = Option<NonZeroU32>;
type EventHandler<A> = dyn Fn(RoutedEvent<'_, A>) -> EventResponse<A>;
type PointerHandler<A> = dyn Fn(NodeId, PointerEvent) -> EventResponse<A>;
enum Handler<A> {
    Event(Box<EventHandler<A>>),
    Pointer(Box<PointerHandler<A>>),
}

struct Listener<A> {
    context: crate::Context,
    parent: Link,
    capture: bool,
    handler: Handler<A>,
}

pub(super) struct Events<A> {
    pub(super) current: Link,
    listeners: Vec<Listener<A>>,
    shortcuts: Vec<(Shortcut, Range<usize>)>,
    scopes: Vec<Range<usize>>,
    has_capture: bool,
    has_pointer: bool,
    pub(super) gesture: Option<pointer::Gesture>,
}

impl<A> Default for Events<A> {
    fn default() -> Self {
        Self {
            current: None,
            listeners: Vec::new(),
            shortcuts: Vec::new(),
            scopes: Vec::new(),
            has_capture: false,
            has_pointer: false,
            gesture: None,
        }
    }
}

impl<A> Events<A> {
    pub(super) fn clear(&mut self) {
        self.current = None;
        self.listeners.clear();
        self.shortcuts.clear();
        self.scopes.clear();
        self.has_capture = false;
        self.has_pointer = false;
        // A captured gesture belongs to the retained target across passes.
    }
    pub(super) fn truncate(&mut self, start: usize) {
        self.shortcuts.retain(|(_, r)| r.end <= start);
        self.scopes.retain(|r| r.end <= start);
    }
    pub(super) fn traversal(&self, current: Option<usize>, len: usize) -> Range<usize> {
        // Wrappers finish inside-out, so the first match is innermost.
        current
            .and_then(|i| self.scopes.iter().find(|r| r.contains(&i)))
            .cloned()
            .unwrap_or(0..len)
    }
}

impl<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a> Element<'a, A, P> {
    fn listen(self, capture: bool, handler: Handler<A>) -> Self {
        self.scope(move |child, ui, area| {
            let events = &mut ui.input.events;
            let parent = events.current;
            events.has_capture |= capture;
            events.has_pointer |= matches!(handler, Handler::Pointer(_));
            events.listeners.push(Listener {
                context: crate::Context::current(),
                parent,
                capture,
                handler,
            });
            events.current = NonZeroU32::new(events.listeners.len() as u32);
            child.present(ui, area);
            ui.input.events.current = parent;
        })
    }

    /// Preview an event from the root towards its target. Handled events
    /// skip inner handlers, default control behavior and the application.
    pub fn capture_event(
        self,
        f: impl Fn(RoutedEvent<'_, A>) -> EventResponse<A> + 'static,
    ) -> Self {
        self.listen(true, Handler::Event(Box::new(f)))
    }
    /// Bubble an event from its target towards the root.
    pub fn on_event(self, f: impl Fn(RoutedEvent<'_, A>) -> EventResponse<A> + 'static) -> Self {
        self.listen(false, Handler::Event(Box::new(f)))
    }
    /// Handle activations locally. Return Pass to let the application see them.
    pub fn on_action(self, f: impl Fn(A) -> EventResponse<A> + 'static) -> Self {
        self.on_event(move |e| match *e.event {
            Event::Activate(action) => f(action),
            _ => EventResponse::Pass,
        })
    }
    pub fn map_action(self, f: impl Fn(A) -> A + 'static) -> Self {
        self.on_action(move |a| EventResponse::Emit(f(a)))
    }
    /// Preview pointer input in window DIPs before built-in interaction.
    pub fn capture_pointer(
        self,
        f: impl Fn(NodeId, PointerEvent) -> EventResponse<A> + 'static,
    ) -> Self {
        self.listen(true, Handler::Pointer(Box::new(f)))
    }
    pub fn on_pointer(
        self,
        f: impl Fn(NodeId, PointerEvent) -> EventResponse<A> + 'static,
    ) -> Self {
        self.listen(false, Handler::Pointer(Box::new(f)))
    }
    /// Activate the first enabled target in this subtree. A modal layer
    /// hides shortcuts in the underlying page.
    pub fn shortcut(self, shortcut: Shortcut) -> Self {
        self.scope(move |child, ui, area| {
            let start = ui.input.cursor();
            child.present(ui, area);
            let end = ui.input.cursor();
            if start < end {
                ui.input.events.shortcuts.push((shortcut, start..end));
            }
        })
    }
    /// Cycle Tab, Shift+Tab and grouped arrow navigation inside this
    /// subtree once a member holds focus. Programmatic focus may leave it.
    pub fn focus_scope(self) -> Self {
        self.scope(move |child, ui, area| {
            let start = ui.input.cursor();
            child.present(ui, area);
            let end = ui.input.cursor();
            if start < end {
                ui.input.events.scopes.push(start..end);
            }
        })
    }
}

#[derive(Clone, Copy)]
enum Payload<'e, A> {
    Event(&'e Event<A>),
    Pointer(PointerEvent),
}

impl<A: Copy> Listener<A> {
    fn call(&self, target: NodeId, payload: Payload<'_, A>) -> EventResponse<A> {
        self.context.run(|| match (&self.handler, payload) {
            (Handler::Event(f), Payload::Event(event)) => f(RoutedEvent { target, event }),
            (Handler::Pointer(f), Payload::Pointer(p)) => f(target, p),
            _ => EventResponse::Pass,
        })
    }
}

impl<A: Copy> Events<A> {
    fn capture(
        &self,
        link: Link,
        target: NodeId,
        payload: Payload<'_, A>,
    ) -> Result<(), (Link, EventResponse<A>)> {
        let Some(id) = link else {
            return Ok(());
        };
        let listener = &self.listeners[id.get() as usize - 1];
        self.capture(listener.parent, target, payload)?;
        if listener.capture {
            let response = listener.call(target, payload);
            if !matches!(response, EventResponse::Pass) {
                // An emitted action starts bubbling outside the intercepting
                // scope. It must not be seen by the original descendants.
                return Err((listener.parent, response));
            }
        }
        Ok(())
    }
    fn dispatch(
        &self,
        mut link: Link,
        target: NodeId,
        payload: Payload<'_, A>,
    ) -> EventResponse<A> {
        let mut result = EventResponse::Pass;
        if self.has_capture
            && let Err((parent, response)) = self.capture(link, target, payload)
        {
            link = parent;
            result = response;
        }
        while let Some(id) = link {
            let listener = &self.listeners[id.get() as usize - 1];
            link = listener.parent;
            if !listener.capture {
                let response = match result {
                    EventResponse::Handled => break,
                    EventResponse::Pass => listener.call(target, payload),
                    EventResponse::Emit(a) => {
                        listener.call(target, Payload::Event(&Event::Activate(a)))
                    }
                };
                if !matches!(response, EventResponse::Pass) {
                    result = response;
                }
            }
        }
        result
    }
}

impl<A: Copy + PartialEq, P: Copy + PartialEq> WindowRuntime<A, P> {
    pub(super) fn listener(&self, id: NodeId) -> Link {
        self.targets[self.index_of(id)?].listener
    }

    pub(crate) fn shortcut_target(&mut self, shortcut: Shortcut) -> Option<A> {
        let target = self.events.shortcuts.iter().find_map(|(key, range)| {
            if *key != shortcut {
                return None;
            }
            range
                .clone()
                .find_map(|i| self.active_control(self.node_at(i)?))
        })?;
        let action = target.hit.action;
        self.activation = Some(Activation::Node(target.id));
        Some(action)
    }

    pub(crate) fn local_event(&self, event: &Event<A>, origin: Option<NodeId>) -> EventResponse<A> {
        if self.events.listeners.is_empty() {
            return EventResponse::Pass;
        }
        let target = origin.or_else(|| match *event {
            Event::Set(a, _)
            | Event::Text(a, _)
            | Event::TextSelection(a, _)
            | Event::Point(a, ..)
            | Event::PlaceCaret { action: a, .. }
            | Event::Focus(Some(a)) => [
                self.pressed_node(),
                self.focused_node(),
                self.hovered_node(),
            ]
            .into_iter()
            .flatten()
            .find(|&id| self.command(id) == Some(a))
            .or_else(|| self.node_at(self.active_index(a)?)),
            Event::Activate(_) => self.active_trigger(),
            Event::Focus(None) | Event::Realize(..) => None,
            _ => self.focused_node(),
        });
        let Some(id) = target.filter(|id| self.can_open(*id) || Some(*id) == self.active_trigger())
        else {
            return EventResponse::Pass;
        };
        self.dispatch_local(id, Payload::Event(event))
    }

    fn dispatch_local(&self, id: NodeId, payload: Payload<'_, A>) -> EventResponse<A> {
        let Some(link) = self.listener(id) else {
            return EventResponse::Pass;
        };
        self.reactive()
            .batch(|| self.events.dispatch(Some(link), id, payload))
    }
}
