use super::{Action, Element, ViewContext};
use crate::platform::Screen;
use center_dot::{
    config::{Config, Style},
    mark::{Bitmap, presets},
};
use mica_core::{Key, prelude::IntoElement, prelude::column};
use mica_fluent::{ListItem, prelude::button, widget};

fn thumbnail(index: usize, style: Style, screen: &Screen, scale: f32) -> Element<'static> {
    let (w, h) = (screen.width(), screen.height());
    Element::component(
        Key("presets.thumbnail", index as u64),
        |_| None,
        move |cache: &mut Option<(Style, Bitmap)>| {
            Element::canvas(move |s, tile| {
                // An insertion can give this slot a different style. A monitor
                // change can alter the raster's pixel alignment independently.
                cache.take_if(|(previous, image)| {
                    *previous != style
                        || (image.width, image.height) != Bitmap::dimensions(&style, w, h)
                });
                let (_, image) = cache.get_or_insert_with(|| {
                    let image = Bitmap::render(&style, w, h);
                    (style, image)
                });
                let zoom = (40. * scale / image.width.max(image.height) as f32).min(3. * scale);
                super::mark_bitmap(
                    s,
                    scale,
                    image,
                    (tile.left + tile.right) / 2.,
                    (tile.top + tile.bottom) / 2.,
                    zoom,
                );
            })
        },
    )
}

pub(super) fn presets(env: &ViewContext, c: &Config, m: &Screen) -> Element<'static> {
    let t = |a, b| c.tr(a, b);
    let save = button(t("保存当前准星", "Save current"))
        .name(t("保存为预设", "Save preset"))
        .accent()
        .on_click(Action::SavePreset);
    let mut rows = Vec::new();
    let builtins = presets::builtins(c);
    for (i, preset) in c.presets.iter().chain(&builtins).enumerate() {
        let custom = i < c.presets.len();
        if i == 0 || i == c.presets.len() {
            let title = if custom {
                t("我的预设", "My presets")
            } else {
                t("内置预设", "Built-in presets")
            };
            rows.push(widget::caption(title, 14., env.pal.text_secondary).inset([0., 5., 0., 5.]));
        }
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
            thumbnail(i, preset.style.clone(), m, env.scale),
        ));
    }
    column()
        .child(super::title_action(save))
        .child(column().gap(4.).children(rows))
        .into_element()
        .inset([env.left, 0., env.padding, 12.])
}
