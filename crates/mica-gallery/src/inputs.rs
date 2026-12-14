//! Input examples and the profile-name prompt.
use super::{Action, Env, Gallery, View};
use mica_fluent::{
    dialog::{Prompt, prompt_validated},
    draw::draw_fluent_card,
    layout::Track,
    number::{NumberBox, NumberEdit},
    prelude::{IntoElement, Typography, button, column, settings_card, text},
    widget,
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

    pub(super) fn show(&self, env: &Env) -> View<'_> {
        self.content()
            .inset([env.left, Self::TOP, env.padding, 16.])
    }

    fn content(&self) -> View<'_> {
        use Action::*;
        let buttons = View::row(
            6.,
            [
                (Track::flex(1.), button("Add").accent().on_click(Add)),
                (Track::flex(1.), button("Reset").on_click(Clear)),
                (
                    Track::flex(1.),
                    button("Disabled").disabled().on_click(Disabled),
                ),
            ],
        );
        let volume = View::overlay([
            settings_card("Volume")
                .icon("\u{E767}")
                .compact()
                .width(0.)
                .content(View::empty()),
            widget::slider_number(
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
        .sized(0., mica_fluent::ROW);
        let language = widget::combo_box(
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
        column()
            .gap(4.)
            .child(widget::described_setting(
                "\u{E7C9}",
                "Buttons",
                format!("{} clicks", self.count),
                250.,
                buttons,
            ))
            .child(
                settings_card("Text input")
                    .icon("\u{E77B}")
                    .description(&self.profile)
                    .width(96.)
                    .content(button("Edit name").on_click(Rename)),
            )
            .child(volume.inset([0., 4., 0., 0.]))
            .child(
                settings_card("Text sample")
                    .icon("\u{E8C1}")
                    .compact()
                    .width(158.)
                    .content(language),
            )
            .child(widget::section_title("Typography").inset([0., 8., 0., 0.]))
            .child(self.typography())
            .into_element()
    }

    fn typography(&self) -> View<'_> {
        let sample = [
            "Mica Fluent  ·  系统设置",
            "System settings",
            "系统设置",
            "システム設定",
        ][self.sample];
        let rows = [
            ("Title", Typography::Title),
            ("Subtitle", Typography::Subtitle),
            ("Body", Typography::Body),
            ("Caption", Typography::Caption),
        ]
        .map(|(name, style)| {
            let line = |label: &'static str| {
                text(label)
                    .typography(style)
                    .single_line()
                    .into_element()
                    .sized(0., 36.)
            };
            View::row(
                6.,
                [
                    (Track::fixed(130.), line(name)),
                    (Track::flex(1.), line(sample)),
                ],
            )
        });
        View::overlay([
            View::canvas(|s, r| draw_fluent_card(s.rt, r, 0., false, s.pal)),
            column()
                .gap(4.)
                .children(rows)
                .into_element()
                .inset([18., 11., 11., 11.]),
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

    pub(super) fn compose(&mut self, event: &mica_fluent::primitives::text::Composition) -> bool {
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
