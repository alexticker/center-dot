//! Theme, animation and notification controls.
use super::{Action, Env, Gallery, View};
use fluent_ui::{SettingsCard, ToggleLabels, draw::rect_f, window::Context};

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

    pub(super) fn height(&self, width: f32) -> f32 {
        Self::TOP + self.cards().height_for(width) + 16.
    }

    pub(super) fn show(&self, env: &Env) -> View<'_> {
        let cards = self.cards();
        let width = env.card_width();
        let height = cards.height_for(width);
        cards.at(rect_f(env.left, Self::TOP, width, height))
    }

    fn cards(&self) -> View<'_> {
        use Action::*;
        let choices = View::segments(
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
            View::toggle_row(
                SettingsCard::new("", title).compact().toggle(id, checked),
                LABELS,
            )
        });
        View::stack(
            4.,
            [
                View::setting(SettingsCard::new("\u{E790}", "Appearance"), 218., choices),
                View::toggle_row(
                    SettingsCard::new("\u{E7C1}", "Motion")
                        .description("Respect the Windows animation setting")
                        .toggle(Animate, self.animate),
                    LABELS,
                ),
                View::settings_expander(
                    SettingsCard::new("\u{EA8F}", "Notifications")
                        .description("Choose how you receive alerts"),
                    Advanced,
                    self.advanced,
                    View::stack(1., notifications),
                ),
                View::setting_link(
                    SettingsCard::new("\u{E2B1}", "Choose a color")
                        .description("Open the color picker"),
                    GoPicker,
                )
                .inset([0., 8., 0., 0.]),
            ],
        )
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
