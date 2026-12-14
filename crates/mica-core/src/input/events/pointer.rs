use super::{EventResponse, Modifiers, NodeId, Payload, WindowRuntime};
use crate::input::Phase;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PointerDevice {
    #[default]
    Mouse,
    Touch,
    Pen,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PointerKind {
    Move,
    Down,
    Up,
    SecondaryDown,
    SecondaryUp,
    DoubleClick,
    /// Vertical distance in DIPs. Positive is down.
    Wheel(f32),
    /// Once the primary contact moves four DIPs, moves become drag
    /// notifications. Their argument is the original press position.
    DragStart((f32, f32)),
    Drag((f32, f32)),
    DragEnd((f32, f32)),
    Cancel,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PointerEvent {
    pub kind: PointerKind,
    pub device: PointerDevice,
    pub id: u32,
    pub position: (f32, f32),
    pub modifiers: Modifiers,
}

impl PointerEvent {
    pub fn mouse(kind: PointerKind, position: (f32, f32)) -> Self {
        Self {
            kind,
            position,
            device: PointerDevice::Mouse,
            id: 0,
            modifiers: Modifiers::default(),
        }
    }

    pub(crate) fn phase(self) -> Option<Phase> {
        match self.kind {
            PointerKind::Move => Some(Phase::Move),
            PointerKind::Down | PointerKind::DoubleClick => Some(Phase::Down),
            PointerKind::Up => Some(Phase::Up),
            _ => None,
        }
    }
}

pub(in crate::input) struct Gesture {
    down: PointerEvent,
    previous: (f32, f32),
    selecting: bool,
    dragging: bool,
    claimed: bool,
}

impl<A: Copy + PartialEq, P: Copy + PartialEq> WindowRuntime<A, P> {
    pub(crate) fn observes_pointer(&self) -> bool {
        self.events.has_pointer
    }
    pub(crate) fn is_editor(&self, id: NodeId) -> bool {
        self.index_of(id)
            .is_some_and(|i| self.targets[i].text_input)
    }
    pub(crate) fn selection_drag(&self) -> Option<(NodeId, (f32, f32))> {
        let gesture = self.events.gesture.as_ref()?;
        gesture
            .selecting
            .then_some((self.pressed_node()?, gesture.previous))
    }
    pub(crate) fn start_selection(&mut self, id: NodeId, event: PointerEvent) {
        if self.is_editor(id) && self.focused_node() == Some(id) {
            self.down = self.active_control(id).copied();
            self.start_gesture(event, true);
        }
    }
    pub(crate) fn start_gesture(&mut self, event: PointerEvent, selecting: bool) {
        if self.captured() {
            self.events.gesture = Some(Gesture {
                down: event,
                previous: event.position,
                selecting,
                dragging: false,
                claimed: false,
            });
        }
    }
    pub(crate) fn contact(&self) -> Option<PointerEvent> {
        Some(self.events.gesture.as_ref()?.down)
    }
    pub(crate) fn local_pointer(
        &mut self,
        mut event: PointerEvent,
        fixed: fn(A) -> bool,
    ) -> EventResponse<A> {
        use PointerKind::*;
        let mut claimed = false;
        let source = if matches!(event.kind, Move | Up | Cancel) {
            self.pressed_node()
        } else {
            None
        };
        if let Some(gesture) = &mut self.events.gesture {
            let origin = gesture.down.position;
            let (x, y) = event.position;
            gesture.previous = event.position;
            match event.kind {
                Move if source.is_some() && self.events.has_pointer => {
                    if gesture.dragging {
                        event.kind = Drag(origin);
                    } else if (x - origin.0).abs().max((y - origin.1).abs()) >= 4. {
                        gesture.dragging = true;
                        event.kind = DragStart(origin);
                    }
                    claimed = gesture.claimed;
                }
                Up | Cancel => {
                    if gesture.dragging && event.kind == Up {
                        event.kind = DragEnd(origin);
                        claimed = gesture.claimed;
                    }
                    self.events.gesture = None;
                }
                _ => {}
            }
        }
        let response = if self.events.has_pointer
            && let Some(id) = source.or_else(|| {
                let (x, y) = event.position;
                (!self.captured() && event.kind != Cancel)
                    .then(|| self.target_at(x, y, fixed))
                    .flatten()
            }) {
            self.dispatch_local(id, Payload::Pointer(event))
        } else {
            EventResponse::Pass
        };
        if !matches!(response, EventResponse::Pass)
            && matches!(event.kind, DragStart(_) | Drag(_))
            && let Some(gesture) = &mut self.events.gesture
        {
            // Once claimed, suppress built-in slider updates and the final click
            // even when a handler passes a later motion or release.
            gesture.claimed = true;
        }
        if claimed && matches!(response, EventResponse::Pass) {
            EventResponse::Handled
        } else {
            response
        }
    }
}
