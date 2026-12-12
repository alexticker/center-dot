use super::*;
use crate::color::{Picker, gradient};

impl Painter<'_> {
    fn indicator(&self, x: f32, y: f32) {
        for (r, ink) in [
            (8., rgba(0, 0, 0, 0.55)),
            (7., rgb(0xffffff)),
            (5.5, rgba(0, 0, 0, 0.35)),
        ] {
            stroke_rounded_rect(
                self.rt,
                rect_f(x - r, y - r, r * 2., r * 2.),
                r,
                if r == 7. { 2. } else { 1. },
                ink,
            );
        }
    }
    pub(super) fn picker(&mut self, c: &Config, p: &Picker) {
        use windows_numerics::Matrix3x2;
        self.input.hits.clear();
        fill_rect(
            self.rt,
            rect_f(0., 0., self.width, self.height),
            rgba(0, 0, 0, 0.36),
        );
        // Center both the dialog and its hit targets in the resized client.
        let dx = (self.width - WIDTH as f32) / 2.;
        let dy = (self.height - HEIGHT as f32) / 2.;
        unsafe {
            self.rt.SetTransform(&Matrix3x2::translation(dx, dy));
        }
        self.picker_panel(c, p);
        unsafe {
            self.rt.SetTransform(&Matrix3x2::identity());
        }
        for hit in &mut self.input.hits {
            let r = &mut hit.area;
            r.left += dx;
            r.right += dx;
            r.top += dy;
            r.bottom += dy;
        }
    }

    fn picker_panel(&mut self, c: &Config, p: &Picker) {
        let t = |zh, en| c.tr(zh, en);
        let pal = self.pal;
        let native = p.island.is_some();
        // In the compact picker only the spectrum loses height.
        let inset = ((454. - self.height) / 2.).clamp(0., 72.);
        let panel = if native {
            rect_f(204., 34., 352., 472.)
        } else {
            rect_f(180., 53. + inset, 400., 434. - inset * 2.)
        };
        for i in 1..=12 {
            let d = i as f32;
            fill_rounded_rect(
                self.rt,
                rect_f(
                    panel.left - d,
                    panel.top + 5. - d,
                    panel.right - panel.left + 2. * d,
                    panel.bottom - panel.top + 2. * d,
                ),
                9. + d,
                rgba(0, 0, 0, 0.015),
            );
        }
        fill_rounded_rect(
            self.rt,
            panel,
            9.,
            if pal.is_dark {
                rgb(0x2b2b2b)
            } else {
                rgb(0xfafafa)
            },
        );
        stroke_rounded_rect(self.rt, panel, 9., 1., pal.card_border);
        draw_text(
            self.rt,
            self.dw,
            if p.outline {
                t("描边颜色", "Outline color")
            } else {
                t("准星颜色", "Crosshair color")
            },
            if native {
                rect_f(224., 42., 312., 34.)
            } else {
                rect_f(204., 69. + inset, 352., 34.)
            },
            20.,
            WEIGHT_SEMIBOLD,
            pal.text_primary,
            ALIGN_LEFT,
        );
        if native {
            self.button(
                rect_f(224., 460., 152., 32.),
                t("确定", "OK"),
                Action::Accept,
                true,
            );
            self.button(
                rect_f(384., 460., 152., 32.),
                t("取消", "Cancel"),
                Action::Cancel,
                false,
            );
            return;
        }
        let plane = rect_f(204., 119. + inset, 352., 176. - inset * 2.);
        let hue = rect_f(204., 315. - inset, 352., 18.);
        for (r, action, h) in [
            (plane, Action::Spectrum, Some(p.hue)),
            (hue, Action::Hue, None),
        ] {
            self.hit(r, action);
            self.bitmap(&gradient(h), r, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR);
            stroke_rounded_rect(self.rt, r, 1., 1., pal.control_border);
        }
        self.indicator(
            plane.left + p.saturation * 352.,
            plane.bottom - p.value * (plane.bottom - plane.top),
        );
        self.indicator(hue.left + p.hue * 352., 324. - inset);
        for (x, color) in [(204., p.original), (272., p.color())] {
            let r = rect_f(x, 357. - inset, 48., 32.);
            fill_rounded_rect(self.rt, r, 4., rgb(color));
            stroke_rounded_rect(self.rt, r, 4., 1., pal.control_border);
        }
        draw_fluent_icon(
            self.rt,
            self.dw,
            "\u{E72A}",
            rect_f(252., 357. - inset, 20., 32.),
            11.,
            pal.text_secondary,
        );
        self.label(
            "HEX",
            rect_f(394., 357. - inset, 40., 32.),
            13.,
            pal.text_secondary,
        );
        let edit = (self.input.focus == Some(Action::Hex)).then_some(&p.hex);
        self.text_box(
            rect_f(436., 357. - inset, 120., 32.),
            Action::Hex,
            &p.hex.text,
            edit,
            "",
        );
        if !p.valid() {
            self.label(
                t("请输入 6 位十六进制色值", "Enter 6 hexadecimal digits"),
                rect_f(390., 390. - inset, 178., 20.),
                11.,
                if pal.is_dark {
                    rgb(0xff99a4)
                } else {
                    rgb(0xb10e1c)
                },
            );
        }
        fill_rect(
            self.rt,
            rect_f(180., 410. - inset, 400., 1.),
            pal.card_border,
        );
        let ok = rect_f(204., 432. - inset, 172., 32.);
        if p.valid() {
            self.button(ok, t("确定", "OK"), Action::Accept, true);
        } else {
            fill_rounded_rect(self.rt, ok, 4., pal.control_recessed);
            self.centered(t("确定", "OK"), ok, 13., pal.text_muted);
        }
        self.button(
            rect_f(384., 432. - inset, 172., 32.),
            t("取消", "Cancel"),
            Action::Cancel,
            false,
        );
    }
}
