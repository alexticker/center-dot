//! Live preview and its two corner commands.
use super::{Action, Element, PREVIEW_BASE_HEIGHT, SettingsState, ViewContext};
use crate::platform::Screen;
use center_dot::{config::Config, mark::Bitmap};
use mica_core::{
    Surface, draw::fill_rounded_rect, draw::rect_f, draw::stroke_rounded_rect, element::Rect,
    layout::Align, layout::Track, rgb, uia::Kind,
};
use mica_fluent::{ButtonContent, widget};

pub(super) fn nav_crosshair(surface: Surface<'_>, area: Rect) {
    // The open ring needs a little more reach than the denser 16 DIP font icons.
    let cx = (area.left + area.right) / 2.;
    let cy = (area.top + area.bottom) / 2.;
    let ink = surface.pal.text_primary;
    let radius = 6.30;
    let stroke = 1.35;
    let dot = 1.98;
    let reach = 9.46;
    let cap = stroke / 2.;
    let inner = radius - cap;
    let length = reach - inner;
    stroke_rounded_rect(
        surface.rt,
        rect_f(cx - radius, cy - radius, radius * 2., radius * 2.),
        radius,
        stroke,
        ink,
    );
    fill_rounded_rect(
        surface.rt,
        rect_f(cx - dot, cy - dot, dot * 2., dot * 2.),
        dot,
        ink,
    );
    for start in [-reach, inner] {
        fill_rounded_rect(
            surface.rt,
            rect_f(cx + start, cy - cap, length, stroke),
            cap,
            ink,
        );
        fill_rounded_rect(
            surface.rt,
            rect_f(cx - cap, cy + start, stroke, length),
            cap,
            ink,
        );
    }
}

pub(super) fn preview<'a>(
    env: &ViewContext,
    c: &'a Config,
    v: &SettingsState,
    m: &'a Screen,
) -> Element<'a> {
    let scale = env.scale;
    let growth = ((env.height - PREVIEW_BASE_HEIGHT) * 0.4)
        .round()
        .clamp(0., 210.);
    let card_height = (124. + growth).max(2. * mica_fluent::style::control_height() + 32.);
    let (bg, fg, muted, grid) = if v.light {
        (rgb(0xfafafa), rgb(0x222530), rgb(0x606773), rgb(0xd4d7dd))
    } else {
        (rgb(0x1b2029), rgb(0xf9fafb), rgb(0xb2bdcd), rgb(0x383f4c))
    };
    let (width, height) = Bitmap::dimensions(&c.style, m.width(), m.height());
    let zoom = if v.zoom {
        ((card_height - 20.) * scale / width.max(height) as f32)
            .floor()
            .clamp(1., 8.)
    } else {
        1.
    };
    let background = Element::canvas(move |s, area| {
        fill_rounded_rect(s.rt, area, 7., bg);
        stroke_rounded_rect(s.rt, area, 7., 1., s.pal.surface_border);
        let cx = (area.left + area.right) / 2.;
        let cy = (area.top + area.bottom) / 2.;
        let columns = ((cx - area.left - 12.) / 16.) as i32;
        let rows = ((cy - area.top - 12.) / 16.) as i32;
        for ix in -columns..=columns {
            for iy in -rows..=rows {
                if ix.abs() <= 3 && iy.abs() <= 3
                    || (ix.abs() > columns - 7 && iy.abs() >= rows - 1)
                {
                    continue;
                }
                fill_rounded_rect(
                    s.rt,
                    rect_f(
                        cx + ix as f32 * 16. - 0.8,
                        cy + iy as f32 * 16. - 0.8,
                        1.6,
                        1.6,
                    ),
                    0.8,
                    grid,
                );
            }
        }
        super::mark_bitmap(s, scale, &m.bitmap(c), cx, cy, zoom);
    })
    .invalidate_on(super::PREVIEW);
    let change_background = widget::overlay_button(
        Action::Background,
        c.tr("浅色预览背景", "Light preview background"),
        Kind::Toggle(v.light),
        ButtonContent::Icon(if v.light { "\u{E708}" } else { "\u{E706}" }),
        fg,
    );
    let change_zoom = widget::overlay_text(
        Action::Zoom,
        c.tr("放大预览", "Zoom preview"),
        Kind::Toggle(v.zoom),
        format!("{zoom}×"),
        fg,
    );
    let commands = |edge, label, command| {
        Element::row(12., [(Track::flex(1.), label), (Track::content(), command)])
            .align(Align::Stretch, edge)
            .inset([16., 13., 12., 10.])
    };
    Element::overlay([
        background,
        commands(
            Align::Start,
            widget::caption(c.tr("实时预览", "Live preview"), 12., muted),
            change_background,
        ),
        commands(
            Align::End,
            widget::caption(format!("{} × {}", m.width(), m.height()), 12., muted),
            change_zoom,
        ),
    ])
    .sized(0., card_height)
}
