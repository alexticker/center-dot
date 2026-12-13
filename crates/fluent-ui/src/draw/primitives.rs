//! Geometry, text, pixel buffers and compositing in device-independent pixels.
use super::{brush, cache};
use windows::Win32::Graphics::{
    Direct2D::{
        Common::{
            D2D_RECT_F, D2D_SIZE_U, D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_PIXEL_FORMAT,
        },
        D2D1_BITMAP_INTERPOLATION_MODE_NEAREST_NEIGHBOR, D2D1_BITMAP_PROPERTIES, D2D1_ROUNDED_RECT,
        ID2D1DCRenderTarget,
    },
    DirectWrite::{
        DWRITE_FONT_WEIGHT, DWRITE_FONT_WEIGHT_MEDIUM, DWRITE_FONT_WEIGHT_NORMAL,
        DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT, DWRITE_TEXT_ALIGNMENT_CENTER,
        DWRITE_TEXT_ALIGNMENT_LEADING, IDWriteFactory,
    },
    Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM,
};
pub const WEIGHT_NORMAL: DWRITE_FONT_WEIGHT = DWRITE_FONT_WEIGHT_NORMAL;
pub const WEIGHT_MEDIUM: DWRITE_FONT_WEIGHT = DWRITE_FONT_WEIGHT_MEDIUM;
pub const WEIGHT_SEMIBOLD: DWRITE_FONT_WEIGHT = DWRITE_FONT_WEIGHT_SEMI_BOLD;
pub const ALIGN_LEFT: DWRITE_TEXT_ALIGNMENT = DWRITE_TEXT_ALIGNMENT_LEADING;

#[inline]
pub fn rect_f(x: f32, y: f32, w: f32, h: f32) -> D2D_RECT_F {
    D2D_RECT_F {
        left: x,
        top: y,
        right: x + w,
        bottom: y + h,
    }
}

#[inline]
pub fn hit_test(r: D2D_RECT_F, x: f32, y: f32) -> bool {
    (r.left..r.right).contains(&x) && (r.top..r.bottom).contains(&y)
}

/// Draws text using official Windows 11 `Segoe UI Variable Text` / `Display`.
#[allow(clippy::too_many_arguments)]
pub fn draw_text(
    rt: &ID2D1DCRenderTarget,
    dwrite: &IDWriteFactory,
    text: &str,
    rect: D2D_RECT_F,
    size: f32,
    weight: DWRITE_FONT_WEIGHT,
    color: D2D1_COLOR_F,
    align: DWRITE_TEXT_ALIGNMENT,
) {
    cache::paint(rt, dwrite, text, rect, size, weight, color, align, false);
}

/// Draws a razor-sharp official Windows 11 `Segoe Fluent Icons` glyph centered inside `rect`.
pub fn draw_fluent_icon(
    rt: &ID2D1DCRenderTarget,
    dwrite: &IDWriteFactory,
    glyph: &str,
    rect: D2D_RECT_F,
    size: f32,
    color: D2D1_COLOR_F,
) {
    cache::paint(
        rt,
        dwrite,
        glyph,
        rect,
        size,
        WEIGHT_NORMAL,
        color,
        DWRITE_TEXT_ALIGNMENT_CENTER,
        true,
    );
}

pub fn fill_rect(rt: &ID2D1DCRenderTarget, rect: D2D_RECT_F, color: D2D1_COLOR_F) {
    unsafe {
        if let Ok(brush) = brush(rt, color) {
            rt.FillRectangle(&rect, &brush);
        }
    }
}

pub fn fill_rounded_rect(
    rt: &ID2D1DCRenderTarget,
    rect: D2D_RECT_F,
    radius: f32,
    color: D2D1_COLOR_F,
) {
    unsafe {
        if let Ok(brush) = brush(rt, color) {
            let rr = D2D1_ROUNDED_RECT {
                rect,
                radiusX: radius,
                radiusY: radius,
            };
            rt.FillRoundedRectangle(&rr, &brush);
        }
    }
}

pub fn stroke_rounded_rect(
    rt: &ID2D1DCRenderTarget,
    rect: D2D_RECT_F,
    radius: f32,
    width: f32,
    color: D2D1_COLOR_F,
) {
    unsafe {
        if let Ok(brush) = brush(rt, color) {
            let rr = D2D1_ROUNDED_RECT {
                rect,
                radiusX: radius,
                radiusY: radius,
            };
            rt.DrawRoundedRectangle(&rr, &brush, width, None);
        }
    }
}

/// Draw a tightly packed, premultiplied BGRA image without filtering.
pub fn draw_pixels(
    rt: &ID2D1DCRenderTarget,
    pixels: &[u32],
    (width, height): (i32, i32),
    dst: D2D_RECT_F,
) {
    if width <= 0
        || height <= 0
        || (width as usize).checked_mul(height as usize) != Some(pixels.len())
    {
        return;
    }
    let Some(pitch) = (width as u32).checked_mul(4) else {
        return;
    };
    let size = D2D_SIZE_U {
        width: width as u32,
        height: height as u32,
    };
    let props = D2D1_BITMAP_PROPERTIES {
        pixelFormat: D2D1_PIXEL_FORMAT {
            format: DXGI_FORMAT_B8G8R8A8_UNORM,
            alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
        },
        dpiX: 96.,
        dpiY: 96.,
    };
    // The slice contains exactly height rows of pitch bytes. CreateBitmap copies them.
    unsafe {
        if let Some(src) = cache::image(rt, dst, width, pixels, || {
            rt.CreateBitmap(size, Some(pixels.as_ptr().cast()), pitch, &props)
        }) {
            rt.DrawBitmap(
                &src,
                Some(&dst),
                1.,
                D2D1_BITMAP_INTERPOLATION_MODE_NEAREST_NEIGHBOR,
                None,
            );
        }
    }
}

/// Composite a group at a uniform opacity without accumulating alpha where
/// primitives overlap. Fall back to an opaque group if the layer cannot be created.
pub fn with_opacity<R>(rt: &ID2D1DCRenderTarget, opacity: f32, paint: impl FnOnce() -> R) -> R {
    use windows::Win32::Graphics::Direct2D::D2D1_LAYER_PARAMETERS;
    use windows_numerics::Matrix3x2;
    if opacity >= 1. {
        return paint();
    }
    let Ok(layer) = (unsafe { rt.CreateLayer(None) }) else {
        return paint();
    };
    // Page scrolling translates the target; bound the layer in local DIPs.
    let mut transform = Matrix3x2::identity();
    let size = unsafe {
        rt.GetTransform(&mut transform);
        rt.GetSize()
    };
    let params = D2D1_LAYER_PARAMETERS {
        contentBounds: rect_f(-transform.m31, -transform.m32, size.width, size.height),
        maskTransform: Matrix3x2::identity(),
        opacity: opacity.clamp(0., 1.),
        ..Default::default()
    };
    struct Pop<'a>(&'a ID2D1DCRenderTarget);
    impl Drop for Pop<'_> {
        fn drop(&mut self) {
            unsafe {
                self.0.PopLayer();
            }
        }
    }
    unsafe {
        rt.PushLayer(&params, &layer);
    }
    let _scope = Pop(rt);
    paint()
}
