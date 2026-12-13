use super::{Action, LEFT, Painter, View, toggle_labels};
use crate::config::{Config, Shortcut, ThemeMode};
use fluent_ui::draw::{WEIGHT_NORMAL, measure_text, rect_f};
use fluent_ui::{SettingsCard, ShortcutButtons, ToggleCard, layout::Stack, settings::CARD_HEIGHT};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToggleSetting {
    Launch,
    StartShown,
    AutoCheck,
}

impl ToggleSetting {
    pub fn card(self, c: &Config, v: &View) -> ToggleCard<'static, Action> {
        let t = |zh, en| c.tr(zh, en);
        let action = Action::Setting(self);
        match self {
            Self::Launch => SettingsCard::new("\u{E945}", t("开机自动启动", "Launch at sign-in"))
                .toggle(action, v.launch),
            Self::StartShown => {
                SettingsCard::new("\u{E890}", t("启动时显示准星", "Show on startup"))
                    .toggle(action, c.show_at_launch)
            }
            Self::AutoCheck => {
                SettingsCard::new("\u{E72C}", t("启动时检查更新", "Check at launch"))
                    .description(t(
                        "仅检查正式版本，安装前会先询问",
                        "Check for stable releases. You choose when to install.",
                    ))
                    .toggle(action, c.auto_check_updates)
            }
        }
    }
}

// Use the same measured positions for rendering and for the scrollbar.
const SHORTCUT_WIDTH: f32 = 320.;
struct GeneralLayout {
    launch: f32,
    startup: f32,
    appearance: f32,
    language: f32,
    shortcut: f32,
    warning: f32,
    auto_check: f32,
    update: f32,
    bottom: f32,
}
impl GeneralLayout {
    fn new(card_width: f32, key_ok: bool) -> Self {
        let mut stack = Stack::new(60., 4.);
        let shortcut_height = shortcut_card("").height_for(card_width, SHORTCUT_WIDTH);
        Self {
            launch: stack.push(CARD_HEIGHT),
            startup: stack.push(CARD_HEIGHT),
            appearance: stack.push(CARD_HEIGHT),
            language: stack.push(CARD_HEIGHT),
            shortcut: stack.push(shortcut_height),
            warning: stack.push(if key_ok { 0. } else { 20. }),
            auto_check: stack.push(CARD_HEIGHT),
            update: stack.push(CARD_HEIGHT),
            bottom: stack.bottom() + 12.,
        }
    }
}
fn shortcut_card(title: &str) -> SettingsCard<'_> {
    SettingsCard::new("\u{E765}", title)
}
impl View {
    pub(super) fn general_height(&self, width: f32) -> f32 {
        GeneralLayout::new(width - LEFT - 24., self.key_ok).bottom
    }
}
impl Painter<'_, '_> {
    fn toggle_row(&mut self, y: f32, setting: ToggleSetting, c: &Config, v: &View) {
        self.ui.toggle_row(y, setting.card(c, v), toggle_labels(c));
    }
    pub(super) fn general(&mut self, c: &Config, v: &View) {
        let t = |a, b| c.tr(a, b);
        let rows = GeneralLayout::new(self.ui.card_width(), v.key_ok);
        self.toggle_row(rows.launch, ToggleSetting::Launch, c, v);
        self.toggle_row(rows.startup, ToggleSetting::StartShown, c, v);
        let modes = [
            (t("跟随系统", "System"), Action::Theme(ThemeMode::System)),
            (t("浅色", "Light"), Action::Theme(ThemeMode::Light)),
            (t("深色", "Dark"), Action::Theme(ThemeMode::Dark)),
        ];
        self.ui.setting(
            rows.appearance,
            SettingsCard::new("\u{E790}", t("应用主题", "Appearance")),
            self.ui.segments_width(&modes).max(204.),
            |ui, area| ui.segments(area, &modes, Action::Theme(c.theme)),
        );
        let languages = [
            ("简体中文", Action::English(false)),
            ("English", Action::English(true)),
        ];
        self.ui.setting(
            rows.language,
            SettingsCard::new("\u{E774}", t("语言", "Language")),
            self.ui.segments_width(&languages).max(160.),
            |ui, area| ui.segments(area, &languages, Action::English(c.english)),
        );
        let key = if v.recording {
            t("请按快捷键…", "Press keys…").to_string()
        } else {
            c.shortcut
                .map(Shortcut::label)
                .unwrap_or_else(|| t("设置快捷键", "Set shortcut").to_string())
        };
        let record_name = format!(
            "{} {}",
            t("显示 / 隐藏准星", "Toggle overlay"),
            if v.recording {
                t("请按快捷键", "Press keys").to_owned()
            } else {
                c.shortcut.map(Shortcut::label).unwrap_or_default()
            }
        );
        self.ui.setting(
            rows.shortcut,
            shortcut_card(t("显示 / 隐藏准星", "Toggle overlay")),
            SHORTCUT_WIDTH,
            |ui, area| {
                ui.shortcut_buttons_in(
                    area,
                    ShortcutButtons {
                        recording: v.recording,
                        record: (Action::Record, &key, &record_name),
                        clear: (
                            Action::ClearKey,
                            t("清除", "Clear"),
                            t("清除快捷键", "Clear shortcut"),
                        ),
                        reset: (
                            Action::ResetKey,
                            t("恢复默认", "Reset"),
                            t("恢复默认快捷键", "Reset shortcut"),
                        ),
                    },
                )
            },
        );
        if !v.key_ok {
            self.ui.label(
                t(
                    "快捷键已被占用或不受支持，请重新设置",
                    "Shortcut unavailable. Choose another one.",
                ),
                rect_f(self.ui.left, rows.warning, self.ui.card_width(), 20.),
                12.,
                self.ui.pal.accent,
            );
        }
        self.ui.button(
            rect_f(self.ui.right() - 105., 17., 105., 32.),
            t("退出应用", "Quit app"),
            Action::Exit,
            false,
        );
        self.toggle_row(rows.auto_check, ToggleSetting::AutoCheck, c, v);
        self.update_card(c, v, rows.update);
    }

