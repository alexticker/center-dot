//! An original illustration generated at the window's DPI. Only the right
//! side needs a full image. Its leftmost column supplies the title background.
mod render;

use super::{Env, View};
use mica_fluent::{
    Surface,
    draw::{fill_rect, rect_f},
};
use std::cell::RefCell;
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F as Rect;
use windows::Win32::Graphics::{
    Direct2D::{
        Common::{D2D_SIZE_U, D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_PIXEL_FORMAT},
        D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, D2D1_BITMAP_PROPERTIES, ID2D1Bitmap,
        ID2D1RenderTarget,
    },
    Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM,
};

#[derive(Default)]
pub(super) struct Banner(RefCell<Option<Plate>>);

struct Plate {
    target: ID2D1RenderTarget,
    bitmap: ID2D1Bitmap,
    size: (u32, u32),
    dark: bool,
}

impl Plate {
    fn build(rt: &ID2D1RenderTarget, (width, height): (u32, u32), dark: bool) -> Option<Self> {
        let pixels = render::generate(width as usize, height as usize, dark);
        let props = D2D1_BITMAP_PROPERTIES {
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
            },
            dpiX: 96.,
            dpiY: 96.,
        };
        // Each row contains width opaque BGRA pixels. D2D copies the slice
        // during this call. Only the resulting device bitmap is retained.
        let bitmap = unsafe {
            rt.CreateBitmap(
                D2D_SIZE_U { width, height },
                Some(pixels.as_ptr().cast()),
                width * 4,
                &props,
            )
        }
        .ok()?;
        Some(Self {
            target: rt.clone(),
            bitmap,
            size: (width, height),
            dark,
        })
    }
}

impl Banner {
    pub(super) fn view(&self, env: &Env, height: f32) -> View<'_> {
        let x = env.left - env.padding;
        let density = env.scale.clamp(1., 3.);
        let reserved = if env.content_width() < 635. {
            244.
        } else {
            332.
        };
        View::canvas(move |s, area| self.paint(s, area, density, reserved)).at(rect_f(
            x,
            0.,
            env.width - x,
            height,
        ))
    }
    fn paint(&self, ui: Surface<'_>, background: Rect, density: f32, reserved: f32) {
        let (x, y) = (background.left, background.top);
        let (width, height) = (background.right - x, background.bottom - y);
        if ui.pal.high_contrast {
            fill_rect(ui.rt, background, ui.pal.window_bg);
            return;
        }
        // Keep one raster per DPI and theme. Resizing only changes its destination.
        // Keep the illustration's aspect ratio even with the navigation
        // pane pinned open. The existing body viewport clips the right edge.
        // Rasterize at the displayed pixel size. A scaled bitmap can round
        // differently when a partial update changes the transform origin.
        let size = (
            (height * 520. / render::HEIGHT * density).round().max(1.) as u32,
            (height * density).round().max(1.) as u32,
        );
        let art_width = size.0 as f32 / density;
        let visible = (width - reserved).clamp(0., art_width);
        let dark = ui.pal.is_dark;
        let mut cached = self.0.borrow_mut();
        if cached
            .as_ref()
            .is_none_or(|p| p.size != size || p.dark != dark || p.target != *ui.rt)
        {
            *cached = Plate::build(ui.rt, size, dark);
        }
        let Some(plate) = &*cached else {
            fill_rect(ui.rt, background, ui.pal.window_bg);
            return;
        };
        let seam = ((background.right - visible) * density).round() / density;
        let sample = D2D1_BITMAP_INTERPOLATION_MODE_LINEAR;
        unsafe {
            if seam > x {
                let sky = rect_f(x, y, (seam - x + 1.).min(width), height);
                let column = rect_f(0., 0., 1., size.1 as f32);
                ui.rt
                    .DrawBitmap(&plate.bitmap, Some(&sky), 1., sample, Some(&column));
            }
            let art = rect_f(seam, y, art_width, height);
            ui.rt
                .DrawBitmap(&plate.bitmap, Some(&art), 1., sample, None);
        }
    }
}
