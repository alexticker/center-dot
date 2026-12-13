//! Preview geometry and the corresponding fixed area used by scrolling and UIA.
use super::{Action, LEFT, PREVIEW_BASE_HEIGHT, Page, Painter, View};
use crate::{config::Config, desktop::Screen};
use fluent_ui::{
    ButtonContent, Surface,
    draw::{fill_rounded_rect, rect_f, stroke_rounded_rect},
    rgb,
    uia::Kind,
};
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
pub(super) fn mark_growth(height: f32) -> f32 {
    ((height - PREVIEW_BASE_HEIGHT) * 0.4)
        .round()
        .clamp(0., 210.)
}

impl View {
    pub(super) fn clip_top(&self, height: f32) -> f32 {
        if self.page == Page::Mark {
            192. + mark_growth(height)
        } else {
            0.
        }
    }
}
impl Painter<'_, '_> {
    pub(super) fn nav_crosshair(surface: Surface<'_>, area: D2D_RECT_F) {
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

    pub(super) fn preview(&mut self, c: &Config, v: &View, m: &Screen) {
        let extra = mark_growth(self.ui.height);
        let cy = 124. + extra / 2.;
        let (bg, fg, muted, grid) = if v.light {
            (rgb(0xfafafa), rgb(0x222530), rgb(0x606773), rgb(0xd4d7dd))
        } else {
            (rgb(0x1b2029), rgb(0xf9fafb), rgb(0xb2bdcd), rgb(0x383f4c))
        };
        let area = rect_f(LEFT, 62., self.ui.card_width(), 124. + extra);
        let (width, height) = crate::mark::Bitmap::dimensions(&c.style, m.width(), m.height());
        let zoom = if v.zoom {
            ((104. + extra) * self.ui.scale / width.max(height) as f32)
                .floor()
                .clamp(1., 8.)
        } else {
            1.
        };
        // The controls over the preview still need to register on every pass.
        if self.ui.input.needs_paint(area) {
            fill_rounded_rect(self.ui.rt, area, 7., bg);
            stroke_rounded_rect(self.ui.rt, area, 7., 1., self.ui.pal.card_border);
            let cx = LEFT + self.ui.card_width() / 2.;
            let columns = ((self.ui.card_width() / 2. - 12.) / 16.) as i32;
            let rows = ((cy - 74.) / 16.) as i32;
            for ix in -columns..=columns {
                for iy in -rows..=rows {
                    if ix.abs() <= 3 && iy.abs() <= 3
                        || (ix.abs() > columns - 7 && iy.abs() >= rows - 1)
                    {
                        continue;
                    }
                    fill_rounded_rect(
                        self.ui.rt,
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
            self.ui.label(
                c.tr("实时预览", "Live preview"),
                rect_f(LEFT + 16., 73., 120., 26.),
                12.,
                muted,
            );
            self.mark_bitmap(&m.bitmap(c), cx, cy, zoom);
            let res = format!("{} × {}", m.width(), m.height());
            self.ui.label(
                &res,
                rect_f(LEFT + 16., 151. + extra, 138., 26.),
                12.,
                muted,
            );
        }

        self.ui.overlay_button(
            rect_f(self.ui.right() - 46., 75., 34., 30.),
            Action::Background,
            c.tr("浅色预览背景", "Light preview background"),
            Kind::Toggle(v.light),
            ButtonContent::Icon(if v.light { "\u{E708}" } else { "\u{E706}" }),
            fg,
        );
        self.ui.overlay_button(
            rect_f(self.ui.right() - 60., 146. + extra, 48., 30.),
            Action::Zoom,
            c.tr("放大预览", "Zoom preview"),
            Kind::Toggle(v.zoom),
            ButtonContent::Text(&format!("{zoom}×")),
            fg,
        );
    }
}
