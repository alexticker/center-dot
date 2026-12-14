//! Color-picker state and host-owned hexadecimal input.
use super::{Action, Env, Gallery, View};
use fluent_ui::{
    dialog::{Prompt, prompt_validated},
    draw::rect_f,
    picker::{Channel, ColorPicker, PickerActions, PickerColor, Spectrum},
    window::Context,
};

const COLORS: [u32; 8] = [
    0xe74856, 0xff8c00, 0xfcc000, 0x10893e, 0x008575, 0x0067c0, 0x744da9, 0xc239b3,
];

pub(super) struct Picker {
    pub color: PickerColor,
    pub hsv: bool,
    spectrum: Spectrum,
}
impl Default for Picker {
    fn default() -> Self {
        Self {
            color: PickerColor::from_argb(0xff0067c0),
            hsv: false,
            spectrum: Spectrum::default(),
        }
    }
}

impl Picker {
    pub(super) const HEIGHT: f32 = 580.;

    pub(super) fn show(&mut self, env: &Env) -> View<'_> {
        View::color_picker(ColorPicker {
            color: self.color,
            hsv: self.hsv,
            spectrum: &mut self.spectrum,
            labels: Default::default(),
            swatches: &COLORS,
            actions: PickerActions {
                spectrum: Action::Spectrum,
                hex: Action::Hex,
                mode: Action::Mode,
                channel: Action::Channel,
                swatch: Action::Swatch,
            },
        })
        .at(rect_f(env.left, 64., env.card_width(), Self::HEIGHT - 64.))
    }

    pub(super) fn swatch(&mut self, rgb: u32) {
        self.color = PickerColor::from_argb((self.color.argb() & 0xff000000) | rgb)
    }

    pub(super) fn adjust_spectrum(&mut self, code: u32) {
        let ch = if matches!(code, 37 | 39) {
            Channel::Saturation
        } else {
            Channel::Value
        };
        let delta = if matches!(code, 37 | 40) { -1 } else { 1 };
        self.color.set_channel(ch, self.color.channel(ch) + delta);
    }

    pub(super) fn edit_hex(&self, c: &mut Context<Gallery>) {
        let mut color = self.color;
        let dark = c.palette.is_dark;
        c.modal(
            move |owner| {
                prompt_validated(
                    owner,
                    Prompt {
                        title: "Edit color",
                        label: "Hex color (AARRGGBB or RRGGBB)",
                        initial: &format!("#{:08X}", color.argb()),
                        accept: "Apply",
                        cancel: "Cancel",
                        limit: 9,
                    },
                    dark,
                    move |text| {
                        let mut tmp = color;
                        if tmp.parse_hex(text) {
                            Ok(())
                        } else {
                            Err("Use six or eight hexadecimal digits.".into())
                        }
                    },
                )
            },
            move |app, value| {
                if let Some(s) = value
                    && color.parse_hex(&s)
                {
                    app.picker.color = color;
                }
            },
        );
    }
}
