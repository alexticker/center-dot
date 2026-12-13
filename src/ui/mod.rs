//! Settings shell, tray menu and the shared preview surface.
mod crosshair;
mod display;
mod fields;
mod general;
mod presets;
mod preview;
mod state;
pub use fields::Field;
pub use general::ToggleSetting;
pub use state::{Action, ColorTarget, Hit, Input, Page, View};

use crate::{
    config::{Config, Shortcut},
    desktop::{Screen, selected},
    mark::Bitmap,
};
use fluent_ui::{
    Icon, NavItem, PageLayout, ToggleLabels, Ui,
    draw::{draw_pixels, rect_f},
    popup::{MenuItem, Popup},
    rgb,
};

pub const WIDTH: i32 = 760;
// Fits the General page even when the shortcut editor wraps at minimum width.
pub const HEIGHT: i32 = 612;
// Preserve the preview proportions at existing window sizes.
const PREVIEW_BASE_HEIGHT: f32 = 540.;
pub const MIN_WIDTH: i32 = 680;
pub const MIN_HEIGHT: i32 = 340;
pub const MENU: Popup = Popup::menu(206, 3, 1, 3, 1);

fn toggle_labels(c: &Config) -> ToggleLabels<'static> {
    ToggleLabels {
        on: c.tr("开", "On"),
        off: c.tr("关", "Off"),
    }
}
pub const LEFT: f32 = 192.;
pub struct Painter<'b, 'a> {
    pub ui: &'b mut Ui<'a, Action, Page>,
}
impl Painter<'_, '_> {
    fn mark_bitmap(&self, b: &Bitmap, cx: f32, cy: f32, zoom: f32) {
        let w = b.width as f32 * zoom;
        let h = b.height as f32 * zoom;
        let r = rect_f(
            (cx * self.ui.scale - w / 2.).round() / self.ui.scale,
            (cy * self.ui.scale - h / 2.).round() / self.ui.scale,
            w / self.ui.scale,
            h / self.ui.scale,
        );
        draw_pixels(self.ui.rt, &b.pixels, (b.width, b.height), r);
    }

    pub fn settings(&mut self, c: &Config, v: &View, screens: &[Screen]) {
        let t = |a, b| c.tr(a, b);
        let ui = &mut self.ui;
        let animation = ui
            .input
            .motion
            .begin(v.page, |a| matches!(a, Action::Page(_)));
        let nav = [
            NavItem {
                action: Action::Page(Page::Mark),
                icon: Icon::Custom(Self::nav_crosshair),
                title: t("准星", "Crosshair"),
                badge: false,
            },
            NavItem {
                action: Action::Page(Page::Presets),
                icon: Icon::Glyph("\u{E734}"),
                title: t("预设", "Presets"),
                badge: false,
            },
            NavItem {
                action: Action::Page(Page::Display),
                icon: Icon::Glyph("\u{E7F4}"),
                title: t("显示器", "Display"),
                badge: false,
            },
            NavItem {
                action: Action::Page(Page::General),
                icon: Icon::Glyph("\u{E713}"),
                title: t("常规", "General"),
                badge: matches!(v.update, crate::update::State::Available(_)),
            },
        ];
        let title = ui
            .navigation(&nav, Action::Page(v.page))
            .unwrap_or_default();
        let status = if !v.saved {
            t("保存失败", "Save failed")
        } else if !v.overlay_ok {
            t("显示失败", "Display error")
        } else if !v.key_ok {
            t("快捷键不可用", "Key unavailable")
        } else if v.visible {
            t("准星已显示", "Visible")
        } else {
            t("准星已隐藏", "Hidden")
        };
        let color = if !v.saved || !v.key_ok || !v.overlay_ok {
            rgb(0xf49b35)
        } else if v.visible {
            ui.pal.accent
        } else {
            ui.pal.text_muted
        };

        ui.navigation_footer(status, color, c.shortcut.map(Shortcut::label).as_deref());
        let bar = v.scrollbar(c, ui.height, ui.width);
        let scroll = v.scroll.min(bar.limit);
        ui.page(
            PageLayout {
                title,
                bar,
                scroll,
                dragging: ui.input.scrolling(),
                animation,
            },
            |ui| {
                let name = if v.visible {
                    t("隐藏准星", "Hide crosshair")
                } else {
                    t("显示准星", "Show crosshair")
                };
                ui.toggle_button(
                    (ui.right() - 2., 34.),
                    Action::Show,
                    (name, v.visible),
                    toggle_labels(c),
                );
                Painter { ui }.preview(c, v, selected(screens, c));
            },
            |ui| {
                let mut body = Painter { ui };
                match v.page {
                    Page::Mark => body.mark_page(c, v),
                    Page::Presets => body.presets(c, selected(screens, c), scroll),
                    Page::Display => body.display(c, v, screens),
                    Page::General => body.general(c, v),
                }
            },
        );
        ui.finish(Action::fixed);
    }
    pub fn menu(&mut self, c: &Config, v: &View) {
        let show = if v.visible {
            c.tr("隐藏准星", "Hide crosshair")
        } else {
            c.tr("显示准星", "Show crosshair")
        };
        self.ui.menu(
            MENU,
            &[
                MenuItem {
                    action: Action::Show,
                    glyph: "\u{E890}",
                    label: show,
                    accessible_name: None,
                    separator_before: false,
                },
                MenuItem {
                    action: Action::Open,
                    glyph: "\u{E713}",
                    label: c.tr("设置", "Settings"),
                    accessible_name: None,
                    separator_before: false,
                },
                MenuItem {
                    action: Action::Exit,
                    glyph: "\u{E7E8}",
                    label: c.tr("退出", "Quit"),
                    accessible_name: Some(c.tr("退出应用", "Quit app")),
                    separator_before: true,
                },
            ],
        );
    }
}
#[cfg(test)]
mod tests;
