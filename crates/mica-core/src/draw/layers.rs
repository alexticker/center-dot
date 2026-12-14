//! Window-local raster layers for stable, expensive decoration. Movement
//! changes only the destination. Control state, hits and semantics stay live.
use super::{cache, rect_f};
use crate::Key;
use std::collections::HashMap;
use windows::Win32::Graphics::Direct2D::{
    Common::{D2D_RECT_F as Rect, D2D_SIZE_U, D2D1_COLOR_F as Color},
    *,
};
use windows_core::Interface;
use windows_numerics::Matrix3x2;

#[derive(Debug, Clone, Copy, Default)]
pub struct LayerStats {
    pub hits: usize,
    pub misses: usize,
    pub evictions: usize,
    /// Budget pressure. The other evictions are caused by resource resets.
    pub budget_evictions: usize,
    pub bytes: usize,
    pub peak_bytes: usize,
    pub bypasses: usize,
}

struct Layer {
    bitmap: ID2D1Bitmap,
    signature: Signature,
    bytes: usize,
    last: u64,
    reused: bool,
    candidate: Option<Signature>,
}

enum Lookup {
    Hit(ID2D1Bitmap),
    Rasterize,
    Bypass,
}

#[derive(Clone, Copy, PartialEq)]
struct Signature {
    revision: u64,
    width: f32,
    height: f32,
    dpi: f32,
}

#[derive(Clone, Copy, PartialEq)]
pub(super) struct Accent {
    pub area: Rect,
    pub ink: Color,
    pub motion: bool,
}

pub(super) struct LayerCache {
    budget: usize,
    clock: u64,
    map: HashMap<Key, Layer>,
    pub stats: LayerStats,
    pub capture: bool,
    pub compose_motion: bool,
    pub accent: Option<Accent>,
}

impl Default for LayerCache {
    fn default() -> Self {
        Self {
            budget: super::Presentation::default().layer_budget,
            clock: 0,
            map: HashMap::default(),
            stats: LayerStats::default(),
            capture: false,
            accent: None,
            compose_motion: true,
        }
    }
}
impl LayerCache {
    pub fn clear(&mut self) {
        self.stats.evictions += self.map.len();
        self.stats.bytes = 0;
        self.map.clear();
    }
    pub fn set_budget(&mut self, bytes: usize) {
        self.budget = bytes;
        self.trim(bytes);
    }
    fn trim(&mut self, limit: usize) {
        while self.stats.bytes > limit {
            let Some(key) = self
                .map
                .iter()
                .min_by_key(|(_, v)| v.last)
                .map(|(&key, _)| key)
            else {
                break;
            };
            self.stats.bytes -= self.map.remove(&key).unwrap().bytes;
            self.stats.evictions += 1;
            self.stats.budget_evictions += 1;
        }
    }
    fn get(&mut self, key: Key, signature: Signature) -> Lookup {
        self.clock = self.clock.wrapping_add(1);
        if let Some(v) = self.map.get_mut(&key) {
            if v.signature == signature {
                self.stats.hits += 1;
                v.last = self.clock;
                v.reused = true;
                return Lookup::Hit(v.bitmap.clone());
            }
            // A layer changing every frame should stop allocating bitmaps.
            // Resume caching once the same revision is requested twice.
            if !v.reused && v.candidate != Some(signature) {
                v.candidate = Some(signature);
                self.stats.bypasses += 1;
                return Lookup::Bypass;
            }
        }
        self.stats.misses += 1;
        Lookup::Rasterize
    }
    fn store(&mut self, key: Key, signature: Signature, bytes: usize, bitmap: ID2D1Bitmap) {
        if let Some(old) = self.map.remove(&key) {
            self.stats.bytes -= old.bytes;
        }
        self.trim(self.budget - bytes);
        self.stats.bytes += bytes;
        self.stats.peak_bytes = self.stats.peak_bytes.max(self.stats.bytes);
        self.map.insert(
            key,
            Layer {
                signature,
                bytes,
                bitmap,
                last: self.clock,
                reused: false,
                candidate: None,
            },
        );
    }
}

