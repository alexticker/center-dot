//! Direct2D DC render target with a reusable 32-bit DIB for alpha surfaces.
use super::cache;
use windows::Win32::{
    Foundation::RECT,
    Graphics::{
        Direct2D::{
            Common::{D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_PIXEL_FORMAT},
            D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, D2D1_CAP_STYLE_ROUND,
            D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_FEATURE_LEVEL_DEFAULT,
            D2D1_RENDER_TARGET_PROPERTIES, D2D1_RENDER_TARGET_TYPE_SOFTWARE,
            D2D1_RENDER_TARGET_USAGE_NONE, D2D1_STROKE_STYLE_PROPERTIES,
            D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE, D2D1CreateFactory, ID2D1DCRenderTarget,
            ID2D1Factory, ID2D1StrokeStyle,
        },
        DirectWrite::{DWRITE_FACTORY_TYPE_SHARED, DWriteCreateFactory, IDWriteFactory},
        Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM,
        Gdi::{
            BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BitBlt, CreateCompatibleDC, CreateDIBSection,
            DIB_RGB_COLORS, DeleteDC, DeleteObject, HBITMAP, HDC, HGDIOBJ, SRCCOPY, SelectObject,
        },
    },
};
/// Reusable 32bpp premultiplied offscreen DIB + Software Direct2D RenderTarget.
pub struct D2dCanvas {
    pub(super) cache: cache::Cache,
    #[allow(dead_code)]
    pub factory: ID2D1Factory,
    pub dwrite: IDWriteFactory,
    pub rt: ID2D1DCRenderTarget,
    pub round_stroke: ID2D1StrokeStyle,
    mem_dc: HDC,
    bitmap: Option<HBITMAP>,
    old_obj: Option<HGDIOBJ>,
    width: i32,
    height: i32,
}

impl D2dCanvas {
    pub fn new() -> windows_core::Result<Self> {
        unsafe {
            let factory: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let dwrite: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;

            let rt_props = D2D1_RENDER_TARGET_PROPERTIES {
                r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                },
                dpiX: 96.0,
                dpiY: 96.0,
                usage: D2D1_RENDER_TARGET_USAGE_NONE,
                minLevel: D2D1_FEATURE_LEVEL_DEFAULT,
            };
            let rt = factory.CreateDCRenderTarget(&rt_props)?;
            rt.SetAntialiasMode(D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
            rt.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);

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
                factory,
                dwrite,
                rt,
                round_stroke,
                mem_dc,
                bitmap: None,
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
        self.release_bitmap();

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
            if let Ok(bm) =
                CreateDIBSection(Some(self.mem_dc), &bmi, DIB_RGB_COLORS, &mut bits, None, 0)
            {
                let old = SelectObject(self.mem_dc, bm.into());
                if old.is_invalid() {
                    let _ = DeleteObject(bm.into());
                    return false;
                }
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
        F: FnOnce(&ID2D1DCRenderTarget, &IDWriteFactory, &ID2D1StrokeStyle, f32, f32),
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
        F: FnOnce(&ID2D1DCRenderTarget, &IDWriteFactory, &ID2D1StrokeStyle, f32, f32),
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

    /// Bind only the physical update rectangle. The draw callback still sees
    /// the full logical client size and origin, including in nested viewports.
    /// Returns false for an empty update or a failed draw or presentation.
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
        F: FnOnce(&ID2D1DCRenderTarget, &IDWriteFactory, &ID2D1StrokeStyle, f32, f32),
    {
        use windows_numerics::Matrix3x2;
        let rc = RECT {
            left: dirty.left.max(0),
            top: dirty.top.max(0),
            right: dirty.right.min(px_w),
            bottom: dirty.bottom.min(px_h),
        };
        if rc.left >= rc.right || rc.top >= rc.bottom || dst_hdc.is_invalid() {
            return false;
        }
        let clear = background.unwrap_or_default();
        let scale = (dpi.max(1) as f32) / 96.0;
        let dip_w = px_w as f32 / scale;
        let dip_h = px_h as f32 / scale;

        unsafe {
            self.rt.SetDpi(dpi.max(1) as f32, dpi.max(1) as f32);
            let direct = clear.a == 1. && self.rt.BindDC(dst_hdc, &rc).is_ok();
            if !direct
                && (!self.ensure_size(px_w, px_h) || self.rt.BindDC(self.mem_dc, &rc).is_err())
            {
                return false;
            }
            self.rt.BeginDraw();
            self.rt.Clear(Some(&clear));
            self.rt.SetTransform(&Matrix3x2::translation(
                -(rc.left as f32) / scale,
                -(rc.top as f32) / scale,
            ));
            self.cache.scope(&self.rt, &self.dwrite, || {
                draw_fn(&self.rt, &self.dwrite, &self.round_stroke, dip_w, dip_h)
            });
            self.rt.SetTransform(&Matrix3x2::identity());
            self.rt.EndDraw(None, None).is_ok()
                && (direct
                    || BitBlt(
                        dst_hdc,
                        rc.left,
                        rc.top,
                        rc.right - rc.left,
                        rc.bottom - rc.top,
                        Some(self.mem_dc),
                        rc.left,
                        rc.top,
                        SRCCOPY,
                    )
                    .is_ok())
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
        for dpi in [96, 144, 216] {
            let scale = dpi as f32 / 96.;
            for background in [None, Some(rgb(0x123456))] {
                let paint = |rt: &ID2D1DCRenderTarget,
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
