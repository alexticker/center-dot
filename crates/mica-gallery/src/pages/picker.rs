//! Color-picker state and host-owned hexadecimal input.
use crate::{Action, Gallery, View};
use mica_core::{dialog::Prompt, dialog::prompt_validated, window::Context};
use mica_fluent::{
    picker::Channel, picker::ColorPicker, picker::PickerActions, picker::PickerColor,
    picker::Spectrum, widget,
};

const COLORS: [u32; 8] = [
    0xe74856, 0xff8c00, 0xfcc000, 0x10893e, 0x008575, 0x0067c0, 0x744da9, 0xc239b3,
];

pub(crate) struct Picker {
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
    pub(crate) fn show(&mut self) -> View<'_> {
        widget::color_picker(ColorPicker {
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
    }

    pub(crate) fn swatch(&mut self, rgb: u32) {
        self.color = PickerColor::from_argb((self.color.argb() & 0xff000000) | rgb)
    }

    pub(crate) fn adjust_spectrum(&mut self, code: u32) {
        let ch = if matches!(code, 37 | 39) {
            Channel::Saturation
        } else {
            Channel::Value
        };
        let delta = if matches!(code, 37 | 40) { -1 } else { 1 };
        self.color.set_channel(ch, self.color.channel(ch) + delta);
    }

    pub(crate) fn edit_hex(&self, c: &mut Context<Gallery>) {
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
