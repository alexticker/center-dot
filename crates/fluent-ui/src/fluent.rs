//! Fluent painting for primitives. These methods never register controls.
//! The convenience methods on [crate::Ui] combine both steps.
pub use crate::{Surface, Ui};
use crate::{
    draw::{draw_fluent_button, draw_fluent_slider, draw_fluent_toggle_animated},
    primitives::{ButtonState, SliderState, ToggleState},
    tokens::SLIDER_THUMB_INSET,
};
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F as Rect;

impl Surface<'_> {
    pub fn paint_button(&self, area: Rect, label: &str, accent: bool, state: ButtonState) {
        draw_fluent_button(
            self.rt,
            self.dw,
            area,
            label,
            accent,
            state.hover,
            state.pressed,
            self.pal,
        );
    }
    pub fn paint_toggle(&self, area: Rect, label: &str, state: ToggleState) {
        draw_fluent_toggle_animated(
            self.rt,
            self.dw,
            area,
            label,
            state.position,
            state.button.hover,
            state.press,
            self.pal,
        );
    }
    /// Use the complete interaction rectangle supplied to [crate::Input::slider_base].
    pub fn paint_slider_area(&self, area: Rect, state: SliderState) {
        self.paint_slider(slider_track(area), state);
    }

    /// Use the travel of the thumb center. The rail extends beyond both ends.
    pub fn paint_slider(&self, track: Rect, state: SliderState) {
        draw_fluent_slider(
            self.rt,
            track,
            state.fraction,
            state.button.hover,
            state.press,
            self.pal,
            None,
        );
    }
}

fn slider_track(area: Rect) -> Rect {
    let inset = SLIDER_THUMB_INSET.min((area.right - area.left).max(0.) * 0.5);
    Rect {
        left: area.left + inset,
        right: area.right - inset,
        ..area
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Hit, draw::rect_f};

    #[test]
    fn slider_area_and_value_mapping_share_thumb_endpoints() {
        let area = rect_f(37., 19., 210., 32.);
        let track = slider_track(area);
        let hit = Hit { area, action: () };
        for (x, value) in [
            (track.left, -100),
            ((track.left + track.right) * 0.5, 0),
            (track.right, 100),
        ] {
            assert_eq!(hit.slider_value(x, (-100, 100)), value);
        }
        let narrow = slider_track(rect_f(37., 19., 10., 32.));
        assert_eq!((narrow.left, narrow.right), (42., 42.));
    }
}
