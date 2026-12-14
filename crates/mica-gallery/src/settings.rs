//! Theme, animation and notification controls.
use super::{Action, Env, Gallery, View};
use mica_fluent::{
    SettingsCard, ToggleLabels,
    prelude::{IntoElement, column, settings_card},
    widget,
    window::Context,
};

const LABELS: ToggleLabels<'_> = ToggleLabels {
    on: "On",
    off: "Off",
};

pub(super) struct Settings {
    theme: usize,
    animate: bool,
    pub enabled: bool,
    pub advanced: bool,
    pub sound: bool,
    pub quiet: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: 0,
            animate: true,
            enabled: true,
            advanced: true,
            sound: true,
            quiet: false,
        }
    }
}

impl Settings {
    const TOP: f32 = 64.;

    pub(super) fn show(&self, env: &Env) -> View<'_> {
        self.cards().inset([env.left, Self::TOP, env.padding, 16.])
    }

    fn cards(&self) -> View<'_> {
        use Action::*;
        let choices = widget::segments(
            [
                ("System", Theme(0)),
                ("Light", Theme(1)),
                ("Dark", Theme(2)),
            ],
            Theme(self.theme),
        );
        let notifications = [
            ("Desktop alerts", Alert, self.enabled),
            ("Play a sound", Sound, self.sound),
            ("Quiet hours", Quiet, self.quiet),
        ]
        .map(|(title, id, checked)| {
            widget::toggle_row(
                SettingsCard::new("", title).compact().toggle(id, checked),
                LABELS,
            )
        });
        column()
            .gap(4.)
            .child(
                settings_card("Appearance")
                    .icon("\u{E790}")
                    .width(218.)
                    .content(choices),
            )
            .child(widget::toggle_row(
                SettingsCard::new("\u{E7C1}", "Motion")
                    .description("Respect the Windows animation setting")
                    .toggle(Animate, self.animate),
                LABELS,
            ))
            .child(widget::settings_expander(
                SettingsCard::new("\u{EA8F}", "Notifications")
                    .description("Choose how you receive alerts"),
                Advanced,
                self.advanced,
                column().gap(1.).children(notifications).into_element(),
            ))
            .child(
                widget::setting_link(
                    SettingsCard::new("\u{E2B1}", "Choose a color")
                        .description("Open the color picker"),
                    GoPicker,
                )
                .inset([0., 8., 0., 0.]),
            )
            .into_element()
    }

    pub(super) fn set_theme(&mut self, c: &mut Context<Gallery>, n: usize) {
        self.theme = n;
        c.set_theme(match n {
            1 => Some(false),
            2 => Some(true),
            _ => None,
        });
    }

    pub(super) fn toggle_animation(&mut self, c: &mut Context<Gallery>) {
        self.animate = !self.animate;
        c.animate = self.animate;
    }
}
