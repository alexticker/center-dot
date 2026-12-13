//! Input examples and the profile-name prompt.
use super::{Action, Gallery, View};
use fluent_ui::{
    SettingsCard,
    dialog::{Prompt, prompt_validated},
    draw::*,
    layout::{Track, row},
    number::{NumberBox, NumberEdit},
    window::Context,
};

pub(super) struct Inputs {
    pub count: u32,
    volume: i32,
    pub sample: usize,
    edit: Option<NumberEdit>,
    profile: String,
}

impl Default for Inputs {
    fn default() -> Self {
        Self {
            count: 0,
            volume: 45,
            sample: 0,
            edit: None,
            profile: "Studio".into(),
        }
    }
}

impl Inputs {
    pub(super) const HEIGHT: f32 = 572.;

    pub(super) fn show(&self, ui: &mut View<'_>) {
        use Action::*;
        let top = ui.setting(
            64.,
            SettingsCard::new("\u{E7C9}", "Buttons").description(&format!("{} clicks", self.count)),
            250.,
            |ui, r| {
                let [a, b, c] = row(r, 6., [Track::flex(1.); 3]);
                ui.button(a, "Add", Add, true);
                ui.button(b, "Reset", Clear, false);
                ui.disabled_action(c, "Disabled", Disabled);
            },
        );
        let top = ui.setting(
            top + 4.,
            SettingsCard::new("\u{E77B}", "Text input").description(&self.profile),
            96.,
            |ui, r| {
                ui.button(r, "Edit name", Rename, false);
            },
        );
        ui.row(top + 8., "\u{E767}", "Volume");
        ui.slider_number(
            top + 8.,
            Slider,
            (0, 100),
            NumberBox {
                action: Number,
                name: "Volume",
                value: self.volume,
                bounds: (0, 100),
                unit: "%",
                edit: self.edit.as_ref(),
            },
        );
        let top = ui.setting(
            top + 68.,
            SettingsCard::new("\u{E8C1}", "Text sample").compact(),
            158.,
            |ui, r| {
                ui.combo_box(
                    r,
                    "Text sample",
                    Language,
                    &[
                        ("Multilingual", Sample(0)),
                        ("English", Sample(1)),
                        ("简体中文", Sample(2)),
                        ("日本語", Sample(3)),
                    ],
                    Sample(self.sample),
                );
            },
        );
        ui.section_title(top + 12., "Typography");
        let y = top + 50.;
        draw_fluent_card(
            ui.rt,
            rect_f(ui.left, y, ui.card_width(), 178.),
            0.,
            false,
            ui.pal,
        );
        for (label, size, weight, dy) in [
            ("Title", 28., WEIGHT_SEMIBOLD, 10.),
            ("Subtitle", 20., WEIGHT_SEMIBOLD, 54.),
            ("Body", 14., WEIGHT_NORMAL, 94.),
            ("Caption", 12., WEIGHT_NORMAL, 130.),
        ] {
            draw_text(
                ui.rt,
                ui.dw,
                label,
                rect_f(ui.left + 18., y + dy, 130., 36.),
                size,
                weight,
                ui.pal.text_primary,
                ALIGN_LEFT,
            );
            draw_text(
                ui.rt,
                ui.dw,
                [
                    "Fluent UI  ·  系统设置",
                    "System settings",
                    "系统设置",
                    "システム設定",
                ][self.sample],
                rect_f(ui.left + 154., y + dy, ui.card_width() - 165., 36.),
                size,
                weight,
                ui.pal.text_primary,
                ALIGN_LEFT,
            );
        }
    }

    pub(super) fn begin_edit(&mut self) {
        self.edit = Some(NumberEdit::new(self.volume));
    }

    pub(super) fn finish(&mut self, save: bool) {
        if let Some(edit) = self.edit.take() {
            self.volume = edit.finish(self.volume, (0, 100), save);
        }
    }

    pub(super) fn set_volume(&mut self, value: i32) {
        self.finish(false);
        self.volume = value.clamp(0, 100);
    }

    pub(super) fn editing(&self) -> bool {
        self.edit.is_some()
    }

    pub(super) fn compose(&mut self, event: &fluent_ui::primitives::text::Composition) -> bool {
        let Some(edit) = &mut self.edit else {
            return false;
        };
        edit.composition(event, (0, 100));
        true
    }

    pub(super) fn place_caret(&mut self, x: f32, extend: bool) -> bool {
        self.edit
            .as_mut()
            .is_some_and(|edit| edit.place_caret(x, extend))
    }

    pub(super) fn type_character(&mut self, ch: char) {
        if let Some(e) = &mut self.edit {
            e.character(ch, (0, 100));
        }
    }

    /// Return None when no editor has focus, and pass Tab on to the window.
    pub(super) fn edit_key(&mut self, code: u32, ctrl: bool, shift: bool) -> Option<bool> {
        let result =
            self.edit
                .as_mut()?
                .handle_key_modifiers(code, ctrl, shift, self.volume, (0, 100));
        Some(result.dispatch(|save| self.finish(save)))
    }

    pub(super) fn rename(&self, c: &mut Context<Gallery>) {
        let name = self.profile.clone();
        let dark = c.palette.is_dark;
        c.modal(
            move |owner| {
                prompt_validated(
                    owner,
                    Prompt {
                        title: "Edit name",
                        label: "Profile name",
                        initial: &name,
                        accept: "Save",
                        cancel: "Cancel",
                        limit: 32,
                    },
                    dark,
                    |s| {
                        if s.trim().is_empty() {
                            Err("Enter a name.".into())
                        } else {
                            Ok(())
                        }
                    },
                )
            },
            |app, v| {
                if let Some(s) = v {
                    app.inputs.profile = s;
                }
            },
        );
    }
}
