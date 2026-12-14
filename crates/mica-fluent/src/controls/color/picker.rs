//! HSV spectrum and channel controls. The host supplies localized labels and
//! stable IDs, and may edit the same color through numeric or hex values.
use crate::{WidgetContext, draw::*, input::Drag, rgb, uia::Kind};
use crate::{
    controls::buttons::ButtonsControls, controls::color::ColorControls,
    controls::number::NumberControls, controls::settings::segments::SegmentsControls,
};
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

pub(crate) trait PickerControls<A, P>: Sized {
    fn color_spectrum(
        &mut self,
        r: D2D_RECT_F,
        id: A,
        label: &str,
        color: PickerColor,
        cache: &mut Spectrum,
    );
    fn color_preview(&self, r: D2D_RECT_F, color: PickerColor);
}
impl<A: Copy + PartialEq, P: Copy + PartialEq> PickerControls<A, P> for WidgetContext<'_, A, P> {
    /// Combine with sliders for keyboard and assistive access to all HSV channels.
    fn color_spectrum(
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
    fn color_preview(&self, r: D2D_RECT_F, color: PickerColor) {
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
/// Shared geometry for the inline picker and its containing scroll viewport.
struct PickerLayout {
    swatch_columns: usize,
    swatch_y: f32,
    height: f32,
    stacked: bool,
    model: f32,
    channel_y: f32,
    pitch: f32,
    control: f32,
    sample: f32,
}
impl PickerLayout {
    fn new(width: f32, labels: &PickerLabels<'_>, count: usize) -> Self {
        let inner = (width - 36.).max(0.);
        let control = crate::style::control_height();
        let sample = (114. * crate::style::text_scale()).min(inner * 0.6);
        let stacked = inner
            < label_width(labels.model, 14., WEIGHT_NORMAL) + 184. * crate::style::text_scale()
            || inner < label_width(labels.swatches, 14., WEIGHT_NORMAL) + 24. + count as f32 * 37.
            || crate::style::text_scale() > 1.3;
        let model = 215.;
        let channel_y = model
            + if stacked {
                control * 2. + 16.
            } else {
                control + 17.
            };
        let pitch = control + if stacked { 32. } else { 9. };
        let swatch_columns = ((inner / 37.) as usize).max(1);
        let swatch_y = channel_y + 4. * pitch + if stacked { control } else { 0. };
        let rows = count.max(1).div_ceil(swatch_columns);
        Self {
            control,
            sample,
            model,
            channel_y,
            pitch,
            stacked,
            swatch_y,
            swatch_columns,
            height: swatch_y + 68. + (rows - 1) as f32 * 42.,
        }
    }
}

impl<A> ColorPicker<'_, A> {
    pub fn height_for(&self, width: f32) -> f32 {
        PickerLayout::new(width, &self.labels, self.swatches.len()).height
    }
}

pub(crate) trait ColorPickerControls<A, P>: Sized {
    fn color_picker(&mut self, top: f32, picker: ColorPicker<'_, A>) -> f32;
}
impl<A: Copy + PartialEq, P: Copy + PartialEq> ColorPickerControls<A, P>
    for WidgetContext<'_, A, P>
{
    /// A complete picker card. Allow 320 DIPs plus room for the swatch row.
    /// The host decides whether to open a native dialog for the hex command.
    fn color_picker(&mut self, top: f32, picker: ColorPicker<'_, A>) -> f32 {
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
        let width = (ui.content_width() - 36.).max(0.);
        let layout = PickerLayout::new(ui.content_width(), &labels, swatches.len());
        let outer = rect_f(ui.left, top, ui.content_width(), layout.height);
        draw_fluent_card(ui.rt, outer, 0., false, ui.pal);
        let [field, sample] = row(
            rect_f(x, top + 18., width, 182.),
            16.,
            [Track::flex(1.), Track::fixed(layout.sample)],
        );
        ui.color_spectrum(field, actions.spectrum, labels.spectrum, color, spectrum);
        ui.color_preview(
            rect_f(
                sample.left,
                sample.top,
                layout.sample,
                170. - layout.control,
            ),
            color,
        );
        ui.button(
            rect_f(
                sample.left,
                top + 200. - layout.control,
                layout.sample,
                layout.control,
            ),
            &format!("#{:08X}", color.argb()),
            actions.hex,
            false,
        );
        ui.label(
            labels.model,
            rect_f(
                x,
                top + layout.model,
                if layout.stacked { width } else { width - 166. },
                layout.control,
            ),
            14.,
            ui.pal.text_primary,
        );
        ui.segments(
            rect_f(
                if layout.stacked { x } else { ui.right() - 174. },
                top + layout.model
                    + if layout.stacked {
                        layout.control + 4.
                    } else {
                        0.
                    },
                if layout.stacked { width } else { 156. },
                layout.control,
            ),
            &[
                ("RGB", (actions.mode)(false)),
                ("HSV", (actions.mode)(true)),
            ],
            (actions.mode)(hsv),
        );
        let channels = if hsv { Channel::HSV } else { Channel::RGB };
        for (i, ch) in channels.into_iter().chain([Channel::Alpha]).enumerate() {
            let name = (labels.channel)(ch);
            let y = top + layout.channel_y + i as f32 * layout.pitch;
            let label_width = if layout.stacked {
                (width - 66.).max(0.)
            } else {
                88.
            };
            let value = color.channel(ch);
            ui.label(
                name,
                rect_f(x, y, label_width, layout.control - 6.),
                14.,
                ui.pal.text_primary,
            );
            ui.slider(
                if layout.stacked {
                    rect_f(x + 9., y + layout.control + 3., (width - 18.).max(0.), 20.)
                } else {
                    rect_f(x + 105., y + 3., (width - 172.).max(0.), 20.)
                },
                Slider {
                    name,
                    action: (actions.channel)(ch),
                    value,
                    bounds: (0, ch.max()),
                },
            );
            ui.centered(
                &value.to_string(),
                rect_f(ui.right() - 78., y, 60., layout.control - 6.),
                14.,
                ui.pal.text_primary,
            );
        }
        ui.label(
            labels.swatches,
            rect_f(
                x,
                top + layout.swatch_y + if layout.stacked { -layout.control } else { 8. },
                width,
                layout.control + 8.,
            ),
            14.,
            ui.pal.text_primary,
        );
        for (row, chunk) in swatches.chunks(layout.swatch_columns).enumerate() {
            ui.keyed(crate::Key("picker.swatches", row as u64), |row_ui| {
                row_ui.swatches(
                    (
                        row_ui.right() - 16.,
                        top + layout.swatch_y + row as f32 * 42.,
                    ),
                    labels.color,
                    chunk,
                    color.argb() & 0xffffff,
                    actions.swatch,
                );
            });
        }
        outer.bottom
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Element, testing::TestApp};

    fn column(spectrum: &mut Spectrum) -> Element<'_, u32> {
        let picker = crate::widget::color_picker(ColorPicker {
            color: PickerColor::from_argb(0xff336699),
            hsv: false,
            spectrum,
            labels: Default::default(),
            actions: PickerActions {
                spectrum: 1,
                hex: 2,
                mode: |v| 3 + u32::from(v),
                channel: |ch| 10 + ch as u32,
                swatch: |v| v,
            },
            swatches: &[
                0x884422, 0x007711, 0x443355, 0x662288, 0xff8844, 0x008833, 0x0066dd, 0x778811,
            ],
        });
        Element::stack(8., [picker, crate::widget::button("Apply", 99, true)])
    }

    #[test]
    fn natural_height_includes_all_channels_and_the_next_button() {
        let mut spectrum = Spectrum::default();
        assert_eq!(column(&mut spectrum).height_for(600.), 536.);
        let mut app = TestApp::with_model(600., 900., spectrum, |s, _| column(s), |_, _| false);
        let last = |app: &TestApp<u32, Spectrum>| {
            (0..).map_while(|i| app.runtime().get(i)).last().unwrap()
        };
        assert_eq!(last(&app).area.top, 504.);
        assert_eq!(app.click(80., 520.), Some(99));
        app.resize(248., 900.);
        let narrow = column(&mut app.model).height_for(248.);
        assert!(narrow > 536.);
        assert_eq!(last(&app).area.bottom, narrow);
        let scaled = crate::style::with_text_scale(2., || column(&mut app.model).height_for(248.));
        assert!(scaled > narrow);
        let mut palette = crate::theme::standard(false, crate::rgb(0x0066cc));
        palette.text_scale = 2.;
        app.theme(palette, 144);
        assert_eq!(last(&app).area.bottom, scaled);
    }

    #[test]
    fn spectrum_edges() {
        let mut s = Spectrum::default();
        s.update(240.);
        assert_eq!(s.pixels[0], 0xffffffff);
        assert_eq!(s.pixels[255], 0xff0000ff);
        assert_eq!(s.pixels.last(), Some(&0xff000000));
    }
}
