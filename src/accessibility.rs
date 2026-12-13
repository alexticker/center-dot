use super::*;
use ui::{ColorTarget, Field};
use uia::{Kind, Node, Request};
use windows::Win32::UI::Input::KeyboardAndMouse::SetFocus;

fn field_name(f: Field, c: &Config) -> &'static str {
    let (zh, en) = match f {
        Field::Arm => ("单臂长度", "Arm length"),
        Field::Thickness => ("线宽", "Thickness"),
        Field::Gap => ("中心间隙", "Center gap"),
        Field::Diameter => ("中心点直径", "Center dot diameter"),
        Field::Size => ("尺寸", "Size"),
        Field::Opacity => ("不透明度", "Opacity"),
        Field::Outline => ("描边粗细", "Outline thickness"),
        Field::X => ("水平偏移", "Horizontal offset"),
        Field::Y => ("垂直偏移", "Vertical offset"),
    };
    c.tr(zh, en)
}

fn describe(a: Action, c: &Config, v: &View) -> (String, Kind) {
    use Action::*;
    use Kind::*;
    let t = |zh, en| c.tr(zh, en);
    let s = &c.style;
    let (label, kind) = match a {
        Page(p) => (
            match p {
                ui::Page::Mark => t("准星", "Crosshair"),
                ui::Page::Display => t("显示器", "Display"),
                ui::Page::Presets => t("预设", "Presets"),
                ui::Page::General => t("常规", "General"),
            },
            Choice(p == v.page),
        ),
        Show => (
            if v.visible {
                t("隐藏准星", "Hide crosshair")
            } else {
                t("显示准星", "Show crosshair")
            },
            Button,
        ),
        Open => (t("设置", "Settings"), Button),
        Exit => (t("退出应用", "Quit app"), Button),
        Zoom => (t("放大预览", "Zoom preview"), Toggle(v.zoom)),
        Background => (
            t("浅色预览背景", "Light preview background"),
            Toggle(v.light),
        ),
        Shape(shape) => (
            match shape {
                config::Shape::Dot => t("圆点", "Dot"),
                config::Shape::Ring => t("空心圆", "Ring"),
                config::Shape::Cross => t("十字", "Cross"),
                config::Shape::Bullseye => t("圆环加点", "Ring + dot"),
            },
            Choice(shape == s.shape),
        ),
        Color(rgb) => {
            return (
                format!("{} #{rgb:06X}", t("主色", "Color")),
                Choice(s.color == rgb),
            );
        }
        Picker(target) => {
            let (name, color) = match target {
                ColorTarget::Main => (t("自定义主色", "Custom color"), s.color),
                ColorTarget::Outline => (t("描边颜色", "Outline color"), s.outline_color),
                ColorTarget::Center => (
                    t("中心点颜色", "Center dot color"),
                    s.cross.dot_color.unwrap_or(s.color),
                ),
            };
            return (format!("{name} #{color:06X}"), Button);
        }
        ToggleT => (t("T 形", "T shape"), Toggle(s.cross.tee)),
        ToggleDot => (t("中心点", "Center dot"), Toggle(s.cross.dot)),
        ToggleOutline => (t("描边", "Outline"), Toggle(s.outline_enabled)),
        LinkColor => (
            t("跟随主色", "Match main color"),
            Toggle(s.cross.dot_color.is_none()),
        ),
        SavePreset => (t("保存为预设", "Save preset"), Button),
        UsePreset(i) | RenamePreset(i) | DeletePreset(i) => {
            let builtins = presets::builtins(c);
            if let Some(p) = c.presets.iter().chain(&builtins).nth(i) {
                let name = match a {
                    RenamePreset(_) => t("重命名", "Rename"),
                    DeletePreset(_) => t("删除", "Delete"),
                    _ => t("应用", "Apply"),
                };
                return (
                    format!("{} {}", name, p.name),
                    if matches!(a, UsePreset(_)) {
                        Choice(p.style == *s)
                    } else {
                        Button
                    },
                );
            }
            ("", Button)
        }
        Slide(f) => {
            let (lo, hi) = f.slider_bounds();
            (field_name(f, c), Slider(lo, hi, f.get(c).clamp(lo, hi)))
        }
        Number(f) => {
            let (lo, hi) = f.bounds();
            let value = v
                .number
                .as_ref()
                .filter(|(field, _)| *field == f)
                .map(|(_, e)| e.text.clone())
                .unwrap_or_else(|| f.get(c).to_string());
            (field_name(f, c), Edit(lo, hi, value))
        }
        Step(f, _) => (field_name(f, c), Button),
        Reset => (t("恢复默认", "Reset style"), Button),
        Monitor(d) => (
            if d < 0 {
                t("上一台显示器", "Previous display")
            } else {
                t("下一台显示器", "Next display")
            },
            Button,
        ),
        Center => (t("重新居中", "Recenter"), Button),
        Launch => (t("开机自动启动", "Launch at sign-in"), Toggle(v.launch)),
        StartShown => (
            t("启动时显示准星", "Show on startup"),
            Toggle(c.show_at_launch),
        ),
        AutoCheck => (
            t("启动时检查更新", "Check at launch"),
            Toggle(c.auto_check_updates),
        ),
        CheckUpdate => (t("检查更新", "Check for updates"), Button),
        InstallUpdate => (t("更新并重启", "Update & restart"), Button),
        Theme(mode) => (
            match mode {
                config::ThemeMode::Light => t("浅色", "Light"),
                config::ThemeMode::Dark => t("深色", "Dark"),
                config::ThemeMode::System => t("跟随系统", "System"),
            },
            Choice(mode == c.theme),
        ),
        English(e) => (
            if e { "English" } else { "简体中文" },
            Choice(e == c.english),
        ),
        Record => {
            return (
                format!(
                    "{} {}",
                    t("显示 / 隐藏准星", "Toggle overlay"),
                    if v.recording {
                        t("请按快捷键", "Press keys").into()
                    } else {
                        c.shortcut.map(Shortcut::label).unwrap_or_default()
                    }
                ),
                Button,
            );
        }
        ClearKey => (t("清除快捷键", "Clear shortcut"), Button),
        ResetKey => (t("恢复默认快捷键", "Reset shortcut"), Button),
    };
    (label.to_owned(), kind)
}

