use super::{Action, Env, LEFT, Node, View, toggle_labels};
use crate::config::{Config, Shortcut, ThemeMode};
use fluent_ui::draw::{rect_f, text_size};
use fluent_ui::{SettingsCard, ShortcutButtons, ToggleCard};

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

const SHORTCUT_WIDTH: f32 = 320.;

impl View {
    pub(super) fn general_height(&self, c: &Config, width: f32) -> f32 {
        60. + rows(c, self).height_for(width - LEFT - 24.) + 12.
    }
}
pub(super) fn general(env: &Env, c: &Config, v: &View) -> Node<'static> {
    let rows = rows(c, v);
    let height = rows.height_for(env.card_width());
    Node::overlay([
        Node::button(c.tr("退出应用", "Quit app"), Action::Exit, false).at(rect_f(
            env.right() - 105.,
            17.,
            105.,
            32.,
        )),
        rows.at(rect_f(env.left, 60., env.card_width(), height)),
    ])
}
fn rows(c: &Config, v: &View) -> Node<'static> {
    let t = |a, b| c.tr(a, b);
    let toggle = |setting: ToggleSetting| Node::toggle_row(setting.card(c, v), toggle_labels(c));
    let modes = [
        (t("跟随系统", "System"), Action::Theme(ThemeMode::System)),
        (t("浅色", "Light"), Action::Theme(ThemeMode::Light)),
        (t("深色", "Dark"), Action::Theme(ThemeMode::Dark)),
    ];
    let languages = [
        ("简体中文", Action::English(false)),
        ("English", Action::English(true)),
    ];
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

    let mut rows = vec![
        toggle(ToggleSetting::Launch),
        toggle(ToggleSetting::StartShown),
        Node::adaptive_setting(
            SettingsCard::new("\u{E790}", t("应用主题", "Appearance")),
            204.,
            Node::segments(modes, Action::Theme(c.theme)),
        ),
        Node::adaptive_setting(
            SettingsCard::new("\u{E774}", t("语言", "Language")),
            160.,
            Node::segments(languages, Action::English(c.english)),
        ),
        Node::adaptive_setting(
            SettingsCard::new("\u{E765}", t("显示 / 隐藏准星", "Toggle overlay")),
            SHORTCUT_WIDTH,
            Node::shortcut(ShortcutButtons {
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
            }),
        ),
    ];
    if !v.key_ok {
        let message = t(
            "快捷键已被占用或不受支持，请重新设置",
            "Shortcut unavailable. Choose another one.",
        );
        rows.push(Node::canvas(move |s, r| s.label(message, r, 12., s.pal.accent)).sized(0., 20.));
    }
    rows.extend([toggle(ToggleSetting::AutoCheck), update_card(c, v)]);
    Node::stack(4., rows)
}

fn update_card(c: &Config, v: &View) -> Node<'static> {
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

    let (label, action) = match &v.update {
        State::Available(_) => (t("更新并重启", "Update & restart"), Action::InstallUpdate),
        State::Checking | State::Downloading(_) => {
            (t("请稍候…", "Please wait…"), Action::CheckUpdate)
        }
        _ => (t("检查更新", "Check for updates"), Action::CheckUpdate),
    };

    let width = (text_size(label, 14., f32::INFINITY).width.ceil() + 24.).max(96.);
    let button = if matches!(v.update, State::Checking | State::Downloading(_)) {
        Node::disabled_action(label, action)
    } else {
        Node::button(label, action, action == Action::InstallUpdate)
    };
    Node::described_setting("\u{E946}", title, status, width, button)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shortcut_wrap_and_warning_share_the_scroll_extent() {
        let c = Config::default();
        let mut v = View::new(false);
        let normal = v.general_height(&c, 760.);
        let narrow = v.general_height(&c, 680.);
        assert_eq!(narrow, normal + 40.);
        v.key_ok = false;
        assert_eq!(v.general_height(&c, 680.), narrow + 24.);
    }
}
