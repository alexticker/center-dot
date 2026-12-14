//! Input examples and the profile-name prompt.
use super::{Action, Env, Gallery, View};
use fluent_ui::{
    SettingsCard,
    dialog::{Prompt, prompt_validated},
    draw::*,
    layout::Track,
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
    const TOP: f32 = 64.;

    pub(super) fn height(&self, width: f32) -> f32 {
        Self::TOP + self.content().height_for(width) + 16.
    }

    pub(super) fn show(&self, env: &Env) -> View<'_> {
        let content = self.content();
        let width = env.card_width();
        let height = content.height_for(width);
        content.at(rect_f(env.left, Self::TOP, width, height))
    }

    fn content(&self) -> View<'_> {
        use Action::*;
        let buttons = View::row(
            6.,
            [
                (Track::flex(1.), View::button("Add", Add, true)),
                (Track::flex(1.), View::button("Reset", Clear, false)),
                (Track::flex(1.), View::disabled_action("Disabled", Disabled)),
            ],
        );
        let volume = View::overlay([
            View::setting(
                SettingsCard::new("\u{E767}", "Volume").compact(),
                0.,
                View::empty(),
            ),
            View::slider_number(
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
            ),
        ])
        .sized(0., fluent_ui::ROW);
        let language = View::combo_box(
            "Text sample",
            Language,
            [
                ("Multilingual", Sample(0)),
                ("English", Sample(1)),
                ("简体中文", Sample(2)),
                ("日本語", Sample(3)),
            ],
            Sample(self.sample),
        );
        View::stack(
            4.,
            [
                View::described_setting(
                    "\u{E7C9}",
                    "Buttons",
                    format!("{} clicks", self.count),
                    250.,
                    buttons,
                ),
                View::setting(
                    SettingsCard::new("\u{E77B}", "Text input").description(&self.profile),
                    96.,
                    View::button("Edit name", Rename, false),
                ),
                volume.inset([0., 4., 0., 0.]),
                View::setting(
                    SettingsCard::new("\u{E8C1}", "Text sample").compact(),
                    158.,
                    language,
                ),
                View::section_title("Typography").inset([0., 8., 0., 0.]),
                self.typography(),
            ],
        )
    }

    fn typography(&self) -> View<'_> {
        let sample = [
            "Fluent UI  ·  系统设置",
            "System settings",
            "系统设置",
            "システム設定",
        ][self.sample];
        let rows = [
            ("Title", 28., WEIGHT_SEMIBOLD),
            ("Subtitle", 20., WEIGHT_SEMIBOLD),
            ("Body", 14., WEIGHT_NORMAL),
            ("Caption", 12., WEIGHT_NORMAL),
        ]
        .map(|(name, size, weight)| {
            let text = |label: &'static str| {
                View::canvas(move |s, r| {
                    draw_text(
                        s.rt,
                        s.dw,
                        label,
                        r,
                        size,
                        weight,
                        s.pal.text_primary,
                        ALIGN_LEFT,
                    );
                })
                .sized(0., 36.)
            };
            View::row(
                6.,
                [
                    (Track::fixed(130.), text(name)),
                    (Track::flex(1.), text(sample)),
                ],
            )
        });
        View::overlay([
            View::canvas(|s, r| draw_fluent_card(s.rt, r, 0., false, s.pal)),
            View::stack(4., rows).inset([18., 11., 11., 11.]),
        ])
        .sized(0., 178.)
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
