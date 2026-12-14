use super::{Action, Env, Node};
use crate::{config::Config, desktop::Screen, mark::Bitmap};
use mica_fluent::{
    ListItem,
    draw::rect_f,
    prelude::{IntoElement, button, column},
    widget,
};

pub(super) fn presets(env: &Env, c: &Config, m: &Screen) -> Node<'static> {
    let t = |a, b| c.tr(a, b);
    let save = button(t("保存当前准星", "Save current"))
        .name(t("保存为预设", "Save preset"))
        .accent()
        .on_click(Action::SavePreset)
        .at(rect_f(env.right() - 148., 17., 148., 32.));
    let mut rows = Vec::new();
    let builtins = crate::presets::builtins(c);
    let (width, height, scale) = (m.width(), m.height(), env.scale);
    for (i, preset) in c.presets.iter().chain(&builtins).enumerate() {
        let custom = i < c.presets.len();
        if i == 0 || i == c.presets.len() {
            let title = if custom {
                t("我的预设", "My presets")
            } else {
                t("内置预设", "Built-in presets")
            };
            rows.push(widget::caption(title, 14., env.pal.text_secondary).sized(0., 32.));
        }
        let style = preset.style.clone();
        let thumbnail = Node::canvas(move |s, tile| {
            let b = Bitmap::render(&style, width, height);
            let zoom = (40. * scale / b.width.max(b.height) as f32).min(3. * scale);
            super::mark_bitmap(
                s,
                scale,
                &b,
                (tile.left + tile.right) / 2.,
                (tile.top + tile.bottom) / 2.,
                zoom,
            );
        });
        rows.push(widget::list_item(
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
            thumbnail,
        ));
    }
    Node::overlay([
        save,
        column()
            .gap(4.)
            .children(rows)
            .into_element()
            .inset([env.left, 61., env.padding, 12.]),
    ])
}
