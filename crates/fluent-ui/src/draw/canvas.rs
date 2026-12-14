//! Direct2D DC render target with a reusable 32-bit DIB for alpha surfaces.
use super::{DamageSet, cache};
use windows::Win32::{
    Foundation::{D2DERR_RECREATE_TARGET, HANDLE, INVALID_HANDLE_VALUE, RECT},
    Graphics::{
        Direct2D::{
            Common::{D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_PIXEL_FORMAT},
            D2D1_ANTIALIAS_MODE_ALIASED, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, D2D1_CAP_STYLE_ROUND,
            D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_FEATURE_LEVEL_DEFAULT,
            D2D1_RENDER_TARGET_PROPERTIES, D2D1_RENDER_TARGET_TYPE,
            D2D1_RENDER_TARGET_TYPE_HARDWARE, D2D1_RENDER_TARGET_TYPE_SOFTWARE,
            D2D1_RENDER_TARGET_USAGE_NONE, D2D1_STROKE_STYLE_PROPERTIES,
            D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE, D2D1CreateFactory, ID2D1DCRenderTarget,
            ID2D1Factory, ID2D1RenderTarget, ID2D1StrokeStyle,
        },
        DirectWrite::{DWRITE_FACTORY_TYPE_SHARED, DWriteCreateFactory, IDWriteFactory},
        Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM,
        Gdi::{
            BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BitBlt, CreateCompatibleDC, CreateDIBSection,
            DIB_RGB_COLORS, DeleteDC, DeleteObject, GdiFlush, HBITMAP, HDC, HGDIOBJ, SRCCOPY,
            SelectObject,
        },
        Imaging::{
            GUID_WICPixelFormat32bppPBGRA, WICCreateBitmapFromSectionEx,
            WICSectionAccessLevelReadWrite,
        },
    },
    System::Memory::{CreateFileMappingW, PAGE_READWRITE},
};
use windows_numerics::Matrix3x2;

/// A panicking custom painter must not leave the target in BeginDraw or
/// retain the dirty tile's translation for the next frame.
struct Drawing<'a> {
    target: Option<&'a ID2D1RenderTarget>,
    clip: bool,
}
impl Drawing<'_> {
    fn finish(&mut self) -> windows_core::Result<()> {
        if let Some(rt) = self.target.take() {
            unsafe {
                if self.clip {
                    rt.PopAxisAlignedClip();
                }
                rt.SetTransform(&Matrix3x2::identity());
                rt.EndDraw(None, None)?;
            }
        }
        Ok(())
    }
}
impl Drop for Drawing<'_> {
    fn drop(&mut self) {
        let _ = self.finish();
    }
}

// One automatic retry per run of failed presentations. A persistent device
// failure must not leave the host in a WM_PAINT loop.
pub(super) enum Recovery {
    Ready,
    Redraw,
    Retried,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RenderBackend {
    Hardware,
    Software,
}

/// Software DC targets copy the entire bounding box into a DIB at EndDraw.
/// Sharing the DIB's section with WIC avoids that copy for disjoint regions.
/// Release the render target and deselect/delete the DIB before closing it.
struct SharedBitmap {
    target: ID2D1RenderTarget,
    section: windows_core::Owned<HANDLE>,
}
impl SharedBitmap {
    fn new(factory: &ID2D1Factory, width: u32, height: u32) -> windows_core::Result<Self> {
        let stride = width
            .checked_mul(4)
            .ok_or(windows::Win32::Foundation::E_INVALIDARG)?;
        let bytes = stride
            .checked_mul(height)
            .ok_or(windows::Win32::Foundation::E_INVALIDARG)?;
        unsafe {
            let section = windows_core::Owned::new(CreateFileMappingW(
                INVALID_HANDLE_VALUE,
                None,
                PAGE_READWRITE,
                0,
                bytes,
                None,
            )?);
            let bitmap = WICCreateBitmapFromSectionEx(
                width,
                height,
                &GUID_WICPixelFormat32bppPBGRA,
                *section,
                stride,
                0,
                WICSectionAccessLevelReadWrite,
            )?;
            let target = factory.CreateWicBitmapRenderTarget(
                &bitmap,
                &D2dCanvas::properties(D2D1_RENDER_TARGET_TYPE_SOFTWARE),
            )?;
            target.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            Ok(Self { target, section })
        }
    }
}

/// Direct2D DC target with a reusable 32bpp premultiplied DIB for transparent tiles.
pub struct D2dCanvas {
    pub(super) cache: cache::Cache,
    #[allow(dead_code)]
    pub factory: ID2D1Factory,
    pub dwrite: IDWriteFactory,
    pub rt: ID2D1DCRenderTarget,
    pub round_stroke: ID2D1StrokeStyle,
    pub(super) recovery: Recovery,
    pub(super) presenter: super::presenter::Presenter,
    mem_dc: HDC,
    bitmap: Option<HBITMAP>,
    shared: Option<SharedBitmap>,
    old_obj: Option<HGDIOBJ>,
    width: i32,
    height: i32,
}

impl D2dCanvas {
    /// Copy the selected top-down DIB after all queued GDI writes finish.
    pub(crate) fn snapshot_pixels(&self) -> Vec<u32> {
        use windows::Win32::Graphics::Gdi::{BITMAP, GdiFlush, GetObjectW};
        let Some(bitmap) = self.bitmap else {
            return Vec::new();
        };
        let mut info = BITMAP::default();
        // SAFETY: ensure_size creates a 32bpp top-down DIB owned by this canvas.
        // Its allocation and selection remain alive for the duration of the copy.
        unsafe {
            GdiFlush().ok().expect("flush in-memory DC");
            let len = size_of::<BITMAP>() as i32;
            assert_eq!(
                GetObjectW(
                    bitmap.into(),
                    len,
                    Some(std::ptr::from_mut(&mut info).cast())
                ),
                len
            );
            assert_eq!(
                (info.bmWidthBytes, info.bmHeight),
                (self.width * 4, self.height)
            );
            assert!(!info.bmBits.is_null());
            std::slice::from_raw_parts(
                info.bmBits.cast::<u32>(),
                self.width as usize * self.height as usize,
            )
            .to_vec()
        }
    }
    pub(crate) fn test_dc(&self) -> HDC {
        self.mem_dc
    }

