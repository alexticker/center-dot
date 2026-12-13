//! Resources belong to one canvas. The scoped slot keeps the free drawing
//! functions usable outside a window, and restores the parent on nested paints.
use super::{ALIGN_LEFT, D2dCanvas};
use std::{
    cell::RefCell,
    collections::{HashMap, VecDeque},
};
use windows::Win32::Graphics::{
    Direct2D::{
        Common::{D2D_RECT_F, D2D1_COLOR_F},
        ID2D1DCRenderTarget,
    },
    DirectWrite::{
        DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT,
        DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT, DWRITE_WORD_WRAPPING_NO_WRAP,
        IDWriteFactory, IDWriteTextFormat,
    },
};
use windows::Win32::Graphics::{
    Direct2D::{D2D1_DRAW_TEXT_OPTIONS_CLIP, D2D1_DRAW_TEXT_OPTIONS_NONE, ID2D1SolidColorBrush},
    DirectWrite::{
        DWRITE_TEXT_METRICS, DWRITE_TRIMMING, DWRITE_TRIMMING_GRANULARITY_CHARACTER,
        IDWriteTextLayout,
    },
};
use windows_core::{HSTRING, Interface};
use windows_core::{PCWSTR, w};
use windows_numerics::Vector2;
const BRUSHES: usize = 96;
const FORMATS: usize = 48;
const LAYOUTS: usize = 192;

#[derive(Default)]
pub(super) struct Cache {
    target: usize,
    factory: usize,
    locale: HSTRING,
    brushes: HashMap<[u32; 4], ID2D1SolidColorBrush>,
    formats: HashMap<Style, IDWriteTextFormat>,
    layouts: VecDeque<Entry>,
}
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum TextMode {
    Label,
    Icon,
    Ellipsis,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct Style {
    size: u32,
    weight: i32,
    align: i32,
    mode: TextMode,
}
struct Entry {
    style: Style,
    width: f32,
    height: f32,
    text: String,
    layout: IDWriteTextLayout,
}
thread_local! {static ACTIVE:RefCell<Cache>=RefCell::default();}
impl Cache {
    pub(super) fn scope<R>(
        &mut self,
        rt: &ID2D1DCRenderTarget,
        dw: &IDWriteFactory,
        paint: impl FnOnce() -> R,
    ) -> R {
        struct Restore<'a>(&'a mut Cache);
        impl Drop for Restore<'_> {
            fn drop(&mut self) {
                ACTIVE.with_borrow_mut(|slot| std::mem::swap(self.0, slot));
            }
        }
        let target = rt.as_raw() as usize;
        let factory = dw.as_raw() as usize;
        if self.target != target {
            self.brushes.clear();
            self.target = target;
        }
        if self.factory != factory {
            self.clear_text();
            self.factory = factory;
        }
        ACTIVE.with_borrow_mut(|slot| std::mem::swap(self, slot));
        let _guard = Restore(self);
        paint()
    }
    fn clear_text(&mut self) {
        self.layouts.clear();
        self.formats.clear();
    }
    fn layout(
        &mut self,
        dw: &IDWriteFactory,
        text: &str,
        style: Style,
        w: f32,
        h: f32,
    ) -> Option<IDWriteTextLayout> {
        if text.is_empty() || w <= 0. || h <= 0. {
            return None;
        }
        let owned = self.factory == dw.as_raw() as usize;
        if owned
            && let Some(e) = self
                .layouts
                .iter()
                .rev()
                .find(|e| e.style == style && e.width == w && e.height == h && e.text == text)
        {
            return Some(e.layout.clone());
        }
        let fmt = if owned && let Some(f) = self.formats.get(&style) {
            f.clone()
        } else {
            let size = f32::from_bits(style.size);
            let family = if style.mode == TextMode::Icon {
                w!("Segoe Fluent Icons")
            } else if size >= 22. {
                w!("Segoe UI Variable Display")
            } else {
                w!("Segoe UI Variable Text")
            };
            let f = unsafe {
                let f = dw
                    .CreateTextFormat(
                        family,
                        None,
                        DWRITE_FONT_WEIGHT(style.weight),
                        DWRITE_FONT_STYLE_NORMAL,
                        DWRITE_FONT_STRETCH_NORMAL,
                        size,
                        PCWSTR(self.locale.as_ptr()),
                    )
                    .ok()?;
                f.SetTextAlignment(DWRITE_TEXT_ALIGNMENT(style.align))
                    .ok()?;
                f.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)
                    .ok()?;
                f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP).ok()?;
                // Create the inline sign once per cached format, with the same
                // typeface, weight and locale. Other formats keep plain clipping.
                if style.mode == TextMode::Ellipsis
                    && let Ok(sign) = dw.CreateEllipsisTrimmingSign(&f)
                {
                    let options = DWRITE_TRIMMING {
                        granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
                        ..Default::default()
                    };
                    // If trimming is unavailable the layout still draws clipped text.
                    let _ = f.SetTrimming(&options, &sign);
                }
                f
            };
            if owned {
                if self.formats.len() >= FORMATS {
                    self.formats.clear();
                }
                self.formats.insert(style, f.clone());
            }
            f
        };
        let wide: Vec<_> = text.encode_utf16().collect();
        let layout = unsafe { dw.CreateTextLayout(&wide, &fmt, w, h) }.ok()?;
        if owned && text.len() <= 1024 {
            if self.layouts.len() >= LAYOUTS {
                self.layouts.pop_front();
            }
            self.layouts.push_back(Entry {
                style,
                width: w,
                height: h,
                text: text.into(),
                layout: layout.clone(),
            });
        }
        Some(layout)
    }
}
impl D2dCanvas {
    /// BCP-47 language tag for DirectWrite glyph selection and fallback.
    pub fn set_locale(&mut self, locale: &str) {
        if self.cache.locale != locale {
            self.cache.locale = HSTRING::from(locale);
            self.cache.clear_text();
        }
    }
    /// Call after a system font change or when the application is hidden.
    pub fn clear_resources(&mut self) {
        self.cache.clear_text();
        self.cache.brushes.clear();
    }
}

