use super::*;
use crate::WindowRuntime;
use crate::runtime::Identity;

pub(crate) struct Target<'a, A, P> {
    input: &'a mut WindowRuntime<A, P>,
    action: A,
    button: ButtonState,
}

impl<A: Copy + PartialEq, P: Copy + PartialEq> Interaction for Target<'_, A, P> {
    fn button(&self) -> ButtonState {
        self.button
    }

    fn toggle(&mut self, checked: bool) -> ToggleState {
        self.input.toggle_state(self.button, self.action, checked)
    }

    fn slider(&mut self, value: i32, range: (i32, i32)) -> SliderState {
        self.input
            .slider_state(self.button, self.action, value, range)
    }
}

pub(crate) fn project<A: Copy + PartialEq, P: Copy + PartialEq>(
    input: &mut WindowRuntime<A, P>,
    action: A,
    area: Rect,
    identity: Identity<A>,
    mode: Option<Drag>,
    describe: impl FnOnce() -> (String, Kind),
) -> Target<'_, A, P> {
    let button = input.register_leaf(identity, area, action, mode, describe);
    Target {
        input,
        action,
        button,
    }
}
