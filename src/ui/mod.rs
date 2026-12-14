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
pub use state::{Action, ColorTarget, Page, SettingsState};

use crate::platform::{Screen, selected};
use center_dot::{
    config::{Config, Shortcut},
    mark::Bitmap,
};
use mica_fluent::{
    Icon, NavItem, PageExt, Surface, ToggleLabels,
    draw::{draw_pixels, rect_f},
    layout::Align,
    popup::{MenuItem, Popup},
    prelude::{IntoElement, column},
    rgb, widget,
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
pub(crate) const PREVIEW: mica_fluent::Key = mica_fluent::Key("settings.preview", 0);
pub(crate) const CENTER_GROUP: mica_fluent::Key = mica_fluent::Key("settings.center", 0);
pub(crate) const OUTLINE_GROUP: mica_fluent::Key = mica_fluent::Key("settings.outline", 0);
type Element<'a> = mica_fluent::Element<'a, Action, Page>;
type ViewContext = mica_fluent::ViewContext<Action>;
pub type Hit = mica_fluent::Hit<Action>;
pub type WindowRuntime = mica_fluent::WindowRuntime<Action, Page>;

// The title is drawn by PageExt. Its trailing command determines how much
// vertical space to reserve above the first row, including at large text sizes.
fn title_action(action: Element<'_>) -> Element<'_> {
    action
        .align(Align::End, Align::Center)
        .inset([0., 18., 0., 12.])
}

fn mark_bitmap(s: Surface<'_>, scale: f32, b: &Bitmap, cx: f32, cy: f32, zoom: f32) {
    let w = b.width as f32 * zoom;
    let h = b.height as f32 * zoom;
    let r = rect_f(
        (cx * scale - w / 2.).round() / scale,
        (cy * scale - h / 2.).round() / scale,
        w / scale,
        h / scale,
    );
    draw_pixels(s.rt, &b.pixels, (b.width, b.height), r);
}

pub fn settings<'a>(
    env: ViewContext,
    c: &'a Config,
    v: &'a SettingsState,
    screens: &'a [Screen],
) -> Element<'a> {
    let t = |a, b| c.tr(a, b);
    let nav = [
        NavItem {
            action: Action::Page(Page::Mark),
            icon: Icon::Custom(preview::nav_crosshair),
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
    let title = nav
        .iter()
        .find(|item| item.action == Action::Page(v.page))
        .map_or("", |item| item.title);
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
        env.pal.accent
    } else {
        env.pal.text_muted
    };

    let rail = Element::overlay([
        widget::navigation(nav, Action::Page(v.page)),
        widget::navigation_footer(status, color, c.shortcut.map(Shortcut::label)),
    ]);
    let header = if v.page == Page::Mark {
        let name = if v.visible {
            t("隐藏准星", "Hide crosshair")
        } else {
            t("显示准星", "Show crosshair")
        };
        let toggle = widget::toggle_button(Action::Show, (name, v.visible), toggle_labels(c));
        column()
            .child(title_action(toggle))
            .child(preview::preview(&env, c, v, selected(screens, c)))
            .into_element()
            .inset([env.left, 0., env.padding, 6.])
    } else {
        Element::empty()
    };
    let body = match v.page {
        Page::Mark => crosshair::mark_page(&env, c, v),
        Page::Presets => presets::presets(&env, c, selected(screens, c)),
        Page::Display => display::display(&env, c, v, screens),
        Page::General => general::general(&env, c, v),
    };
    body.page(v.page, Action::fixed, &env, title, rail, header)
}

pub fn menu(c: &Config, v: &SettingsState) -> Element<'static> {
    let show = if v.visible {
        c.tr("隐藏准星", "Hide crosshair")
    } else {
        c.tr("显示准星", "Show crosshair")
    };
    widget::menu(
        MENU,
        [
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
    )
}
#[cfg(test)]
mod tests;