fn key(a: Action, c: &Config) -> String {
    match a {
        Action::UsePreset(i) | Action::RenamePreset(i) | Action::DeletePreset(i)
            if i < c.presets.len() =>
        {
            format!("{a:?}-{}", c.presets[i].name)
        }
        _ => format!("{a:?}"),
    }
}
pub fn publish(h: HWND, dpi: u32, input: &Input, c: &Config, v: &View, menu: bool) {
    uia::publish(h, dpi, || {
        input
            .hits
            .iter()
            .map(|hit| {
                let a = hit.action;
                let (label, kind) = describe(a, c, v);
                Node::new(
                    key(a, c),
                    label,
                    if menu { Kind::Menu } else { kind },
                    hit.area,
                    if a.fixed() { 0. } else { input.clip_top },
                    Some(a) == input.focus,
                )
            })
            .collect()
    })
}
impl App {
    pub(super) fn access(&mut self, h: HWND) {
        let Some((index, id, request)) = uia::take(h) else {
            return;
        };
        let Some(hit) = self.input(h).hits.get(index).copied() else {
            return;
        };
        let a = hit.action;
        if key(a, &self.cfg) != id {
            return;
        }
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
        self.input(h).focus = Some(a);
        match request {
            Request::Activate => self.action(a),
            Request::Set(value) => {
                if let Action::Slide(f) | Action::Number(f) = a {
                    f.set(&mut self.cfg, value);
                    self.changed();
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
            Request::Scroll => {}
        }
        repaint(h);
    }
}
