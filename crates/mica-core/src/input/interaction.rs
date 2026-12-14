//! Shared interaction state and animation sampling for custom skins.
use crate::{
    NodeId, WindowRuntime,
    accessibility::Kind,
    input::{Drag, fraction},
    motion::Track,
    runtime::{Identity, InputRole},
};
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F as Rect;

#[derive(Debug, Clone, Copy)]
pub struct ButtonState {
    pub node: NodeId,
    pub hover: f32,
    pub pressed: bool,
}
impl ButtonState {
    pub(super) fn feedback(self) -> (f32, bool) {
        (self.hover, self.pressed)
    }
}
#[derive(Debug, Clone, Copy)]
pub struct ToggleState {
    pub button: ButtonState,
    pub position: f32,
    pub press: f32,
}
#[derive(Debug, Clone, Copy)]
pub struct SliderState {
    pub button: ButtonState,
    pub fraction: f32,
    pub press: f32,
}

impl<A: Copy + PartialEq, P: Copy + PartialEq> WindowRuntime<A, P> {
    pub(super) fn interaction(
        &mut self,
        area: Rect,
        action: A,
        drag: Drag,
        describe: impl FnOnce() -> (String, Kind),
    ) -> ButtonState {
        self.add(
            Identity::Control(action, drag.role()),
            area,
            action,
            Some(drag),
            |_| describe(),
        )
    }

    /// Wrap calls in a keyed scope for reorderable controls sharing a command.
    pub fn button_base(
        &mut self,
        area: Rect,
        action: A,
        describe: impl FnOnce() -> (String, Kind),
    ) -> ButtonState {
        self.interaction(area, action, Drag::Click, describe)
    }

    /// Shared by switches, checkboxes, radio buttons and segmented selectors.
    pub fn toggle_base(
        &mut self,
        area: Rect,
        action: A,
        checked: bool,
        describe: impl FnOnce() -> (String, Kind),
    ) -> ToggleState {
        let button = self.add(
            Identity::Control(action, InputRole::Toggle),
            area,
            action,
            Some(Drag::Click),
            |_| describe(),
        );
        self.toggle_state(button, action, checked)
    }

    pub(crate) fn toggle_state(
        &mut self,
        button: ButtonState,
        action: A,
        checked: bool,
    ) -> ToggleState {
        let position = self.motion.sample_node(
            button.node,
            Track::Position(action),
            u8::from(checked) as f32,
        );
        let press = self.motion.sample_node(
            button.node,
            Track::Press(action),
            u8::from(button.pressed) as f32,
        );
        ToggleState {
            button,
            position,
            press,
        }
    }

    /// The hit area includes the thumb radius. The backing value may exceed
    /// the visible range, for example when shared with a numeric editor.
    pub fn slider_base(
        &mut self,
        area: Rect,
        action: A,
        name: &str,
        value: i32,
        (lo, hi): (i32, i32),
        geometry: crate::input::SliderGeometry,
    ) -> SliderState {
        let value = value.clamp(lo, hi);
        let button = self.interaction(area, action, Drag::Slider(lo, hi, value, geometry), || {
            (name.to_owned(), Kind::Slider(lo, hi, value))
        });
        self.slider_state(button, action, value, (lo, hi))
    }

    pub(crate) fn slider_state(
        &mut self,
        button: ButtonState,
        action: A,
        value: i32,
        (lo, hi): (i32, i32),
    ) -> SliderState {
        let press = self.motion.sample_node(
            button.node,
            Track::SliderPress(action),
            u8::from(button.pressed) as f32,
        );
        SliderState {
            button,
            fraction: fraction(value, (lo, hi)),
            press,
        }
    }
}