    fn update_card(&mut self, c: &Config, v: &View, y: f32) {
        use crate::update::{ARCH, Error, State, VERSION};
        let t = |a, b| c.tr(a, b);
        let status = match &v.update {
            State::Idle => t("从 GitHub 获取正式版本", "Stable releases on GitHub").into(),
            State::Unpublished => t("暂无正式版本", "No stable releases yet").into(),
            State::Checking => t("正在检查更新…", "Checking for updates…").into(),
            State::Current => t("已是最新版本", "You're up to date").into(),
            State::Available(pkg) => format!("{} {}", t("发现新版本", "Update available"), pkg.tag),
            State::Downloading(percent) => format!("{} {percent}%", t("正在下载", "Downloading")),
            State::Failed(e) => match e {
                Error::Network => t("网络连接失败，请重试", "Connection failed. Try again."),
                Error::RateLimit => t(
                    "GitHub 请求过多，请稍后重试",
                    "GitHub rate limit reached. Try later.",
                ),
                Error::NoAsset | Error::Missing => t(
                    "缺少适用于此系统的安装文件",
                    "No compatible download found.",
                ),
                Error::Invalid => t("版本信息无效", "Invalid release data."),
                Error::Checksum => t(
                    "无法验证文件，已停止更新",
                    "Verification failed. Update stopped.",
                ),
                Error::Install => t(
                    "更新失败，请检查目录写入权限",
                    "Update failed. Check folder permissions.",
                ),
            }
            .into(),
        };
        let title = format!("CenterDot v{VERSION} ({ARCH})");
        let card = SettingsCard::new("\u{E946}", &title).description(&status);
        let (label, action) = match &v.update {
            State::Available(_) => (t("更新并重启", "Update & restart"), Action::InstallUpdate),
            State::Checking | State::Downloading(_) => {
                (t("请稍候…", "Please wait…"), Action::CheckUpdate)
            }
            _ => (t("检查更新", "Check for updates"), Action::CheckUpdate),
        };
        let width = (measure_text(self.ui.dw, label, 14., WEIGHT_NORMAL).0.ceil() + 24.).max(96.);
        self.ui.setting(y, card, width, |ui, r| {
            if matches!(v.update, State::Checking | State::Downloading(_)) {
                ui.disabled_action(r, label, action);
            } else {
                ui.button(r, label, action, action == Action::InstallUpdate);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shortcut_wrap_and_warning_share_the_scroll_extent() {
        let normal = GeneralLayout::new(544., true);
        let narrow = GeneralLayout::new(464., true);
        let warning = GeneralLayout::new(464., false);
        assert_eq!(narrow.shortcut, normal.shortcut);
        assert_eq!(narrow.auto_check, normal.auto_check + 40.);
        assert_eq!(warning.bottom, narrow.bottom + 24.);
        assert_eq!(warning.bottom, warning.update + CARD_HEIGHT + 12.);
    }
}
