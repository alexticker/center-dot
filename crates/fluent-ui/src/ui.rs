//! Resources and helpers shared across a single immediate-mode paint pass.
use crate::{Input, draw::*, theme::ThemePalette, tokens::CONTROL_RADIUS};
use windows::Win32::Graphics::{
    Direct2D::{
        Common::{D2D_RECT_F, D2D1_COLOR_F as Color},
        ID2D1DCRenderTarget,
    },
    DirectWrite::{DWRITE_TEXT_ALIGNMENT_CENTER, IDWriteFactory},
};

/// Drawing resources borrowed for a single paint pass.
#[derive(Clone, Copy)]
pub struct Surface<'a> {
    pub rt: &'a ID2D1DCRenderTarget,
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
/// A single paint pass. Coordinates are in device-independent pixels.
pub(crate) struct Ui<'a, A, P> {
    pub rt: &'a ID2D1DCRenderTarget,
    pub dw: &'a IDWriteFactory,
    pub pal: &'a ThemePalette,
    pub input: &'a mut Input<A, P>,
    pub width: f32,
    pub height: f32,
    pub scale: f32,
    pub left: f32,
    pub padding: f32,
}

impl<'a, A: Copy + PartialEq, P: Copy + PartialEq> Ui<'a, A, P> {
    pub fn surface(&self) -> Surface<'a> {
        Surface {
            rt: self.rt,
            dw: self.dw,
            pal: self.pal,
        }
    }
    pub fn card_bounds(&self, y: f32) -> (f32, f32, f32) {
        (self.left, y, self.card_width())
    }
    pub fn right(&self) -> f32 {
        self.width - self.padding
    }
    pub fn card_width(&self) -> f32 {
        self.right() - self.left
    }
    pub fn label(&self, text: &str, area: D2D_RECT_F, size: f32, color: Color) {
        self.surface().label(text, area, size, color);
    }
    pub fn centered(&self, text: &str, area: D2D_RECT_F, size: f32, color: Color) {
        self.surface().centered(text, area, size, color);
    }
    pub fn section_title(&self, y: f32, title: &str) {
        self.label(
            title,
            rect_f(self.left, y, 240., 34.),
            14.,
            self.pal.text_secondary,
        );
    }
    pub fn focus_ring(&self, fixed: impl Fn(A) -> bool) {
        if let Some(h) = self.input.focus_ring_target()
            && (fixed(h.action)
                || self.input.top_layer().is_some()
                || h.area.top >= self.input.clip_top)
        {
            draw_focus_ring(self.rt, h.area, CONTROL_RADIUS, self.pal);
        }
    }
}
