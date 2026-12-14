//! Non-interactive in-window ToolTip. Paint after all controls, outside any
//! page transforms. Schedule a one-shot repaint for the returned delay only.
use crate::{
    Surface,
    draw::{WEIGHT_NORMAL, brush, fill_rounded_rect, rect_f, stroke_rounded_rect},
    theme::rgba,
    tokens::{CAPTION, CONTROL_RADIUS},
    window::HintPainter,
};

use windows::Win32::Graphics::{
    Direct2D::{Common::D2D_RECT_F, D2D1_DRAW_TEXT_OPTIONS_CLIP},
    DirectWrite::{
        DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_TEXT_METRICS, IDWriteFactory,
        IDWriteTextLayout,
    },
};
use windows_core::{HSTRING, w};
use windows_numerics::Vector2;

// ToolTip_themeresources.xaml: 9,6,9,8 padding plus a one DIP stroke.
const MAX_WIDTH: f32 = 320.;
const PAD_X: f32 = 10.;
const TOP: f32 = 7.;
const BOTTOM: f32 = 9.;
const MARGIN: f32 = 4.;
const GAP: f32 = 6.;

#[cfg(test)]
pub(crate) use mica_core::window::ToolTip;

pub fn painter() -> Box<dyn HintPainter> {
    Box::new(FluentHint::default())
}

#[derive(Default)]
struct FluentHint {
    caption: Option<Caption>,
}
impl HintPainter for FluentHint {
    fn reset(&mut self) {
        self.caption = None;
    }
    fn show(
        &mut self,
        ui: Surface<'_>,
        (vw, height): (f32, f32),
        anchor: D2D_RECT_F,
        text: &str,
        locale: &HSTRING,
    ) -> bool {
        let width = (vw - 2. * MARGIN).min(MAX_WIDTH) - 2. * PAD_X;
        if width < CAPTION {
            return false;
        }
        if self
            .caption
            .as_ref()
            .is_none_or(|c| c.text != text || c.max_width != width)
        {
            self.caption = Caption::new(ui.dw, locale, text, width);
        }
        let Some(c) = self.caption.as_ref() else {
            return false;
        };
        let (w, h) = (c.width + 2. * PAD_X, c.height + TOP + BOTTOM);
        let Some(r) = place(anchor, vw, height, w, h) else {
            return false;
        };
        let p = ui.pal;
        let (fill, edge) = if p.high_contrast {
            (p.window_bg, p.text_primary)
        } else if p.is_dark {
            (rgba(44, 44, 44, 1.), rgba(0, 0, 0, 0.36))
        } else {
            (rgba(249, 249, 249, 1.), rgba(0, 0, 0, 0.12))
        };
        if !p.high_contrast {
            let shadow = rect_f(r.left, r.top + 2., w, h);
            fill_rounded_rect(ui.rt, shadow, CONTROL_RADIUS, rgba(0, 0, 0, 0.10));
        }
        fill_rounded_rect(ui.rt, r, CONTROL_RADIUS, fill);
        stroke_rounded_rect(
            ui.rt,
            rect_f(r.left + 0.5, r.top + 0.5, w - 1., h - 1.),
            CONTROL_RADIUS - 0.5,
            1.,
            edge,
        );
        if let Ok(ink) = brush(ui.rt, p.text_primary) {
            unsafe {
                ui.rt.DrawTextLayout(
                    Vector2 {
                        x: r.left + PAD_X,
                        y: r.top + TOP,
                    },
                    &c.layout,
                    &ink,
                    D2D1_DRAW_TEXT_OPTIONS_CLIP,
                );
            }
        }
        true
    }
}

pub(crate) fn place(a: D2D_RECT_F, vw: f32, vh: f32, w: f32, h: f32) -> Option<D2D_RECT_F> {
    let xmax = vw - MARGIN - w;
    let ymax = vh - MARGIN - h;
    if xmax < MARGIN || ymax < MARGIN {
        return None;
    }
    let x = ((a.left + a.right - w) / 2.).clamp(MARGIN, xmax);
    let y = ((a.top + a.bottom - h) / 2.).clamp(MARGIN, ymax);
    // Prefer centered above the target. Side placement remains useful for
    // tall targets. If none fits, never obscure the trigger or clip text.
    [
        (x, a.top - GAP - h),
        (x, a.bottom + GAP),
        (a.right + GAP, y),
        (a.left - GAP - w, y),
    ]
    .into_iter()
    .find(|(x, y)| (MARGIN..=xmax).contains(x) && (MARGIN..=ymax).contains(y))
    .map(|(x, y)| rect_f(x, y, w, h))
}

// DirectWrite owns line breaks and cluster shaping. Keep only the current
// wrapped layout, separate from the shared single-line control text cache.
struct Caption {
    text: String,
    max_width: f32,
    width: f32,
    height: f32,
    layout: IDWriteTextLayout,
}
impl Caption {
    fn new(dw: &IDWriteFactory, locale: &HSTRING, text: &str, max_width: f32) -> Option<Self> {
        let mut metrics = DWRITE_TEXT_METRICS::default();
        let utf16: Vec<_> = text.encode_utf16().collect();
        let layout = unsafe {
            let format = dw
                .CreateTextFormat(
                    w!("Segoe UI Variable Text"),
                    None,
                    WEIGHT_NORMAL,
                    DWRITE_FONT_STYLE_NORMAL,
                    DWRITE_FONT_STRETCH_NORMAL,
                    CAPTION,
                    locale,
                )
                .ok()?;
            let layout = dw
                .CreateTextLayout(&utf16, &format, max_width, 4096.)
                .ok()?;
            layout.GetMetrics(&mut metrics).ok()?;
            layout
        };
        Some(Self {
            text: text.to_owned(),
            max_width,
            width: metrics.width.ceil().min(max_width),
            height: metrics.height.ceil(),
            layout,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::draw::D2dCanvas;
    #[test]
    fn placement_clamps_to_edges_and_avoids_trigger() {
        for x in [0., 140., 279.] {
            for y in [0., 60., 119.] {
                let a = rect_f(x, y, 21., 21.);
                let r = place(a, 300., 140., 124., 38.).unwrap();
                assert!(
                    r.left >= MARGIN
                        && r.top >= MARGIN
                        && r.right <= 300. - MARGIN
                        && r.bottom <= 140. - MARGIN
                );
                assert!(r.bottom <= a.top - GAP || r.top >= a.bottom + GAP);
            }
        }
        let tall = rect_f(0., 0., 20., 120.);
        assert_eq!(place(tall, 240., 120., 110., 36.).unwrap().left, 26.);
        assert!(place(tall, 110., 120., 110., 36.).is_none());
        assert!(place(tall, 120., 120., 110., 36.).is_none());
    }
    #[test]
    fn directwrite_wraps_chinese_without_opening_a_window() -> windows_core::Result<()> {
        let canvas = D2dCanvas::new()?;
        let text = "显示和隐藏当前预设的快捷键";
        let locale = HSTRING::from("zh-CN");
        let full = Caption::new(&canvas.dwrite, &locale, text, 300.).unwrap();
        let wrapped = Caption::new(&canvas.dwrite, &locale, text, 64.).unwrap();
        assert!(wrapped.width <= 64. && wrapped.height > full.height);
        Ok(())
    }
}
