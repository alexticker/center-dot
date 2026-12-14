//! Drawing resources for a single element projection.
use crate::{WindowRuntime, draw::*, theme::ThemePalette};
use windows::Win32::Graphics::{
    Direct2D::{
        Common::{D2D_RECT_F, D2D1_COLOR_F as Color},
        ID2D1RenderTarget,
    },
    DirectWrite::{DWRITE_TEXT_ALIGNMENT_CENTER, IDWriteFactory},
};

/// Drawing resources borrowed for a single paint pass.
#[derive(Clone, Copy)]
pub struct Surface<'a> {
    pub rt: &'a ID2D1RenderTarget,
    pub dw: &'a IDWriteFactory,
    pub pal: &'a ThemePalette,
}
impl Surface<'_> {
    pub fn label(&self, text: &str, area: D2D_RECT_F, size: f32, color: Color) {
        draw_text(
            self.rt,
            self.dw,
            text,
            area,
            size,
            WEIGHT_NORMAL,
            color,
            ALIGN_LEFT,
        );
    }
    pub fn centered(&self, text: &str, area: D2D_RECT_F, size: f32, color: Color) {
        draw_text(
            self.rt,
            self.dw,
            text,
            area,
            size,
            WEIGHT_MEDIUM,
            color,
            DWRITE_TEXT_ALIGNMENT_CENTER,
        );
    }
}

pub fn rgb(c: u32) -> windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F {
    crate::theme::rgba((c >> 16) as u8, (c >> 8) as u8, c as u8, 1.)
}
/// Widget implementation context, borrowed from a frame for one projection.
/// Application views only receive immutable [crate::ViewContext] inputs.
/// Coordinates are in device-independent pixels.
#[non_exhaustive]
pub struct WidgetContext<'a, A, P> {
    pub rt: &'a ID2D1RenderTarget,
    pub dw: &'a IDWriteFactory,
    pub pal: &'a ThemePalette,
    pub input: &'a mut WindowRuntime<A, P>,
    pub width: f32,
    pub height: f32,
    pub scale: f32,
    pub left: f32,
    pub padding: f32,
}

impl<'a, A: Copy + PartialEq, P: Copy + PartialEq> WidgetContext<'a, A, P> {
    /// Native, custom and offscreen hosts all start at the client edges.
    pub(crate) fn new(
        surface: Surface<'a>,
        input: &'a mut WindowRuntime<A, P>,
        width: f32,
        height: f32,
        scale: f32,
    ) -> Self {
        let Surface { rt, dw, pal } = surface;
        Self {
            rt,
            dw,
            pal,
            input,
            width,
            height,
            scale,
            left: 0.,
            padding: 0.,
        }
    }

    pub fn surface(&self) -> Surface<'a> {
        Surface {
            rt: self.rt,
            dw: self.dw,
            pal: self.pal,
        }
    }
    pub fn right(&self) -> f32 {
        self.width - self.padding
    }
    pub fn content_width(&self) -> f32 {
        (self.right() - self.left).max(0.)
    }
    pub fn label(&self, text: &str, area: D2D_RECT_F, size: f32, color: Color) {
        self.surface().label(text, area, size, color);
    }
    pub fn centered(&self, text: &str, area: D2D_RECT_F, size: f32, color: Color) {
        self.surface().centered(text, area, size, color);
    }
    pub(crate) fn focus_ring(&self, fixed: impl Fn(A) -> bool) {
        if let Some((h, color)) = self.input.styled_focus_ring()
            && (fixed(h.action)
                || self.input.top_layer().is_some()
                || h.area.top >= self.input.clip_top)
        {
            draw_focus_ring_colors(
                self.rt,
                h.area,
                self.pal.focus_radius,
                self.pal.focus_inner,
                color.unwrap_or(self.pal.focus_outer),
            );
        }
    }
}