/// All shared brushes are immutable. Callers must never mutate color or transform.
pub(crate) fn brush(
    rt: &ID2D1DCRenderTarget,
    color: D2D1_COLOR_F,
) -> windows_core::Result<ID2D1SolidColorBrush> {
    ACTIVE.with_borrow_mut(|c| {
        let owned = c.target == rt.as_raw() as usize;
        let key = [color.r, color.g, color.b, color.a].map(f32::to_bits);
        if owned && let Some(b) = c.brushes.get(&key) {
            return Ok(b.clone());
        }
        let b = unsafe { rt.CreateSolidColorBrush(&color, None) }?;
        if owned {
            if c.brushes.len() >= BRUSHES {
                c.brushes.clear();
            }
            c.brushes.insert(key, b.clone());
        }
        Ok(b)
    })
}

/// Hit tests and editing must use the same locale and glyph shaping as paint.
pub(crate) fn edit_layout(
    dw: &IDWriteFactory,
    text: &str,
    height: f32,
) -> Option<IDWriteTextLayout> {
    let style = Style {
        size: crate::tokens::BODY.to_bits(),
        weight: super::WEIGHT_NORMAL.0,
        align: ALIGN_LEFT.0,
        mode: TextMode::Label,
    };
    ACTIVE.with_borrow_mut(|c| c.layout(dw, text, style, 1_000_000., height))
}

pub fn measure_text(
    dw: &IDWriteFactory,
    text: &str,
    size: f32,
    weight: DWRITE_FONT_WEIGHT,
) -> (f32, f32) {
    let style = Style {
        size: size.to_bits(),
        weight: weight.0,
        align: ALIGN_LEFT.0,
        mode: TextMode::Label,
    };
    let mut m = DWRITE_TEXT_METRICS::default();
    if let Some(layout) = ACTIVE.with_borrow_mut(|c| c.layout(dw, text, style, 1_000_000., 4096.)) {
        unsafe {
            let _ = layout.GetMetrics(&mut m);
        }
    }
    (m.widthIncludingTrailingWhitespace, m.height)
}

#[allow(clippy::too_many_arguments)]
pub(super) fn paint(
    rt: &ID2D1DCRenderTarget,
    dw: &IDWriteFactory,
    text: &str,
    r: D2D_RECT_F,
    size: f32,
    weight: DWRITE_FONT_WEIGHT,
    color: D2D1_COLOR_F,
    align: DWRITE_TEXT_ALIGNMENT,
    icon: bool,
) {
    let style = Style {
        size: size.to_bits(),
        weight: weight.0,
        align: align.0,
        mode: if icon {
            TextMode::Icon
        } else {
            TextMode::Label
        },
    };
    paint_layout(rt, dw, text, r, style, color);
}

