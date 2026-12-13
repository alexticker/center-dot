//! HSV spectrum and channel controls. The host supplies localized labels and
//! stable IDs, and may edit the same color through numeric or hex values.
use crate::{Ui, draw::*, input::Drag, rgb, uia::Kind};
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;

use super::model::hsv;
pub use super::model::{Channel, PickerColor};
#[derive(Default)]
pub struct Spectrum {
    hue: Option<f32>,
    pixels: Vec<u32>,
}
impl Spectrum {
    const SIDE: usize = 256;
    fn update(&mut self, hue: f32) {
        if self.hue == Some(hue) {
            return;
        }
        self.hue = Some(hue);
        self.pixels.resize(Self::SIDE * Self::SIDE, 0);
        let pure = hsv(hue, 1., 1.);
        // Tabulate the horizontal ramp once. The vertical axis only scales value.
        for x in 0..Self::SIDE {
            let ramp =
                [16, 8, 0].map(|shift| 255 - (255 - ((pure >> shift) & 255u32)) * x as u32 / 255);
            for y in 0..Self::SIDE {
                self.pixels[y * Self::SIDE + x] = ramp
                    .iter()
                    .fold(255, |n, c| (n << 8) | ((c * (255 - y as u32) + 127) / 255));
            }
        }
    }
}
impl<A: Copy + PartialEq, P: Copy + PartialEq> Ui<'_, A, P> {
    /// Combine with sliders for keyboard and assistive access to all HSV channels.
    pub fn color_spectrum(
        &mut self,
        r: D2D_RECT_F,
        id: A,
        label: &str,
        color: PickerColor,
        cache: &mut Spectrum,
    ) {
        self.input.register_control(r, id, Drag::Plane, || {
            (format!("{label} #{:08X}", color.argb()), Kind::Button)
        });
        cache.update(color.hue);
        let size = Spectrum::SIDE as i32;
        draw_pixels(self.rt, &cache.pixels, (size, size), r);
        let x = r.left + (r.right - r.left) * color.saturation;
        let y = r.top + (r.bottom - r.top) * (1. - color.value);
        stroke_rounded_rect(self.rt, r, 1., 1., self.pal.control_strong_border);
        for (rad, ink, stroke) in [(7., 0x000000, 3.), (7., 0xffffff, 2.)] {
            stroke_rounded_rect(
                self.rt,
                rect_f(x - rad, y - rad, 2. * rad, 2. * rad),
                rad,
                stroke,
                rgb(ink),
            );
        }
    }
    pub fn color_preview(&self, r: D2D_RECT_F, color: PickerColor) {
        let mut y = r.top;
        let mut row = 0;
        while y < r.bottom {
            let mut x = r.left;
            let mut i = row;
            while x < r.right {
                fill_rect(
                    self.rt,
                    rect_f(x, y, (r.right - x).min(10.), (r.bottom - y).min(10.)),
                    rgb(if i % 2 == 0 { 0xffffff } else { 0xd0d0d0 }),
                );
                i += 1;
                x += 10.;
            }
            row += 1;
            y += 10.;
        }
        let mut ink = rgb(color.argb());
        ink.a = color.alpha as f32 / 255.;
        fill_rect(self.rt, r, ink);
        stroke_rounded_rect(self.rt, r, 1., 1., self.pal.control_border);
    }
}

/// Stable actions for the spectrum, hex command and each model/channel.
pub struct PickerActions<A> {
    pub spectrum: A,
    pub hex: A,
    pub mode: fn(bool) -> A,
    pub channel: fn(Channel) -> A,
    pub swatch: fn(u32) -> A,
}
pub struct PickerLabels<'a> {
    pub spectrum: &'a str,
    pub model: &'a str,
    pub channel: fn(Channel) -> &'static str,
    pub swatches: &'a str,
    pub color: &'a str,
}
impl Default for PickerLabels<'static> {
    fn default() -> Self {
        Self {
            spectrum: "Saturation and brightness",
            model: "Color model",
            swatches: "Swatches",
            color: "Color",
            channel: |ch| match ch {
                Channel::Red => "Red",
                Channel::Green => "Green",
                Channel::Blue => "Blue",
                Channel::Alpha => "Alpha",
                Channel::Hue => "Hue",
                Channel::Saturation => "Saturation",
                Channel::Value => "Value",
            },
        }
    }
}
pub struct ColorPicker<'a, A> {
    pub color: PickerColor,
    pub hsv: bool,
    pub spectrum: &'a mut Spectrum,
    pub labels: PickerLabels<'a>,
    pub actions: PickerActions<A>,
    pub swatches: &'a [u32],
}
impl<A: Copy + PartialEq, P: Copy + PartialEq> Ui<'_, A, P> {
    /// A complete picker card. Allow 320 DIPs plus room for the swatch row.
    /// The host decides whether to open a native dialog for the hex command.
    pub fn color_picker(&mut self, top: f32, picker: ColorPicker<'_, A>) -> f32 {
        use crate::{
            layout::{Track, row},
            number::Slider,
        };
        let ui = self;
        let ColorPicker {
            color,
            spectrum,
            hsv,
            labels,
            actions,
            swatches,
        } = picker;
        let x = ui.left + 18.;
        let width = ui.card_width() - 36.;
        let outer = rect_f(ui.left, top, ui.card_width(), 496.);
        draw_fluent_card(ui.rt, outer, 0., false, ui.pal);
        let [field, sample] = row(
            rect_f(x, top + 18., width, 182.),
            16.,
            [Track::flex(1.), Track::fixed(114.)],
        );
        ui.color_spectrum(field, actions.spectrum, labels.spectrum, color, spectrum);
        ui.color_preview(rect_f(sample.left, sample.top, 114., 138.), color);
        ui.button(
            rect_f(sample.left, top + 168., 114., 32.),
            &format!("#{:08X}", color.argb()),
            actions.hex,
            false,
        );
        ui.label(
            labels.model,
            rect_f(x, top + 215., 136., 34.),
            14.,
            ui.pal.text_primary,
        );
        ui.segments(
            rect_f(ui.right() - 174., top + 216., 156., 32.),
            &[
                ("RGB", (actions.mode)(false)),
                ("HSV", (actions.mode)(true)),
            ],
            (actions.mode)(hsv),
        );
        let channels = if hsv { Channel::HSV } else { Channel::RGB };
        for (i, ch) in channels.into_iter().chain([Channel::Alpha]).enumerate() {
            let name = (labels.channel)(ch);
            let y = top + 264. + i as f32 * 41.;
            let value = color.channel(ch);
            ui.label(name, rect_f(x, y, 88., 26.), 14., ui.pal.text_primary);
            ui.slider(
                rect_f(x + 105., y + 3., width - 172., 20.),
                Slider {
                    name,
                    action: (actions.channel)(ch),
                    value,
                    bounds: (0, ch.max()),
                },
            );
            ui.centered(
                &value.to_string(),
                rect_f(ui.right() - 64., y, 46., 26.),
                14.,
                ui.pal.text_primary,
            );
        }
        ui.label(
            labels.swatches,
            rect_f(x, top + 436., 105., 40.),
            14.,
            ui.pal.text_primary,
        );
        ui.swatches(
            (ui.right() - 16., top + 428.),
            labels.color,
            swatches,
            color.argb() & 0xffffff,
            actions.swatch,
        );
        outer.bottom
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn spectrum_edges() {
        let mut s = Spectrum::default();
        s.update(240.);
        assert_eq!(s.pixels[0], 0xffffffff);
        assert_eq!(s.pixels[255], 0xff0000ff);
        assert_eq!(s.pixels.last(), Some(&0xff000000));
    }
}
