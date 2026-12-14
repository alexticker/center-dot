//! Stable UI Automation identifiers and actions for the settings and tray windows.
use super::{App, repaint};
use crate::ui::{Action, WindowRuntime};
use center_dot::config::Config;
use mica_fluent::uia::Request;
use windows::Win32::{Foundation::HWND, UI::Input::KeyboardAndMouse::SetFocus};

fn key(a: Action, c: &Config) -> String {
    match a {
        // Keep the automation IDs used by existing clients.
        Action::Setting(setting) => format!("{setting:?}"),
        Action::UsePreset(i) | Action::RenamePreset(i) | Action::DeletePreset(i)
            if i < c.presets.len() =>
        {
            format!("{a:?}-{}", c.presets[i].name)
        }
        _ => format!("{a:?}"),
    }
}

pub(super) fn publish(h: HWND, dpi: u32, runtime: &WindowRuntime, c: &Config) {
    runtime.publish(h, dpi, |a| key(a, c), Action::fixed);
}

impl App {
    pub(super) fn access(&mut self, h: HWND) {
        let previous_focus = self.runtime(h).focused_node();
        let request = if h == self.main {
            self.settings_runtime
                .take_focusing_request(h, |a| key(a, &self.cfg))
        } else {
            self.menu_runtime
                .take_focusing_request(h, |a| key(a, &self.cfg))
        };
        let Some((hit, request)) = request else {
            return;
        };
        let a = hit.action;
        if h == self.main {
            self.reveal_hit(hit);
        }
        if request == Request::Scroll {
            return;
        }
        if h == self.main {
            let replaces_edit = matches!(request, Request::Set(_))
                && matches!(a,Action::Number(f) if self.view.number.as_ref().is_some_and(|(e,_)|*e==f));
            self.finish_number(!replaces_edit);
        }
        match request {
            Request::Activate => {
                if !self.runtime(h).activate_control(a) {
                    self.action(a);
                }
            }
            Request::Set(value) => {
                if let Action::Slide(f) | Action::Number(f) = a {
                    self.set_field(f, value);
                    if previous_focus == self.runtime(h).focused_node() {
                        return;
                    }
                }
            }
            Request::Focus => {
                unsafe {
                    let _ = SetFocus(Some(h));
                }
                if matches!(a, Action::Number(_)) {
                    self.action(a);
                }
            }
            Request::Scroll
            | Request::TextScroll(..)
            | Request::Text(_)
            | Request::TextSelection(..) => {}
        }
        repaint(h);
    }
}

#[cfg(test)]
mod tests {
    use super::key;
    use crate::ui::{Action, SettingsState, ToggleSetting};
    use center_dot::config::Config;
    use mica_fluent::uia::Kind;

    #[test]
    fn settings_keep_stable_ids_across_languages_and_follow_the_current_value() {
        let mut c = Config {
            english: false,
            show_at_launch: false,
            auto_check_updates: true,
            ..Default::default()
        };
        let v = SettingsState::new(&c, true);
        for (setting, id, title, enabled) in [
            (ToggleSetting::Launch, "Launch", "开机自动启动", true),
            (
                ToggleSetting::StartShown,
                "StartShown",
                "启动时显示准星",
                false,
            ),
            (
                ToggleSetting::AutoCheck,
                "AutoCheck",
                "启动时检查更新",
                true,
            ),
        ] {
            let action = Action::Setting(setting);
            assert_eq!(key(action, &c), id);
            assert_eq!(
                setting.card(&c, &v).semantics(),
                (title, Kind::Toggle(enabled))
            );
        }
        c.english = true;
        c.show_at_launch = true;
        let action = Action::Setting(ToggleSetting::StartShown);
        assert_eq!(key(action, &c), "StartShown");
        assert_eq!(
            ToggleSetting::StartShown.card(&c, &v).semantics(),
            ("Show on startup", Kind::Toggle(true))
        );
    }
}