    fn properties(kind: D2D1_RENDER_TARGET_TYPE) -> D2D1_RENDER_TARGET_PROPERTIES {
        D2D1_RENDER_TARGET_PROPERTIES {
            r#type: kind,
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
            },
            dpiX: 96.0,
            dpiY: 96.0,
            usage: D2D1_RENDER_TARGET_USAGE_NONE,
            minLevel: D2D1_FEATURE_LEVEL_DEFAULT,
        }
    }
    fn create_target(
        factory: &ID2D1Factory,
        kind: D2D1_RENDER_TARGET_TYPE,
    ) -> windows_core::Result<ID2D1DCRenderTarget> {
        unsafe {
            let rt = factory.CreateDCRenderTarget(&Self::properties(kind))?;
            rt.SetAntialiasMode(D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
            rt.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            Ok(rt)
        }
    }
    /// Query the current render target, including after device recovery.
    pub fn backend(&self) -> RenderBackend {
        let hardware = Self::properties(D2D1_RENDER_TARGET_TYPE_HARDWARE);
        if unsafe { self.rt.IsSupported(&hardware) }.as_bool() {
            RenderBackend::Hardware
        } else {
            RenderBackend::Software
        }
    }
    fn draw_error(&mut self, error: windows_core::Error) {
        if error.code() == D2DERR_RECREATE_TARGET || self.backend() == RenderBackend::Hardware {
            // Brush and bitmap resources belong to the previous target.
            // Text formats, layouts and stroke styles belong to the factories.
            self.cache.clear_target();
            if self.shared.is_some() {
                self.release_bitmap();
            }
            // A failing GPU should not be selected again on every paint.
            if let Ok(next) = Self::create_target(&self.factory, D2D1_RENDER_TARGET_TYPE_SOFTWARE) {
                self.rt = next;
                if matches!(self.recovery, Recovery::Ready) {
                    self.recovery = Recovery::Redraw;
                }
            }
        }
    }
    /// After a failed [Self::render_region], invalidate the whole client once
    /// if Direct2D successfully replaced the target. A successful presentation
    /// re-enables recovery for a future failure.
    pub fn take_recovery_redraw(&mut self) -> bool {
        if matches!(self.recovery, Recovery::Redraw) {
            self.recovery = Recovery::Retried;
            true
        } else {
            false
        }
    }
    /// Software rasterization for reproducible offscreen draws and benchmarks.
    pub fn new() -> windows_core::Result<Self> {
        Self::build(RenderBackend::Software)
    }
    /// Prefer hardware rasterization for interactive surfaces, falling back
    /// to software when no accelerated target can be created or the GPU fails.
    pub fn for_window() -> windows_core::Result<Self> {
        let mut canvas = Self::build(RenderBackend::Hardware)?;
        let mode = match std::env::var("FLUENT_UI_BACKEND").as_deref() {
            Ok("composition") => super::PresentMode::Composition,
            Ok("dc") => super::PresentMode::Dc,
            _ => super::PresentMode::Auto,
        };
        canvas.set_present_mode(mode);
        Ok(canvas)
    }
    fn build(preferred: RenderBackend) -> windows_core::Result<Self> {
        unsafe {
            let factory: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let dwrite: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let software = || Self::create_target(&factory, D2D1_RENDER_TARGET_TYPE_SOFTWARE);
            let rt = match preferred {
                RenderBackend::Hardware => {
                    Self::create_target(&factory, D2D1_RENDER_TARGET_TYPE_HARDWARE)
                        .or_else(|_| software())?
                }
                RenderBackend::Software => software()?,
            };

            let stroke_props = D2D1_STROKE_STYLE_PROPERTIES {
                startCap: D2D1_CAP_STYLE_ROUND,
                endCap: D2D1_CAP_STYLE_ROUND,
                ..Default::default()
            };
            let round_stroke = factory.CreateStrokeStyle(&stroke_props, None)?;
            let mem_dc = CreateCompatibleDC(None);
            if mem_dc.is_invalid() {
                return Err(windows_core::Error::from_thread());
            }

            Ok(Self {
                cache: Default::default(),
                presenter: super::presenter::Presenter::new(preferred),
                factory,
                dwrite,
                rt,
                round_stroke,
                recovery: Recovery::Ready,
                mem_dc,
                bitmap: None,
                shared: None,
                old_obj: None,
                width: 0,
                height: 0,
            })
        }
    }

    pub fn ensure_size(&mut self, width: i32, height: i32) -> bool {
        let w = width.max(1);
        let h = height.max(1);
        if self.width == w && self.height == h && self.bitmap.is_some() {
            return true;
        }
        self.resize(w, h, false)
    }
    fn resize(&mut self, w: i32, h: i32, shared: bool) -> bool {
        self.release_bitmap();
        let mapped = if shared {
            SharedBitmap::new(&self.factory, w as u32, h as u32).ok()
        } else {
            None
        };
        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
        unsafe {
            if let Ok(bm) = CreateDIBSection(
                Some(self.mem_dc),
                &bmi,
                DIB_RGB_COLORS,
                &mut bits,
                mapped.as_ref().map(|m| *m.section),
                0,
            ) {
                let old = SelectObject(self.mem_dc, bm.into());
                if old.is_invalid() {
                    let _ = DeleteObject(bm.into());
                    return false;
                }
                self.shared = mapped;
                self.bitmap = Some(bm);
                self.old_obj = Some(old);
                self.width = w;
                self.height = h;
                return true;
            }
        }
        false
    }

    pub fn render<F>(&mut self, dst_hdc: HDC, px_w: i32, px_h: i32, dpi: u32, draw_fn: F)
    where
        F: FnOnce(&ID2D1RenderTarget, &IDWriteFactory, &ID2D1StrokeStyle, f32, f32),
    {
        self.render_with_background(dst_hdc, px_w, px_h, dpi, None, draw_fn);
    }
    /// Solid backgrounds can be cleared directly on the destination DC.
    /// Transparent windows keep their 32-bit DIB to preserve backdrop alpha.
    pub fn render_with_background<F>(
        &mut self,
        dst_hdc: HDC,
        px_w: i32,
        px_h: i32,
        dpi: u32,
        background: Option<D2D1_COLOR_F>,
        draw_fn: F,
    ) where
        F: FnOnce(&ID2D1RenderTarget, &IDWriteFactory, &ID2D1StrokeStyle, f32, f32),
    {
        self.render_region(
            dst_hdc,
            (px_w, px_h),
            dpi,
            background,
            RECT {
                right: px_w,
                bottom: px_h,
                ..Default::default()
            },
            draw_fn,
        );
    }

    /// Present only the physical update rectangle. The draw callback still sees
    /// the full logical client size and origin, including in nested viewports.
    /// Returns false for an empty update or a failed draw or presentation.
    /// Window hosts can then check [Self::take_recovery_redraw].
    pub fn render_region<F>(
        &mut self,
        dst_hdc: HDC,
        (px_w, px_h): (i32, i32),
        dpi: u32,
        background: Option<D2D1_COLOR_F>,
        dirty: RECT,
        draw_fn: F,
    ) -> bool
    where
        F: FnOnce(&ID2D1RenderTarget, &IDWriteFactory, &ID2D1StrokeStyle, f32, f32),
    {
        self.render_regions(
            dst_hdc,
            (px_w, px_h),
            dpi,
            background,
            dirty.into(),
            draw_fn,
        )
    }

    /// Project the frame once. Only the requested physical rectangles are
    /// copied out of the scratch DIB, even when their bounds span the client.
    pub fn render_regions<F>(
        &mut self,
        dst_hdc: HDC,
        (px_w, px_h): (i32, i32),
        dpi: u32,
        background: Option<D2D1_COLOR_F>,
        dirty: DamageSet,
        draw_fn: F,
    ) -> bool
    where
        F: FnOnce(&ID2D1RenderTarget, &IDWriteFactory, &ID2D1StrokeStyle, f32, f32),
    {
        // An offscreen caller may have started a new draw without consuming
        // the previous request. Never attribute it to this paint.
        self.take_recovery_redraw();
        let dirty = dirty.clipped((px_w, px_h));
        let rc = dirty.bounds();
        if rc.left >= rc.right || rc.top >= rc.bottom || dst_hdc.is_invalid() {
            return false;
        }
        let clear = background.unwrap_or_default();
        let scale = (dpi.max(1) as f32) / 96.0;
        let dip_w = px_w as f32 / scale;
        let dip_h = px_h as f32 / scale;
        // DirectWrite can round a glyph baseline differently when the tile
        // starts at a fractional DIP. Pad back to an integral DIP in scratch
        // space, then copy exactly the requested pixels into the destination.
        let (mut a, mut b) = (dpi.max(1), 96);
        while b != 0 {
            (a, b) = (b, a % b);
        }
        let step = dpi.max(1) / a;
        let dx = (rc.left as u32 % step) as i32;
        let dy = (rc.top as u32 % step) as i32;
        let w = rc.right - rc.left + dx;
        let h = rc.bottom - rc.top + dy;

        unsafe {
            self.rt.SetDpi(dpi.max(1) as f32, dpi.max(1) as f32);
            let direct = dirty.rects().len() == 1
                && clear.a == 1.
                && dx == 0
                && dy == 0
                && match self.rt.BindDC(dst_hdc, &rc) {
                    Ok(()) => true,
                    Err(error) if error.code() == D2DERR_RECREATE_TARGET => {
                        self.draw_error(error);
                        return false;
                    }
                    Err(_) => false,
                };
            if !direct {
                // Only the tile is copied out. Bind it at the scratch origin
                // and reuse a larger DIB rather than reallocating every tile.
                let fits = self.width >= w && self.height >= h;
                let sparse = dirty.rects().len() > 1 && self.backend() == RenderBackend::Software;
                if (!fits || (sparse && self.shared.is_none())) && !self.resize(w, h, sparse) {
                    return false;
                }
                let source = RECT {
                    right: w,
                    bottom: h,
                    ..Default::default()
                };
                if self.shared.is_none()
                    && let Err(error) = self.rt.BindDC(self.mem_dc, &source)
                {
                    self.draw_error(error);
                    return false;
                }
            }
            let rt: &ID2D1RenderTarget = if !direct && let Some(mapped) = &self.shared {
                // Complete preceding GDI reads before modifying the same pages.
                let _ = GdiFlush();
                mapped.target.SetDpi(dpi.max(1) as f32, dpi.max(1) as f32);
                &mapped.target
            } else {
                &self.rt
            };
            rt.BeginDraw();
            // A shared WIC target survives the large update that allocated
            // it. Bound the next single tile exactly as BindDC would.
            let clip = !direct && self.shared.is_some() && dirty.rects().len() == 1;
            let mut drawing = Drawing {
                target: Some(rt),
                clip,
            };
            if clip {
                rt.PushAxisAlignedClip(
                    &super::rect_f(0., 0., w as f32 / scale, h as f32 / scale),
                    D2D1_ANTIALIAS_MODE_ALIASED,
                );
            }
            if dirty.rects().len() == 1 {
                rt.Clear(Some(&clear));
            } else {
                for r in dirty.rects() {
                    let clip = super::rect_f(
                        (r.left - rc.left + dx) as f32 / scale,
                        (r.top - rc.top + dy) as f32 / scale,
                        (r.right - r.left) as f32 / scale,
                        (r.bottom - r.top) as f32 / scale,
                    );
                    rt.PushAxisAlignedClip(&clip, D2D1_ANTIALIAS_MODE_ALIASED);
                    rt.Clear(Some(&clear));
                    rt.PopAxisAlignedClip();
                }
            }
            rt.SetTransform(&Matrix3x2::translation(
                ((dx - rc.left) as f32) / scale,
                ((dy - rc.top) as f32) / scale,
            ));
            let tiles = dirty.tiles((px_w, px_h), (rc.left - dx, rc.top - dy), scale);
            self.cache.scope(rt, &self.dwrite, tiles, || {
                draw_fn(rt, &self.dwrite, &self.round_stroke, dip_w, dip_h)
            });
            let result = drawing.finish();
            drop(drawing);
            if let Err(error) = result {
                self.draw_error(error);
                return false;
            }
            let presented = direct
                || dirty.rects().iter().all(|r| {
                    BitBlt(
                        dst_hdc,
                        r.left,
                        r.top,
                        r.right - r.left,
                        r.bottom - r.top,
                        Some(self.mem_dc),
                        dx + r.left - rc.left,
                        dy + r.top - rc.top,
                        SRCCOPY,
                    )
                    .is_ok()
                });
            if presented {
                self.recovery = Recovery::Ready;
            }
            presented
        }
    }

    pub fn release_bitmap(&mut self) {
        unsafe {
            if let Some(old) = self.old_obj.take() {
                SelectObject(self.mem_dc, old);
            }
            if let Some(bm) = self.bitmap.take() {
                let _ = DeleteObject(bm.into());
            }
        }
        if self.shared.take().is_some() {
            self.cache.clear_target();
        }
        self.width = 0;
        self.height = 0;
    }
}

impl Drop for D2dCanvas {
    fn drop(&mut self) {
        self.release_bitmap();
        unsafe {
            if !self.mem_dc.is_invalid() {
                let _ = DeleteDC(self.mem_dc);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        draw::{fill_rect, rect_f, with_opacity},
        rgb,
    };
    use windows::Win32::Graphics::Gdi::{GdiFlush, GetPixel};
    use windows_numerics::Matrix3x2;

    #[test]
    fn disjoint_partial_paints_run_once_and_do_not_copy_pixels_in_the_gap() {
        let mut canvas = D2dCanvas::new().unwrap();
        let mut target = D2dCanvas::new().unwrap();
        assert!(target.ensure_size(160, 120));
        let mut dirty = DamageSet::from(RECT {
            left: 11,
            top: 5,
            right: 41,
            bottom: 21,
        });
        dirty.insert(RECT {
            left: 106,
            top: 71,
            right: 157,
            bottom: 93,
        });
        for dpi in [96, 144, 216] {
            canvas.render_with_background(
                target.mem_dc,
                160,
                120,
                dpi,
                Some(rgb(0x000000)),
                |_, _, _, _, _| {},
            );
            let mut calls = 0;
            assert!(canvas.render_regions(
                target.mem_dc,
                (160, 120),
                dpi,
                None,
                dirty,
                |rt, _, _, w, h| {
                    calls += 1;
                    fill_rect(rt, rect_f(0., 0., w, h), rgb(0xffffff));
                }
            ));
            assert_eq!(calls, 1);
            assert!(canvas.shared.is_some());
            unsafe {
                let _ = GdiFlush();
                assert_eq!(GetPixel(target.mem_dc, 11, 5).0, 0xffffff);
                assert_eq!(GetPixel(target.mem_dc, 156, 92).0, 0xffffff);
                assert_eq!(GetPixel(target.mem_dc, 157, 92).0, 0);
                assert_eq!(GetPixel(target.mem_dc, 51, 51).0, 0);
            }
            let shared = canvas.bitmap;
            let scratch_pixel = unsafe { GetPixel(canvas.mem_dc, 101, 69) };
            assert!(canvas.render_region(
                target.mem_dc,
                (160, 120),
                dpi,
                None,
                dirty.rects()[0],
                |rt, _, _, w, h| fill_rect(rt, rect_f(0., 0., w, h), rgb(0x000000))
            ));
            assert_eq!(canvas.bitmap, shared);
            unsafe {
                let _ = GdiFlush();
                assert_eq!(GetPixel(target.mem_dc, 11, 5).0, 0);
                assert_eq!(GetPixel(target.mem_dc, 156, 92).0, 0xffffff);
                assert_eq!(GetPixel(canvas.mem_dc, 101, 69), scratch_pixel);
            }
        }
    }

    #[test]
    fn window_target_preserves_dirty_bounds_and_recovers_on_software() {
        let mut canvas = D2dCanvas::for_window().unwrap();
        let mut target = D2dCanvas::new().unwrap();
        assert_eq!(target.backend(), RenderBackend::Software);
        assert!(target.ensure_size(48, 32));
        let accelerated =
            D2dCanvas::create_target(&canvas.factory, D2D1_RENDER_TARGET_TYPE_HARDWARE).is_ok();
        assert_eq!(canvas.backend() == RenderBackend::Hardware, accelerated);
        eprintln!("window target: {:?}", canvas.backend());
        let tile = RECT {
            left: 12,
            top: 8,
            right: 30,
            bottom: 24,
        };
        for background in [None, Some(rgb(0x123456))] {
            canvas.render_with_background(
                target.mem_dc,
                48,
                32,
                144,
                Some(rgb(0xff0000)),
                |_, _, _, _, _| {},
            );
            assert!(canvas.render_region(
                target.mem_dc,
                (48, 32),
                144,
                background,
                tile,
                |rt, _, _, _, _| fill_rect(rt, rect_f(8., 6., 8., 8.), rgb(0x00ff00))
            ));
            unsafe {
                let _ = GdiFlush();
                assert_eq!(GetPixel(target.mem_dc, 11, 14).0, 0x0000ff);
                assert_eq!(GetPixel(target.mem_dc, 16, 14).0, 0x00ff00);
            }
        }
        canvas.draw_error(D2DERR_RECREATE_TARGET.into());
        assert_eq!(canvas.backend(), RenderBackend::Software);
        assert!(canvas.take_recovery_redraw());
        assert!(canvas.render_region(
            target.mem_dc,
            (48, 32),
            144,
            None,
            tile,
            |rt, _, _, _, _| {
                fill_rect(rt, rect_f(8., 6., 8., 8.), rgb(0x0000ff));
            }
        ));
        unsafe {
            let _ = GdiFlush();
            assert_eq!(GetPixel(target.mem_dc, 16, 14).0, 0xff0000);
        }
    }

    #[test]
    fn small_transparent_updates_reuse_scratch_and_observe_in_place_pixel_changes() {
        use crate::draw::draw_pixels;
        let mut canvas = D2dCanvas::new().unwrap();
        let mut target = D2dCanvas::new().unwrap();
        assert!(target.ensure_size(240, 180));
        let mut tile = RECT {
            left: 110,
            top: 64,
            right: 124,
            bottom: 76,
        };
        let mut pixels = [0xffff0000, 0xff00ff00];
        for (size, expected) in [
            ((2, 1), 0x0000ff),
            ((2, 1), 0x0000ff),
            ((1, 2), 0x00ff00),
            ((2, 1), 0xff0000),
        ] {
            if expected == 0xff0000 {
                pixels[0] = 0xff0000ff;
            }
            assert!(canvas.render_region(
                target.mem_dc,
                (240, 180),
                96,
                None,
                tile,
                |rt, _, _, _, _| {
                    let dst = rect_f(110., 64., 8., 8.);
                    draw_pixels(rt, &pixels, size, dst);
                    assert!(
                        cache::image(rt, dst, size.0, &pixels, || panic!("redundant upload"))
                            .is_some()
                    );
                }
            ));
            unsafe {
                let _ = GdiFlush();
                assert_eq!(GetPixel(target.mem_dc, 112, 70).0, expected);
            }
            assert_eq!((canvas.width, canvas.height), (14, 12));
            tile.right -= 1;
            tile.bottom -= 1;
        }
    }

    #[test]
    fn unwind_and_device_loss_leave_the_next_draw_usable() {
        use std::panic::{AssertUnwindSafe, catch_unwind};
        use windows_core::Interface;
        let mut canvas = D2dCanvas::new().unwrap();
        let mut target = D2dCanvas::new().unwrap();
        assert!(target.ensure_size(60, 40));
        let tile = RECT {
            left: 5,
            top: 6,
            right: 44,
            bottom: 38,
        };
        let interrupted = catch_unwind(AssertUnwindSafe(|| {
            canvas.render_region(target.mem_dc, (60, 40), 96, None, tile, |_, _, _, _, _| {
                panic!("custom painter")
            });
        }));
        assert!(interrupted.is_err());
        let mut transform = Matrix3x2::identity();
        unsafe {
            canvas.rt.GetTransform(&mut transform);
        }
        assert_eq!(transform, Matrix3x2::identity());
        let frame = |canvas: &mut D2dCanvas| {
            assert!(canvas.render_region(
                target.mem_dc,
                (60, 40),
                96,
                None,
                tile,
                |rt, _, _, _, _| {
                    fill_rect(rt, rect_f(6., 8., 20., 20.), rgb(0xffffff));
                }
            ));
        };
        frame(&mut canvas);
        let previous = canvas.rt.clone();
        canvas.draw_error(D2DERR_RECREATE_TARGET.into());
        assert_ne!(canvas.rt.as_raw(), previous.as_raw());
        frame(&mut canvas);
    }

    #[test]
    fn recovery_requests_one_redraw_until_a_frame_is_presented() {
        use windows::Win32::Foundation::E_FAIL;
        let mut canvas = D2dCanvas::new().unwrap();
        let mut target = D2dCanvas::new().unwrap();
        assert!(target.ensure_size(16, 16));
        let frame = RECT {
            right: 16,
            bottom: 16,
            ..Default::default()
        };
        for background in [None, Some(rgb(0x123456))] {
            canvas.draw_error(E_FAIL.into());
            assert!(!canvas.take_recovery_redraw());
            canvas.draw_error(D2DERR_RECREATE_TARGET.into());
            assert!(canvas.take_recovery_redraw());
            assert!(!canvas.take_recovery_redraw());

            // An empty paint does not count as recovery. Losing the target
            // again before a successful frame must not trigger another paint.
            assert!(!canvas.render_region(
                target.mem_dc,
                (16, 16),
                96,
                background,
                RECT::default(),
                |_, _, _, _, _| unreachable!()
            ));
            canvas.draw_error(D2DERR_RECREATE_TARGET.into());
            assert!(!canvas.take_recovery_redraw());
            assert!(canvas.render_region(
                target.mem_dc,
                (16, 16),
                96,
                background,
                frame,
                |_, _, _, _, _| {}
            ));
        }
    }

    #[test]
    fn a_narrow_icon_can_overhang_into_a_neighboring_tile() {
        use crate::draw::draw_fluent_icon;
        let mut canvas = D2dCanvas::new().unwrap();
        let mut full = D2dCanvas::new().unwrap();
        let mut tiled = D2dCanvas::new().unwrap();
        assert!(full.ensure_size(80, 56) && tiled.ensure_size(80, 56));
        let tile = RECT {
            left: 8,
            top: 4,
            right: 32,
            bottom: 52,
        };
        // Even the two-pixel guard falls short of the icon's layout box.
        let paint =
            |rt: &ID2D1RenderTarget, dw: &IDWriteFactory, _: &ID2D1StrokeStyle, _: f32, _: f32| {
                draw_fluent_icon(
                    rt,
                    dw,
                    "\u{E711}",
                    rect_f(36., 4., 2., 48.),
                    36.,
                    rgb(0xffffff),
                );
            };
        for bg in [None, Some(rgb(0))] {
            canvas.render_with_background(full.mem_dc, 80, 56, 96, bg, paint);
            assert!(canvas.render_region(tiled.mem_dc, (80, 56), 96, bg, tile, paint));
            let mut covered = false;
            unsafe {
                let _ = GdiFlush();
                for y in tile.top..tile.bottom {
                    for x in tile.left..tile.right {
                        let color = GetPixel(full.mem_dc, x, y).0;
                        covered |= color != 0;
                        assert_eq!(GetPixel(tiled.mem_dc, x, y).0, color);
                    }
                }
            }
            assert!(covered);
        }
    }

    #[test]
    fn dirty_tile_matches_full_frame_without_touching_neighbors() {
        // All three DCs are private memory bitmaps. Neither a desktop DC
        // nor an HWND is needed to exercise the actual D2D BindDC path.
        let mut canvas = D2dCanvas::new().unwrap();
        let mut reference = D2dCanvas::new().unwrap();
        let mut tiled = D2dCanvas::new().unwrap();
        const SIZE: (i32, i32) = (108, 81);
        let (w, h) = SIZE;
        assert!(reference.ensure_size(w, h) && tiled.ensure_size(w, h));
        let tile = RECT {
            left: 17,
            top: 13,
            right: 83,
            bottom: 67,
        };
        for dpi in [96, 120, 144, 168, 216] {
            let scale = dpi as f32 / 96.;
            for background in [None, Some(rgb(0x123456))] {
                let paint = |rt: &ID2D1RenderTarget,
                             _: &IDWriteFactory,
                             _: &ID2D1StrokeStyle,
                             width: f32,
                             height: f32| {
                    assert_eq!((width, height), (w as f32 / scale, h as f32 / scale));
                    fill_rect(rt, rect_f(12., 10., 13., 14.), rgb(0x00ff00));
                    let mut parent = Matrix3x2::identity();
                    unsafe {
                        rt.GetTransform(&mut parent);
                        rt.SetTransform(&(Matrix3x2::translation(8., -4.) * parent));
                    }
                    with_opacity(rt, 0.5, || {
                        fill_rect(rt, rect_f(12., 20., 18., 11.), rgb(0xff0000));
                    });
                    unsafe {
                        rt.SetTransform(&parent);
                    }
                };
                canvas.render_with_background(reference.mem_dc, w, h, dpi, background, paint);
                canvas.render_with_background(
                    tiled.mem_dc,
                    w,
                    h,
                    dpi,
                    Some(rgb(0xff00ff)),
                    |_, _, _, _, _| {},
                );
                canvas.render_region(tiled.mem_dc, SIZE, dpi, background, tile, paint);
                unsafe {
                    let _ = GdiFlush();
                    for y in 0..h {
                        for x in 0..w {
                            let inside = (tile.left..tile.right).contains(&x)
                                && (tile.top..tile.bottom).contains(&y);
                            let expected = if inside {
                                GetPixel(reference.mem_dc, x, y).0
                            } else {
                                0xff00ff
                            };
                            assert_eq!(
                                GetPixel(tiled.mem_dc, x, y).0,
                                expected,
                                "pixel ({x},{y}), dpi {dpi}, bg {background:?}"
                            );
                        }
                    }
                    let mut current = Matrix3x2::identity();
                    canvas.rt.GetTransform(&mut current);
                    assert_eq!(current, Matrix3x2::identity());
                }
            }
        }
    }

    #[test]
    fn directwrite_caret_and_click_map_are_independent_of_the_dirty_tile() {
        use crate::{
            Input, Ui,
            primitives::{Composition, TextEdit},
            theme::ThemePalette,
        };
        let pal = ThemePalette::standard(false, rgb(0x305cb0));
        let mut canvas = D2dCanvas::new().unwrap();
        let mut target = D2dCanvas::new().unwrap();
        assert!(target.ensure_size(320, 120));
        let mut input = Input::<u8>::default();
        input.focus = Some(1);
        let full = RECT {
            left: 0,
            top: 0,
            right: 320,
            bottom: 120,
        };
        let tile = RECT {
            left: 36,
            top: 18,
            right: 210,
            bottom: 95,
        };
        let mut draw = |edit: &TextEdit, dirty| {
            input.begin_offscreen(true, 144, dirty);
            canvas.render_region(
                target.mem_dc,
                (320, 120),
                144,
                Some(pal.window_bg),
                dirty,
                |rt, dw, _, width, height| {
                    let mut ui = Ui {
                        rt,
                        dw,
                        width,
                        height,
                        scale: 1.5,
                        pal: &pal,
                        input: &mut input,
                        left: 0.,
                        padding: 0.,
                    };
                    ui.viewport(13., -8., rect_f(10., 6., 194., 60.), |ui| {
                        ui.text_box(rect_f(20., 24., 128., 32.), 1, "Name", edit);
                    });
                    ui.finish(|_| false);
                },
            );
            input.text_caret().unwrap()
        };
        let mut edit = TextEdit::new("A中😀Z");
        let end = draw(&edit, full);
        assert_eq!(draw(&edit, tile), end);
        assert!(edit.place_caret(43., false));
        assert_eq!(edit.caret(), 0);
        let start = draw(&edit, tile);
        assert_eq!(start.left, 66);
        assert!(end.left > start.left);
        edit.composition(&Composition::Update {
            text: "zhong".into(),
            caret: 4,
        });
        assert!(draw(&edit, tile).left > start.left);
        assert_eq!(edit.text(), "A中😀Z");
        edit.composition(&Composition::Cancel);
        assert!(edit.place_caret(210., true));
        assert_eq!(edit.selected_text(), "A中😀Z");
        draw(&edit, tile);
    }

    #[test]
    fn clips_tiles_to_the_client_and_ignores_empty_updates() {
        let mut canvas = D2dCanvas::new().unwrap();
        let mut target = D2dCanvas::new().unwrap();
        assert!(target.ensure_size(32, 32));
        canvas.render_region(
            target.mem_dc,
            (32, 32),
            96,
            None,
            RECT {
                left: -2,
                top: 7,
                right: 120,
                bottom: 60,
            },
            |rt, _, _, _, _| {
                let size = unsafe { rt.GetPixelSize() };
                assert_eq!((size.width, size.height), (32, 25));
            },
        );
        canvas.render_region(
            target.mem_dc,
            (32, 32),
            96,
            None,
            RECT {
                left: 88,
                top: 5,
                right: 120,
                bottom: 60,
            },
            |_, _, _, _, _| panic!("outside client"),
        );
    }
}
