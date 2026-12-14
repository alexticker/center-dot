//! A flip-sequential composition swapchain. Only Direct2D commands are
//! replayed for disjoint clips, never application or input callbacks.
mod accent;
use super::{FrameReport, WindowTarget, cache::Cache, rect_f};
use accent::Indicator;
use std::time::Instant;
use windows::Win32::{
    Foundation::{E_FAIL, HWND, RECT},
    Graphics::{
        Direct2D::{Common::*, *},
        Direct3D::D3D_DRIVER_TYPE_HARDWARE,
        Direct3D11::{D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_SDK_VERSION, D3D11CreateDevice},
        DirectComposition::{
            DCompositionCreateDevice, IDCompositionDevice, IDCompositionTarget, IDCompositionVisual,
        },
        DirectWrite::IDWriteFactory,
        Dxgi::{Common::*, *},
    },
};
use windows_core::{Interface, Result};
use windows_numerics::Matrix3x2;

pub(super) struct Composition {
    pub hwnd: HWND,
    pub name: String,
    swap: IDXGISwapChain1,
    compositor: IDCompositionDevice,
    target: IDCompositionTarget,
    root: IDCompositionVisual,
    context: ID2D1DeviceContext,
    image: Option<ID2D1Bitmap1>,
    indicator: Option<Indicator>,
    size: (i32, i32),
    dpi: u32,
    #[cfg(test)]
    pub fault: Option<Fault>,
    #[cfg(test)]
    pub readback: Option<Vec<u8>>,
}

#[cfg(test)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Fault {
    EndDraw,
    Present,
    Commit,
}

fn properties(dpi: u32) -> D2D1_BITMAP_PROPERTIES1 {
    D2D1_BITMAP_PROPERTIES1 {
        pixelFormat: D2D1_PIXEL_FORMAT {
            format: DXGI_FORMAT_B8G8R8A8_UNORM,
            alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
        },
        dpiX: dpi as f32,
        dpiY: dpi as f32,
        bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
        ..Default::default()
    }
}

impl Composition {
    pub fn new(factory: &ID2D1Factory, hwnd: HWND, size: (i32, i32)) -> Result<Self> {
        unsafe {
            let mut device = None;
            D3D11CreateDevice(
                None,
                D3D_DRIVER_TYPE_HARDWARE,
                Default::default(),
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                None,
                D3D11_SDK_VERSION,
                Some(&mut device),
                None,
                None,
            )?;
            let device = device.ok_or(E_FAIL)?;
            let dxgi: IDXGIDevice = device.cast()?;
            let adapter = dxgi.GetAdapter()?;
            let desc = adapter.GetDesc()?;
            let name = String::from_utf16_lossy(&desc.Description)
                .trim_end_matches('\0')
                .to_string();
            let factory2: IDXGIFactory2 = adapter.GetParent()?;
            let description = DXGI_SWAP_CHAIN_DESC1 {
                Width: size.0 as u32,
                Height: size.1 as u32,
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                SampleDesc: DXGI_SAMPLE_DESC {
                    Count: 1,
                    Quality: 0,
                },
                BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
                BufferCount: 2,
                Scaling: DXGI_SCALING_STRETCH,
                SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL,
                AlphaMode: DXGI_ALPHA_MODE_PREMULTIPLIED,
                ..Default::default()
            };
            let swap = factory2.CreateSwapChainForComposition(&device, &description, None)?;
            let d2d = factory.cast::<ID2D1Factory1>()?.CreateDevice(&dxgi)?;
            let context = d2d.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?;
            context.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            let compositor: IDCompositionDevice = DCompositionCreateDevice(&dxgi)?;
            let target = compositor.CreateTargetForHwnd(hwnd, true)?;
            let root = compositor.CreateVisual()?;
            root.SetContent(&swap)?;
            target.SetRoot(&root)?;
            Ok(Self {
                hwnd,
                name,
                swap,
                compositor,
                target,
                root,
                context,
                image: None,
                indicator: None,
                size,
                dpi: 0,
                #[cfg(test)]
                fault: None,
                #[cfg(test)]
                readback: None,
            })
        }
    }

    fn prepare(&mut self, target: WindowTarget, report: &mut FrameReport) -> Result<bool> {
        let fresh = self.size != target.size || self.dpi != target.dpi || self.image.is_none();
        if fresh {
            unsafe {
                self.context.SetTarget(None);
                self.image = None;
                if self.size != target.size {
                    self.swap.ResizeBuffers(
                        0,
                        target.size.0 as u32,
                        target.size.1 as u32,
                        DXGI_FORMAT_UNKNOWN,
                        DXGI_SWAP_CHAIN_FLAG(0),
                    )?;
                }
                let surface: IDXGISurface = self.swap.GetBuffer(0)?;
                self.image = Some(
                    self.context
                        .CreateBitmapFromDxgiSurface(&surface, Some(&properties(target.dpi)))?,
                );
                self.size = target.size;
                self.dpi = target.dpi;
                self.context.SetDpi(self.dpi as f32, self.dpi as f32);
                report.dirty = RECT {
                    right: self.size.0,
                    bottom: self.size.1,
                    ..Default::default()
                }
                .into();
            }
        }
        Ok(fresh)
    }