/// Cache an explicitly bounded, noninteractive visual. The key is unique
/// within its canvas. Bump revision for any changed color, text or content.
/// The painter receives the target and its local destination rectangle.
/// Keep it pure: a cache hit skips the closure entirely.
pub fn cached_layer(
    rt: &ID2D1RenderTarget,
    key: impl Into<Key>,
    revision: u64,
    area: Rect,
    paint: impl FnOnce(&ID2D1RenderTarget, Rect),
) -> windows_core::Result<()> {
    let mut dpi = 0.;
    let mut vertical = 0.;
    unsafe {
        rt.GetDpi(&mut dpi, &mut vertical);
    }
    let width = area.right - area.left;
    let height = area.bottom - area.top;
    let source = rect_f(0., 0., width, height);
    let size = D2D_SIZE_U {
        width: (width * dpi / 96.).ceil() as u32,
        height: (height * dpi / 96.).ceil() as u32,
    };
    let bytes = (size.width as usize)
        .saturating_mul(size.height as usize)
        .saturating_mul(4);
    let active = cache::ACTIVE.with_borrow_mut(|cache| {
        if cache.target == rt.as_raw() as usize
            && bytes > 0
            && bytes <= cache.layers.budget
            && dpi == vertical
        {
            true
        } else {
            cache.layers.stats.bypasses += 1;
            false
        }
    });
    if !active {
        paint(rt, area);
        return Ok(());
    }
    let key = key.into();
    let signature = Signature {
        revision,
        width,
        height,
        dpi,
    };
    let found = cache::ACTIVE.with_borrow_mut(|c| c.layers.get(key, signature));
    let bitmap = match found {
        Lookup::Hit(bitmap) => bitmap,
        Lookup::Bypass => {
            paint(rt, area);
            return Ok(());
        }
        Lookup::Rasterize => unsafe {
            let Ok(tile) = rt.CreateCompatibleRenderTarget(
                None,
                Some(&size),
                None,
                D2D1_COMPATIBLE_RENDER_TARGET_OPTIONS_NONE,
            ) else {
                paint(rt, area);
                return Ok(());
            };
            tile.SetDpi(dpi, dpi);
            tile.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            tile.BeginDraw();
            tile.Clear(None);
            paint(&tile, source);
            tile.EndDraw(None, None)?;
            let bitmap = tile.GetBitmap()?;
            cache::ACTIVE
                .with_borrow_mut(|c| c.layers.store(key, signature, bytes, bitmap.clone()));
            bitmap
        },
    };
    unsafe {
        rt.DrawBitmap(
            &bitmap,
            Some(&area),
            1.,
            D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
            Some(&source),
        );
    }
    Ok(())
}

/// A topmost, non-interactive navigation marker can move independently of
/// the application. Transformed/clipped content stays on the normal path.
pub fn compose_accent(rt: &ID2D1RenderTarget, area: Rect, ink: Color, motion: bool) -> bool {
    cache::ACTIVE.with_borrow_mut(|c| {
        if !c.layers.capture || c.target != rt.as_raw() as usize || c.layers.accent.is_some() {
            return false;
        }
        let mut transform = Matrix3x2::identity();
        unsafe {
            rt.GetTransform(&mut transform);
        }
        if transform != Matrix3x2::identity() {
            return false;
        }
        c.layers.accent = Some(Accent { area, ink, motion });
        true
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::draw::{D2dCanvas, fill_rect};
    use crate::rgb;
    #[test]
    fn raster_layers_ignore_translation_and_evict_by_byte_budget() {
        let mut canvas = D2dCanvas::new().unwrap();
        let mut target = D2dCanvas::new().unwrap();
        assert!(target.ensure_size(96, 60));
        canvas.set_layer_budget(20 * 20 * 4);
        let mut calls = 0;
        let mut frame = |key, version, x| {
            canvas.render(target.device_context(), 96, 60, 96, |rt, _, _, _, _| {
                cached_layer(rt, key, version, rect_f(x, 0., 20., 20.), |r, area| {
                    calls += 1;
                    fill_rect(r, area, rgb(0xff0000));
                })
                .unwrap();
            })
        };
        frame("nav", 1, 0.);
        frame("nav", 1, 40.);
        frame("nav", 2, 40.);
        frame("title", 1, 40.);
        frame("nav", 2, 40.);
        frame("nav", 3, 40.);
        frame("nav", 4, 40.);
        frame("nav", 4, 40.);
        frame("nav", 4, 40.);
        assert_eq!(calls, 7);
        let s = canvas.cache.layers.stats;
        assert_eq!(
            (s.hits, s.misses, s.evictions, s.peak_bytes),
            (2, 5, 2, 1600)
        );
        assert_eq!((s.bypasses, s.budget_evictions), (2, 2));
        canvas.set_layer_budget(0);
        assert_eq!(canvas.cache.layers.stats.bytes, 0);
    }
}
