//! Theme, animation and notification controls.
use super::{Action, Gallery, View};
use fluent_ui::{SettingsCard, ToggleLabels, window::Context};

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
    pub(super) fn height(&self) -> f32 {
        if self.advanced { 548. } else { 350. }
    }

    pub(super) fn show(&self, ui: &mut View<'_>) {
        use Action::*;
        let top = ui.setting(
            64.,
            SettingsCard::new("\u{E790}", "Appearance"),
            218.,
            |ui, r| {
                ui.segments(
                    r,
                    &[
                        ("System", Theme(0)),
                        ("Light", Theme(1)),
                        ("Dark", Theme(2)),
                    ],
                    Theme(self.theme),
                );
            },
        );
        ui.toggle_row(
            top + 4.,
            SettingsCard::new("\u{E7C1}", "Motion")
                .description("Respect the Windows animation setting")
                .toggle(Animate, self.animate),
            LABELS,
        );
        let top = ui.settings_expander(
            top + 76.,
            SettingsCard::new("\u{EA8F}", "Notifications")
                .description("Choose how you receive alerts"),
            Advanced,
            self.advanced,
            |ui, top| {
                for (i, title, a, v) in [
                    (0, "Desktop alerts", Alert, self.enabled),
                    (1, "Play a sound", Sound, self.sound),
                    (2, "Quiet hours", Quiet, self.quiet),
                ] {
                    ui.toggle_row(
                        top + 57. * i as f32,
                        SettingsCard::new("", title).compact().toggle(a, v),
                        LABELS,
                    );
                }
                top + 170.
            },
        );
        ui.setting_link(
            top + 12.,
            SettingsCard::new("\u{E2B1}", "Choose a color").description("Open the color picker"),
            Action::GoPicker,
        );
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