    pub fn present<F>(
        &mut self,
        target: WindowTarget,
        report: &mut FrameReport,
        cache: &mut Cache,
        dw: &IDWriteFactory,
        stroke: &ID2D1StrokeStyle,
        draw: F,
    ) -> Result<()>
    where
        F: FnOnce(
            &ID2D1RenderTarget,
            &IDWriteFactory,
            &ID2D1StrokeStyle,
            f32,
            f32,
            crate::draw::DamageSet,
        ),
    {
        let fresh = self.prepare(target, report)?;
        let dirty = report.dirty;
        let scale = self.dpi as f32 / 96.;
        let dc = &self.context;
        let bitmap = self.image.as_ref().unwrap();
        let clear = target.background.unwrap_or_default();
        let capture = cache.layers.compose_motion;
        cache.layers.capture = capture;
        cache.layers.accent = None;
        let run = || {
            cache.scope(dc, dw, dirty.tiles(self.size, (0, 0), scale), || {
                draw(
                    dc,
                    dw,
                    stroke,
                    self.size.0 as f32 / scale,
                    self.size.1 as f32 / scale,
                    dirty,
                )
            })
        };
        unsafe {
            if let [rect] = dirty.rects() {
                dc.SetTarget(bitmap);
                draw_frame(dc, Some(*rect), scale, || {
                    dc.Clear(Some(&clear));
                    run();
                })?;
            } else {
                let commands = dc.CreateCommandList()?;
                dc.SetTarget(&commands);
                draw_frame(dc, None, scale, run)?;
                dc.SetTarget(bitmap);
                commands.Close()?;
                for &rect in dirty.rects() {
                    draw_frame(dc, Some(rect), scale, || {
                        dc.Clear(Some(&clear));
                        dc.DrawImage(
                            &commands,
                            None,
                            None,
                            D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR,
                            D2D1_COMPOSITE_MODE_SOURCE_OVER,
                        );
                    })?;
                }
            }
            dc.SetTarget(None);
        }
        cache.layers.capture = false;
        #[cfg(test)]
        if let Some(pixels) = &mut self.readback {
            unsafe {
                let props = D2D1_BITMAP_PROPERTIES1 {
                    bitmapOptions: D2D1_BITMAP_OPTIONS_CANNOT_DRAW | D2D1_BITMAP_OPTIONS_CPU_READ,
                    ..properties(self.dpi)
                };
                let dims = bitmap.GetPixelSize();
                let staging = dc.CreateBitmap(dims, None, 0, &props)?;
                staging.CopyFromBitmap(None, bitmap, None)?;
                let map = staging.Map(D2D1_MAP_OPTIONS_READ)?;
                let stride = dims.width as usize * 4;
                pixels.resize(stride * dims.height as usize, 0);
                for r in dirty.rects() {
                    for row in r.top as usize..r.bottom as usize {
                        let x = r.left as usize * 4;
                        let src = map.bits.add(row * map.pitch as usize + x);
                        let dst =
                            &mut pixels[row * stride + x..row * stride + r.right as usize * 4];
                        dst.copy_from_slice(std::slice::from_raw_parts(src, dst.len()));
                    }
                }
                staging.Unmap()?;
            }
        }
        #[cfg(test)]
        if self.fault == Some(Fault::EndDraw) {
            return Err(E_FAIL.into());
        }
        let changed = Indicator::update(
            &mut self.indicator,
            cache.layers.accent.take(),
            &self.compositor,
            &self.root,
            &self.context,
            self.dpi,
        )?;
        // Every pixel in the submission is cleared and redrawn. Outside
        // these regions the flip-model compositor preserves previous content.
        // Submit the entire first frame after any size or DPI change.
        let params = if fresh {
            DXGI_PRESENT_PARAMETERS::default()
        } else {
            DXGI_PRESENT_PARAMETERS {
                DirtyRectsCount: dirty.rects().len() as u32,
                pDirtyRects: dirty.rects().as_ptr().cast_mut(),
                ..Default::default()
            }
        };
        let start = Instant::now();
        unsafe {
            #[cfg(test)]
            if self.fault == Some(Fault::Present) {
                return Err(DXGI_ERROR_DEVICE_REMOVED.into());
            }
            self.swap.Present1(1, DXGI_PRESENT(0), &params).ok()?;
            #[cfg(test)]
            if self.fault == Some(Fault::Commit) {
                return Err(E_FAIL.into());
            }
            if fresh || changed {
                self.compositor.Commit()?;
            }
        }
        report.present_wait = start.elapsed();
        Ok(())
    }
}

/// Keep the context reusable if a custom painter unwinds.
fn draw_frame(
    dc: &ID2D1DeviceContext,
    clip: Option<RECT>,
    scale: f32,
    run: impl FnOnce(),
) -> Result<()> {
    struct Drawing<'a> {
        dc: &'a ID2D1DeviceContext,
        clip: bool,
        active: bool,
    }
    impl Drawing<'_> {
        fn end(&mut self) -> Result<()> {
            self.active = false;
            unsafe {
                if self.clip {
                    self.dc.PopAxisAlignedClip();
                }
                self.dc.SetTransform(&Matrix3x2::identity());
                self.dc.EndDraw(None, None)
            }
        }
    }
    impl Drop for Drawing<'_> {
        fn drop(&mut self) {
            if self.active {
                let _ = self.end();
                unsafe {
                    self.dc.SetTarget(None);
                }
            }
        }
    }
    unsafe {
        dc.BeginDraw();
        if let Some(r) = clip {
            let clip = rect_f(
                r.left as f32 / scale,
                r.top as f32 / scale,
                (r.right - r.left) as f32 / scale,
                (r.bottom - r.top) as f32 / scale,
            );
            dc.PushAxisAlignedClip(&clip, D2D1_ANTIALIAS_MODE_ALIASED);
        }
    }
    let mut guard = Drawing {
        dc,
        clip: clip.is_some(),
        active: true,
    };
    run();
    guard.end()
}

impl Drop for Composition {
    fn drop(&mut self) {
        unsafe {
            self.context.SetTarget(None);
            let _ = self.target.SetRoot(None);
            let _ = self.compositor.Commit();
        }
    }
}