/// Draw a leading-aligned label with a native DirectWrite ellipsis on overflow.
pub fn draw_ellipsized_text(
    rt: &ID2D1DCRenderTarget,
    dw: &IDWriteFactory,
    text: &str,
    r: D2D_RECT_F,
    size: f32,
    weight: DWRITE_FONT_WEIGHT,
    color: D2D1_COLOR_F,
) {
    let style = Style {
        size: size.to_bits(),
        weight: weight.0,
        align: ALIGN_LEFT.0,
        mode: TextMode::Ellipsis,
    };
    paint_layout(rt, dw, text, r, style, color);
}

fn paint_layout(
    rt: &ID2D1DCRenderTarget,
    dw: &IDWriteFactory,
    text: &str,
    r: D2D_RECT_F,
    style: Style,
    color: D2D1_COLOR_F,
) {
    if let Some(layout) =
        ACTIVE.with_borrow_mut(|c| c.layout(dw, text, style, r.right - r.left, r.bottom - r.top))
        && let Ok(b) = brush(rt, color)
    {
        let flags = if style.mode == TextMode::Icon {
            D2D1_DRAW_TEXT_OPTIONS_NONE
        } else {
            D2D1_DRAW_TEXT_OPTIONS_CLIP
        };
        unsafe {
            rt.DrawTextLayout(
                Vector2 {
                    x: r.left,
                    y: r.top,
                },
                &layout,
                &b,
                flags,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::draw::WEIGHT_NORMAL;
    #[test]
    fn ellipsis_uses_native_metrics_and_a_separate_cached_format() -> windows_core::Result<()> {
        use windows::Win32::Graphics::DirectWrite::DWRITE_LINE_METRICS;
        let mut canvas = D2dCanvas::new()?;
        canvas.set_locale("zh-CN");
        let dw = &canvas.dwrite;
        let style = Style {
            size: 14f32.to_bits(),
            weight: WEIGHT_NORMAL.0,
            align: ALIGN_LEFT.0,
            mode: TextMode::Ellipsis,
        };
        canvas
            .cache
            .scope(&canvas.rt, dw, || -> windows_core::Result<()> {
                let trimmed = |layout: &IDWriteTextLayout| -> windows_core::Result<bool> {
                    let mut metrics = [DWRITE_LINE_METRICS::default()];
                    let mut count = 0;
                    unsafe {
                        layout.GetLineMetrics(Some(&mut metrics), &mut count)?;
                    }
                    assert_eq!(count, 1);
                    Ok(metrics[0].isTrimmed.as_bool())
                };
                let layout = |text: &str, style: Style, width: f32| {
                    ACTIVE.with_borrow_mut(|c| c.layout(dw, text, style, width, 64.).unwrap())
                };
                let text = "设置 WMWM · A very long preset name";
                let narrow = layout(text, style, 58.);
                let mut options = DWRITE_TRIMMING::default();
                let mut sign = None;
                unsafe {
                    narrow.GetTrimming(&mut options, &mut sign)?;
                }
                assert_eq!(options.granularity, DWRITE_TRIMMING_GRANULARITY_CHARACTER);
                assert!(sign.is_some());
                assert!(trimmed(&narrow)?);
                assert_eq!(layout(text, style, 58.).as_raw(), narrow.as_raw());
                assert!(!trimmed(&layout(text, style, 640.))?);
                assert!(!trimmed(&layout("iiiiiiii", style, 58.))?);
                assert!(trimmed(&layout("WWWWWWWW", style, 58.))?);
                let plain = layout(
                    text,
                    Style {
                        mode: TextMode::Label,
                        ..style
                    },
                    58.,
                );
                assert!(!trimmed(&plain)?);
                assert!(trimmed(&narrow)?);
                Ok(())
            })?;
        assert_eq!(canvas.cache.formats.len(), 2);
        assert_eq!(canvas.cache.layouts.len(), 5);
        Ok(())
    }

    #[test]
    fn reuse_and_locale_invalidation() -> windows_core::Result<()> {
        let mut canvas = D2dCanvas::new()?;
        canvas.set_locale("en-US");
        let draw = || measure_text(&canvas.dwrite, "Settings 设置", 14., WEIGHT_NORMAL);
        let size = canvas.cache.scope(&canvas.rt, &canvas.dwrite, draw);
        assert!(size.0 > 0. && size.1 > 0.);
        assert_eq!(size, canvas.cache.scope(&canvas.rt, &canvas.dwrite, draw));
        assert_eq!(canvas.cache.layouts.len(), 1);
        canvas.set_locale("zh-CN");
        assert!(canvas.cache.layouts.is_empty());
        assert!(canvas.cache.formats.is_empty());
        Ok(())
    }
}
