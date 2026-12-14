//! Fluent painting for primitives. These methods never register controls.
//! [crate::Element] combines drawing with input and accessibility.
pub mod draw;

pub use crate::controls::buttons::ButtonsPaint;
pub use crate::controls::feedback::progress::ProgressPaint;
pub use crate::controls::selection::SelectionPaint;
pub use crate::controls::toggle::TogglePaint;
use crate::{
    Surface,
    draw::{draw_fluent_button, draw_fluent_slider, draw_fluent_toggle_animated},
    input::{ButtonState, SliderState, ToggleState},
    tokens::SLIDER_GEOMETRY,
};
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F as Rect;

pub trait FluentPaint {
    fn paint_button(&self, area: Rect, label: &str, accent: bool, state: ButtonState);
    fn paint_toggle(&self, area: Rect, label: &str, state: ToggleState);
    fn paint_slider_area(&self, area: Rect, state: SliderState);
    fn paint_slider(&self, track: Rect, state: SliderState);
}
impl FluentPaint for Surface<'_> {
    fn paint_button(&self, area: Rect, label: &str, accent: bool, state: ButtonState) {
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
    fn paint_toggle(&self, area: Rect, label: &str, state: ToggleState) {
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
    /// Use the complete interaction rectangle supplied to [crate::WindowRuntime::slider_base].
    fn paint_slider_area(&self, area: Rect, state: SliderState) {
        self.paint_slider(SLIDER_GEOMETRY.track(area), state);
    }

    /// Use the travel of the thumb center. The rail extends beyond both ends.
    fn paint_slider(&self, track: Rect, state: SliderState) {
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Hit, draw::rect_f};

    #[test]
    fn slider_area_and_value_mapping_share_thumb_endpoints() {
        let area = rect_f(37., 19., 210., 32.);
        let track = SLIDER_GEOMETRY.track(area);
        let hit = Hit { area, action: () };
        for (x, value) in [
            (track.left, -100),
            ((track.left + track.right) * 0.5, 0),
            (track.right, 100),
        ] {
            assert_eq!(SLIDER_GEOMETRY.value(hit.area, x, (-100, 100)), value);
        }
        let narrow = SLIDER_GEOMETRY.track(rect_f(37., 19., 10., 32.));
        assert_eq!((narrow.left, narrow.right), (42., 42.));
    }
}
