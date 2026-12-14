//! Resources belong to one canvas. The scoped slot keeps the free drawing
//! functions usable outside a window, and restores the parent on nested paints.
use super::{ALIGN_LEFT, D2dCanvas};
use std::{
    cell::{Cell, OnceCell, RefCell},
    collections::{HashMap, VecDeque},
    rc::Rc,
};
use windows::Win32::Graphics::{
    Direct2D::{
        Common::{D2D_RECT_F, D2D1_COLOR_F},
        ID2D1Bitmap, ID2D1RenderTarget,
    },
    DirectWrite::{
        DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL,
        DWRITE_FONT_WEIGHT, DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_PARAGRAPH_ALIGNMENT_NEAR,
        DWRITE_TEXT_ALIGNMENT, DWRITE_WORD_WRAPPING_NO_WRAP, DWRITE_WORD_WRAPPING_WRAP,
        DWriteCreateFactory, IDWriteFactory, IDWriteTextFormat,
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
use windows_numerics::{Matrix3x2, Vector2};
const BRUSHES: usize = 96;
const FORMATS: usize = 48;
const LAYOUTS: usize = 192;
// Enough for one color spectrum or multiple small preview images.
const IMAGES: usize = 12;
const PIXELS: usize = 256 * 256;

struct Image {
    width: i32,
    pixels: Box<[u32]>,
    bitmap: ID2D1Bitmap,
}

#[derive(Default)]
pub(super) struct Cache {
    pub(super) layers: super::layers::LayerCache,
    pub(super) target: usize,
    tiles: Vec<D2D_RECT_F>,
    images: VecDeque<Image>,
    pixels: usize,
    factory: usize,
    text_revision: u64,
    locale: HSTRING,
    brushes: HashMap<[u32; 4], (ID2D1SolidColorBrush, u64)>,
    brush_clock: u64,
    formats: HashMap<Style, IDWriteTextFormat>,
    // Look up a borrowed &str first. A label typically has only a measured
    // and a painted variant, even when hundreds of other strings are cached.
    layouts: HashMap<Box<str>, Vec<Rc<Layout>>>,
    layout_count: usize,
    layout_clock: u64,
}
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum TextMode {
    Label,
    Wrap,
    Editor,
    Icon(&'static str),
    Ellipsis,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct Style {
    size: u32,
    weight: i32,
    align: i32,
    mode: TextMode,
}
struct Layout {
    style: Style,
    width: f32,
    height: f32,
    native: IDWriteTextLayout,
    metrics: OnceCell<(f32, f32)>,
    last_use: Cell<u64>,
}
impl Layout {
    fn measure(&self) -> (f32, f32) {
        *self.metrics.get_or_init(|| {
            let mut m = DWRITE_TEXT_METRICS::default();
            unsafe {
                let _ = self.native.GetMetrics(&mut m);
            }
            (m.widthIncludingTrailingWhitespace, m.height)
        })
    }
}
thread_local! {pub(super) static ACTIVE:RefCell<Cache>=RefCell::default();}
impl Cache {
    pub(super) fn scope<R>(
        &mut self,
        rt: &ID2D1RenderTarget,
        dw: &IDWriteFactory,
        tiles: impl IntoIterator<Item = D2D_RECT_F>,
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
            self.clear_target();
            self.target = target;
        }
        self.tiles.clear();
        self.tiles.extend(tiles);
        if self.factory != factory {
            self.clear_text();
            self.factory = factory;
        }
        ACTIVE.with_borrow_mut(|slot| std::mem::swap(self, slot));
        let _guard = Restore(self);
        paint()
    }
    pub(super) fn clear_target(&mut self) {
        self.layers.clear();
        self.brushes.clear();
        self.images.clear();
        self.pixels = 0;
    }
    fn outside_tile(&self, rt: &ID2D1RenderTarget, r: D2D_RECT_F) -> bool {
        if self.tiles.is_empty() || self.target != rt.as_raw() as usize {
            return false;
        }
        // Include any translation added by a nested viewport. For arbitrary
        // transforms leave the bounds test to Direct2D.
        let mut m = Matrix3x2::identity();
        unsafe { rt.GetTransform(&mut m) };
        m.m11 == 1.
            && m.m22 == 1.
            && m.m12 == 0.
            && m.m21 == 0.
            && self.tiles.iter().all(|tile| {
                r.right + m.m31 < tile.left
                    || r.bottom + m.m32 < tile.top
                    || r.left + m.m31 > tile.right
                    || r.top + m.m32 > tile.bottom
            })
    }
    fn clear_text(&mut self) {
        self.layers.clear();
        self.text_revision = self.text_revision.wrapping_add(1);
        self.layouts.clear();
        self.layout_count = 0;
        self.formats.clear();
    }
    fn remember(&mut self, text: &str, layout: Rc<Layout>) {
        if self.layout_count >= LAYOUTS {
            // At most half the entries can have been used in the last
            // LAYOUTS / 2 lookups. Amortize the sweep over future misses.
            let tick = self.layout_clock;
            self.layout_count = 0;
            self.layouts.retain(|_, variants| {
                variants.retain(|e| tick.wrapping_sub(e.last_use.get()) <= (LAYOUTS / 2) as u64);
                self.layout_count += variants.len();
                !variants.is_empty()
            });
        }
        if let Some(variants) = self.layouts.get_mut(text) {
            variants.push(layout);
        } else {
            self.layouts.insert(text.into(), vec![layout]);
        }
        self.layout_count += 1;
    }
    fn layout(
        &mut self,
        dw: &IDWriteFactory,
        text: &str,
        style: Style,
        w: f32,
        h: f32,
    ) -> Option<Rc<Layout>> {
        if text.is_empty() || w <= 0. || h <= 0. {
            return None;
        }
        let mut style = style;
        if !matches!(style.mode, TextMode::Icon(_)) {
            style.size = crate::style::text_size(f32::from_bits(style.size)).to_bits();
        }
        let owned = self.factory == dw.as_raw() as usize;
        let cacheable = owned && text.len() <= 1024;
        if cacheable {
            self.layout_clock = self.layout_clock.wrapping_add(1);
            if let Some(variants) = self.layouts.get(text)
                && let Some(layout) = variants
                    .iter()
                    .rev()
                    .find(|e| e.style == style && e.width == w && e.height == h)
            {
                layout.last_use.set(self.layout_clock);
                return Some(layout.clone());
            }
        }
        let fmt = if owned && let Some(f) = self.formats.get(&style) {
            f.clone()
        } else {
            let size = f32::from_bits(style.size);
            let custom;
            let family = if let TextMode::Icon(font) = style.mode {
                custom = HSTRING::from(font);
                windows_core::PCWSTR(custom.as_ptr())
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
                f.SetParagraphAlignment(if style.mode == TextMode::Editor {
                    DWRITE_PARAGRAPH_ALIGNMENT_NEAR
                } else {
                    DWRITE_PARAGRAPH_ALIGNMENT_CENTER
                })
                .ok()?;
                f.SetWordWrapping(if matches!(style.mode, TextMode::Wrap | TextMode::Editor) {
                    DWRITE_WORD_WRAPPING_WRAP
                } else {
                    DWRITE_WORD_WRAPPING_NO_WRAP
                })
                .ok()?;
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
        let native = unsafe { dw.CreateTextLayout(&wide, &fmt, w, h) }.ok()?;
        let layout = Rc::new(Layout {
            style,
            width: w,
            height: h,
            native,
            metrics: OnceCell::new(),
            last_use: Cell::new(self.layout_clock),
        });
        if cacheable {
            self.remember(text, layout.clone());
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
        self.cache.clear_target();
        self.presenter.detach();
    }
}

/// Input slices can be mutated or recycled between calls, even at the same
/// address. Compare the bounded snapshot before reusing a native bitmap.
pub(super) fn image(
    rt: &ID2D1RenderTarget,
    dst: D2D_RECT_F,
    width: i32,
    pixels: &[u32],
    create: impl FnOnce() -> windows_core::Result<ID2D1Bitmap>,
) -> Option<ID2D1Bitmap> {
    ACTIVE.with_borrow_mut(|cache| {
        if cache.outside_tile(rt, dst) {
            return None;
        }
        if cache.target != rt.as_raw() as usize || pixels.len() > PIXELS {
            return create().ok();
        }
        if let Some(entry) = cache
            .images
            .iter()
            .rev()
            .find(|entry| entry.width == width && entry.pixels.as_ref() == pixels)
        {
            return Some(entry.bitmap.clone());
        }
        let bitmap = create().ok()?;
        while cache.images.len() >= IMAGES || cache.pixels + pixels.len() > PIXELS {
            cache.pixels -= cache
                .images
                .pop_front()
                .expect("nonempty image cache")
                .pixels
                .len();
        }
        cache.images.push_back(Image {
            width,
            pixels: pixels.into(),
            bitmap: bitmap.clone(),
        });
        cache.pixels += pixels.len();
        Some(bitmap)
    })
}

/// All shared brushes are immutable. Callers must never mutate color or transform.
pub fn brush(
    rt: &ID2D1RenderTarget,
    color: D2D1_COLOR_F,
) -> windows_core::Result<ID2D1SolidColorBrush> {
    ACTIVE.with_borrow_mut(|c| {
        let owned = c.target == rt.as_raw() as usize;
        let key = [color.r, color.g, color.b, color.a].map(f32::to_bits);
        if owned {
            c.brush_clock = c.brush_clock.wrapping_add(1);
            if let Some((b, last)) = c.brushes.get_mut(&key) {
                *last = c.brush_clock;
                return Ok(b.clone());
            }
        }
        let b = unsafe { rt.CreateSolidColorBrush(&color, None) }?;
        if owned {
            if c.brushes.len() >= BRUSHES {
                // Keep palette brushes hot while animation produces one-off colors.
                let tick = c.brush_clock;
                c.brushes
                    .retain(|_, (_, last)| tick.wrapping_sub(*last) <= (BRUSHES / 2) as u64);
            }
            c.brushes.insert(key, (b.clone(), c.brush_clock));
        }
        Ok(b)
    })
}

/// Hit tests and editing must use the same locale and glyph shaping as paint.
pub fn multiline_layout(dw: &IDWriteFactory, text: &str, width: f32) -> Option<IDWriteTextLayout> {
    let style = Style {
        size: 14f32.to_bits(),
        weight: super::WEIGHT_NORMAL.0,
        align: ALIGN_LEFT.0,
        mode: TextMode::Editor,
    };
    ACTIVE
        .with_borrow_mut(|c| c.layout(dw, text, style, width, 1_000_000.))
        .map(|layout| layout.native.clone())
}

pub fn edit_layout(dw: &IDWriteFactory, text: &str, height: f32) -> Option<IDWriteTextLayout> {
    let style = Style {
        size: 14f32.to_bits(),
        weight: super::WEIGHT_NORMAL.0,
        align: ALIGN_LEFT.0,
        mode: TextMode::Label,
    };
    ACTIVE
        .with_borrow_mut(|c| c.layout(dw, text, style, 1_000_000., height))
        .map(|layout| layout.native.clone())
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
    ACTIVE
        .with_borrow_mut(|c| c.layout(dw, text, style, 1_000_000., 4096.))
        .map_or((0., 0.), |layout| layout.measure())
}

/// Changes when the current canvas clears its typography, e.g. after a
/// locale switch or WM_FONTCHANGE. Used by mounted intrinsic layouts.
pub(crate) fn text_revision() -> u64 {
    ACTIVE.with_borrow(|cache| cache.text_revision)
        ^ ((crate::style::text_scale().to_bits() as u64) << 32)
}

// The shared factory is also used by D2dCanvas, so measurement inside a
// paint reuses its text cache. Headless layout needs no HWND or DC.
thread_local! {
    static FACTORY: Option<IDWriteFactory> =
        unsafe { DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED) }.ok();
}

/// Desired paragraph size in DIPs. Use infinite width for its natural size.
pub fn text_size(label: &str, size: f32, width: f32) -> crate::layout::Size {
    text_size_with_weight(label, size, super::WEIGHT_NORMAL, width)
}

/// Use the same font weight for measuring and painting a wrapping paragraph.
pub fn text_size_with_weight(
    label: &str,
    size: f32,
    weight: DWRITE_FONT_WEIGHT,
    width: f32,
) -> crate::layout::Size {
    FACTORY.with(|factory| {
        let Some(dw) = factory else {
            return crate::layout::Size::default();
        };
        let (w, h) = measure_wrapped_text(dw, label, size, weight, width);
        crate::layout::Size::new(w.ceil().min(width), h.ceil())
    })
}

/// Natural single-line width in DIPs for labels at the requested font weight.
pub fn label_width(label: &str, size: f32, weight: DWRITE_FONT_WEIGHT) -> f32 {
    FACTORY.with(|factory| {
        factory
            .as_ref()
            .map_or(0., |dw| measure_text(dw, label, size, weight).0.ceil())
    })
}

fn wrapped_style(size: f32, weight: DWRITE_FONT_WEIGHT) -> Style {
    Style {
        size: size.to_bits(),
        weight: weight.0,
        align: ALIGN_LEFT.0,
        mode: TextMode::Wrap,
    }
}

/// Measure a paragraph in DIPs with the same DirectWrite line breaking as
/// [draw_wrapped_text]. Infinite width requests its natural line length.
pub fn measure_wrapped_text(
    dw: &IDWriteFactory,
    text: &str,
    size: f32,
    weight: DWRITE_FONT_WEIGHT,
    width: f32,
) -> (f32, f32) {
    let style = wrapped_style(size, weight);
    ACTIVE
        .with_borrow_mut(|c| c.layout(dw, text, style, width.min(1_000_000.), 1_000_000.))
        .map_or((0., 0.), |layout| layout.measure())
}

/// Draw a wrapping paragraph, clipped to the allocated rectangle.
pub fn draw_wrapped_text(
    rt: &ID2D1RenderTarget,
    dw: &IDWriteFactory,
    text: &str,
    r: D2D_RECT_F,
    size: f32,
    weight: DWRITE_FONT_WEIGHT,
    color: D2D1_COLOR_F,
) {
    paint_layout(rt, dw, text, r, wrapped_style(size, weight), color);
}

#[allow(clippy::too_many_arguments)]
pub(super) fn paint(
    rt: &ID2D1RenderTarget,
    dw: &IDWriteFactory,
    text: &str,
    r: D2D_RECT_F,
    size: f32,
    weight: DWRITE_FONT_WEIGHT,
    color: D2D1_COLOR_F,
    align: DWRITE_TEXT_ALIGNMENT,
    icon: Option<&'static str>,
) {
    let style = Style {
        size: size.to_bits(),
        weight: weight.0,
        align: align.0,
        mode: icon.map_or(TextMode::Label, TextMode::Icon),
    };
    paint_layout(rt, dw, text, r, style, color);
}

/// Draw a leading-aligned label with a native DirectWrite ellipsis on overflow.
pub fn draw_ellipsized_text(
    rt: &ID2D1RenderTarget,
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
    rt: &ID2D1RenderTarget,
    dw: &IDWriteFactory,
    text: &str,
    r: D2D_RECT_F,
    style: Style,
    color: D2D1_COLOR_F,
) {
    let layout = ACTIVE.with_borrow_mut(|c| {
        // Icons deliberately allow glyph overhang. Only labels with a
        // DirectWrite clip can be culled using their layout rectangle.
        if !matches!(style.mode, TextMode::Icon(_)) && c.outside_tile(rt, r) {
            return None;
        }
        c.layout(dw, text, style, r.right - r.left, r.bottom - r.top)
    });
    if let Some(layout) = layout
        && let Ok(b) = brush(rt, color)
    {
        let flags = if matches!(style.mode, TextMode::Icon(_)) {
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
                &layout.native,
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
    fn hot_layout_and_palette_survive_churn_and_all_variants_are_bounded()
    -> windows_core::Result<()> {
        let mut canvas = D2dCanvas::new()?;
        let (rt, dw) = (&canvas.rt, &canvas.dwrite);
        canvas
            .cache
            .scope(rt, dw, None, || -> windows_core::Result<()> {
                let ink = crate::rgb(0x1473e6);
                let hot = brush(rt, ink)?;
                let measure = || measure_text(dw, "Frequently drawn", 14., WEIGHT_NORMAL);
                let size = measure();
                let first = ACTIVE.with_borrow(|c| c.layouts["Frequently drawn"][0].clone());
                assert_eq!(first.metrics.get(), Some(&size));
                for i in 0..LAYOUTS * 2 {
                    let _ = brush(rt, crate::rgb(i as u32))?;
                    assert_eq!(brush(rt, ink)?.as_raw(), hot.as_raw());
                    let _ = edit_layout(dw, "One label, different sizes", i as f32 + 1.).unwrap();
                    measure_text(dw, &i.to_string(), 14., WEIGHT_NORMAL);
                    assert_eq!(measure(), size);
                    ACTIVE.with_borrow(|c| {
                        assert!(c.layout_count <= LAYOUTS && c.brushes.len() <= BRUSHES);
                        assert!(Rc::ptr_eq(&first, &c.layouts["Frequently drawn"][0]));
                    });
                }
                Ok(())
            })?;
        assert_eq!(
            canvas.cache.layout_count,
            canvas.cache.layouts.values().map(Vec::len).sum::<usize>()
        );
        canvas.clear_resources();
        assert_eq!(canvas.cache.layout_count, 0);
        assert!(canvas.cache.brushes.is_empty());
        Ok(())
    }

    #[test]
    fn partial_paints_discard_only_fully_clipped_translated_bounds() -> windows_core::Result<()> {
        let mut canvas = D2dCanvas::new()?;
        let (rt, dw) = (&canvas.rt, &canvas.dwrite);
        let area = super::super::rect_f(40., 10., 15., 10.);
        let tile = super::super::rect_f(-2., -2., 24., 24.);
        canvas.cache.scope(rt, dw, Some(tile), || {
            ACTIVE.with_borrow(|c| assert!(c.outside_tile(rt, area)));
            assert!(image(rt, area, 1, &[0], || panic!("offscreen upload")).is_none());
            unsafe {
                rt.SetTransform(&Matrix3x2::translation(-20., 0.));
                ACTIVE.with_borrow(|c| assert!(!c.outside_tile(rt, area)));
                rt.SetTransform(&Matrix3x2 {
                    m11: 2.,
                    ..Matrix3x2::identity()
                });
                ACTIVE.with_borrow(|c| assert!(!c.outside_tile(rt, area)));
                rt.SetTransform(&Matrix3x2::identity());
            }
        });
        Ok(())
    }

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
            .scope(&canvas.rt, dw, None, || -> windows_core::Result<()> {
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
                    ACTIVE.with_borrow_mut(|c| {
                        c.layout(dw, text, style, width, 64.)
                            .unwrap()
                            .native
                            .clone()
                    })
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
        assert_eq!(canvas.cache.layout_count, 5);
        Ok(())
    }

    #[test]
    fn reuse_and_locale_invalidation() -> windows_core::Result<()> {
        let mut canvas = D2dCanvas::new()?;
        canvas.set_locale("en-US");
        let draw = || measure_text(&canvas.dwrite, "Settings 设置", 14., WEIGHT_NORMAL);
        let size = canvas.cache.scope(&canvas.rt, &canvas.dwrite, None, draw);
        assert!(size.0 > 0. && size.1 > 0.);
        assert_eq!(
            size,
            canvas.cache.scope(&canvas.rt, &canvas.dwrite, None, draw)
        );
        assert_eq!(canvas.cache.layouts.len(), 1);
        canvas.set_locale("zh-CN");
        assert!(canvas.cache.layouts.is_empty());
        assert!(canvas.cache.formats.is_empty());
        Ok(())
    }
}
