use super::{Action, Painter};
use crate::{config::Config, desktop::Screen, mark::Bitmap};
use fluent_ui::draw::rect_f;
use fluent_ui::{ListItem, uia::Kind};

pub(super) fn content_height(c: &Config) -> f32 {
    112. + 68. * (crate::presets::COUNT + c.presets.len()) as f32
        + if c.presets.is_empty() { 0. } else { 36. }
}

impl Painter<'_, '_> {
    pub(super) fn presets(&mut self, c: &Config, m: &Screen, scroll: f32) {
        let t = |a, b| c.tr(a, b);
        let right = self.ui.right();
        self.ui.named_button(
            rect_f(right - 148., 17., 148., 32.),
            t("保存当前准星", "Save current"),
            Action::SavePreset,
            true,
            || (t("保存为预设", "Save preset").to_owned(), Kind::Button),
        );
        let builtins = crate::presets::builtins(c);
        let mut y = 61.;
        for (i, preset) in c.presets.iter().chain(&builtins).enumerate() {
            let custom = i < c.presets.len();
            if i == 0 || i == c.presets.len() {
                let title = if custom {
                    t("我的预设", "My presets")
                } else {
                    t("内置预设", "Built-in presets")
                };

                self.ui.section_title(y, title);
                y += 36.;
            }
            let tile = self.ui.list_item(
                y,
                ListItem {
                    name: &preset.name,
                    actions: custom.then_some([
                        (Action::RenamePreset(i), t("重命名", "Rename")),
                        (Action::DeletePreset(i), t("删除", "Delete")),
                    ]),
                    select: (Action::UsePreset(i), t("应用", "Apply")),
                    selected_label: t("使用中", "In use"),
                    selected: c.style == preset.style,
                },
            );
            if y + 64. >= scroll && y <= self.ui.height + scroll && self.ui.input.needs_paint(tile)
            {
                let b = Bitmap::render(&preset.style, m.width(), m.height());
                let zoom =
                    (40. * self.ui.scale / b.width.max(b.height) as f32).min(3. * self.ui.scale);
                self.mark_bitmap(
                    &b,
                    (tile.left + tile.right) / 2.,
                    (tile.top + tile.bottom) / 2.,
                    zoom,
                );
            }
            y += 68.;
        }
    }
}
