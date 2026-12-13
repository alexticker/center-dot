//! An original illustration generated at the window's DPI. Only the right
//! side needs a full image. Its leftmost column supplies the title background.
mod render;

use fluent_ui::draw::{fill_rect, rect_f};
use windows::Win32::Graphics::{
    Direct2D::{
        Common::{D2D_SIZE_U, D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_PIXEL_FORMAT},
        D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, D2D1_BITMAP_PROPERTIES, ID2D1Bitmap,
        ID2D1DCRenderTarget,
    },
    Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM,
};

#[derive(Default)]
pub(super) struct Banner(Option<Plate>);

struct Plate {
    target: ID2D1DCRenderTarget,
    bitmap: ID2D1Bitmap,
    size: (u32, u32),
    dark: bool,
}

impl Plate {
    fn build(rt: &ID2D1DCRenderTarget, (width, height): (u32, u32), dark: bool) -> Option<Self> {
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
    pub(super) fn paint(&mut self, ui: &super::View<'_>, y: f32, height: f32) {
        let x = ui.left - ui.padding;
        let width = ui.width - x;
        if width <= 0. || y >= ui.height || y + height <= 0. {
            return;
        }
        let background = rect_f(x, y, width, height);
        if !ui.input.needs_paint(background) {
            return;
        }
        if ui.pal.high_contrast {
            fill_rect(ui.rt, background, ui.pal.window_bg);
            return;
        }
        // Keep one raster per DPI and theme. Resizing only changes its destination.
        // Keep the illustration's aspect ratio even with the navigation
        // pane pinned open. The existing body viewport clips the right edge.
        // Rasterize at the displayed pixel size. A scaled bitmap can round
        // differently when a partial update changes the transform origin.
        let density = ui.scale.clamp(1., 3.);
        let size = (
            (height * 520. / render::HEIGHT * density).round().max(1.) as u32,
            (height * density).round().max(1.) as u32,
        );
        let art_width = size.0 as f32 / density;
        let reserved = if ui.card_width() < 635. { 244. } else { 332. };
        let visible = (width - reserved).clamp(0., art_width);
        let dark = ui.pal.is_dark;
        if self
            .0
            .as_ref()
            .is_none_or(|p| p.size != size || p.dark != dark || p.target != *ui.rt)
        {
            self.0 = Plate::build(ui.rt, size, dark);
        }
        let Some(plate) = &self.0 else {
            fill_rect(ui.rt, background, ui.pal.window_bg);
            return;
        };
        let seam = ((ui.width - visible) * density).round() / density;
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
