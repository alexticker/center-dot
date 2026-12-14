//! Interaction and semantic state, independent of a drawing surface or theme.
//! A custom skin can reuse these primitives with its own visuals.
mod number;
pub(crate) mod search;
pub mod text;
pub use number::{EditResult, NumberEdit};
pub use search::SearchBox;
pub use text::{Composition, TextEdit};

use crate::{
    NodeId, WindowRuntime,
    accessibility::Kind,
    input::{Drag, fraction},
    motion::Track,
};
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F as Rect;

/// Page Up/Down and the advertised UIA LargeChange must agree. Keep
/// arithmetic wide for ranges spanning the entire signed 32-bit domain.
pub(crate) fn range_step(lo: i32, hi: i32) -> i32 {
    ((i64::from(hi) - i64::from(lo)) / 10).max(1) as i32
}

#[derive(Debug, Clone, Copy)]
pub struct ButtonState {
    pub node: NodeId,
    pub hover: f32,
    pub pressed: bool,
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
    fn interaction(
        &mut self,
        area: Rect,
        action: A,
        drag: Drag,
        describe: impl FnOnce() -> (String, Kind),
    ) -> ButtonState {
        let index = self.cursor();
        let (hover, pressed) = self.register_control(area, action, drag, describe);
        let node = self.node_at(index).expect("just registered");
        ButtonState {
            node,
            hover,
            pressed,
        }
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
        let button = self.button_base(area, action, describe);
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
