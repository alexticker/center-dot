//! Color swatches, buttons and the inline picker.
pub(crate) mod model;
pub mod picker;
pub use crate::color_dialog::choose;
use crate::{WidgetContext, controls::flag, draw::*, motion::Track, rgb, uia::Kind};
use windows::Win32::Graphics::DirectWrite::DWRITE_TEXT_ALIGNMENT_TRAILING;
pub(crate) trait ColorControls<A, P>: Sized {
    fn swatches(
        &mut self,
        right: (f32, f32),
        label: &str,
        colors: &[u32],
        selected: u32,
        action: impl Fn(u32) -> A,
    );
    fn color_button(&mut self, y: f32, label: &str, color: u32, action: A);
}
impl<A: Copy + PartialEq, P: Copy + PartialEq> ColorControls<A, P> for WidgetContext<'_, A, P> {
    fn swatches(
        &mut self,
        (right, y): (f32, f32),
        label: &str,
        colors: &[u32],
        selected: u32,
        action: impl Fn(u32) -> A,
    ) {
        self.input
            .begin_region("swatches".into(), "", crate::uia::Container::Selection);
        let start = self.input.cursor();
        for (i, color) in colors.iter().copied().enumerate() {
            let x = right - colors.len() as f32 * 37. + 18. + i as f32 * 37.;
            let (hover, _) =
                self.input
                    .register(rect_f(x - 17., y + 10., 34., 36.), action(color), || {
                        (
                            format!("{label} #{color:06X}"),
                            Kind::Choice(selected == color),
                        )
                    });
            let r = rect_f(x - 10., y + 18., 20., 20.);
            fill_rounded_rect(self.rt, r, 10., rgb(color));
            stroke_rounded_rect(self.rt, r, 10., 1., self.pal.control_border);
            if selected == color || hover > 0. {
                stroke_rounded_rect(
                    self.rt,
                    rect_f(x - 13.5, y + 14.5, 27., 27.),
                    13.5,
                    1.6,
                    if selected == color {
                        self.pal.text_primary
                    } else {
                        self.pal.text_muted
                    },
                );
            }
        }
        self.input.finish_group(start, false);
        self.input.end_region();
    }
    fn color_button(&mut self, y: f32, label: &str, color: u32, action: A) {
        let cx = self.right() - 36.;

        let cy = y + 28.;
        let button = self
            .input
            .button_base(rect_f(cx - 104., cy - 19., 124., 38.), action, || {
                (format!("{label} #{color:06X}"), Kind::Button)
            });
        draw_text(
            self.rt,
            self.dw,
            &format!("#{color:06X}"),
            rect_f(cx - 104., cy - 14., 80., 28.),
            13.,
            WEIGHT_NORMAL,
            self.pal.text_secondary,
            DWRITE_TEXT_ALIGNMENT_TRAILING,
        );
        let circle = |r: f32| rect_f(cx - r, cy - r, r * 2., r * 2.);
        let press =
            self.input
                .motion
                .sample_node(button.node, Track::Press(action), flag(button.pressed));
        let radius = 10. + button.hover - 1.5 * press;
        fill_rounded_rect(self.rt, circle(radius), radius, rgb(color));
        stroke_rounded_rect(
            self.rt,
            circle(radius),
            radius,
            1.,
            self.pal.control_strong_border,
        );
        let mut ring = self.pal.text_primary;
        ring.a *= if self.input.custom_focus(action) {
            1.
        } else {
            button.hover * 0.65
        };
        if ring.a > 0. {
            stroke_rounded_rect(self.rt, circle(14.), 14., 1.5, ring);
        }
    }
}
