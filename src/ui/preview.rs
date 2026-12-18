//! Minimalist WinUI 3 Gallery single-stage crosshair preview & preset thumbnails.
//!
//! Design:
//! - Single serene studio stage defaulting to Dark (`Dark` / `Light` / `Checker`).
//! - One centered crosshair rendered synchronously via Direct2D `canvas` (120Hz zero flicker).
//! - Ultra-subtle radial dot-grid backdrop that recedes behind the reticle.
//! - Clean right-aligned footer bar with backdrop (`Dark/Light/Grid`) + zoom (`1×/2×/4×`) controls.

use super::store::AppStore;
use crate::platform::overlay_service::ScreenInfo;
use center_dot::{config::Style, mark::Bitmap};
use fluent_ui::{FluentColors, divider, segmented_compact, theme::geometry::OVERLAY_CORNER_RADIUS};
use nsh_core::{
    color::{rgb, rgba},
    element::{AdaptiveColor, ImageSrc, Painter, canvas},
    geometry::{Bounds, Corners, Point, Size, px},
    prelude::*,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StageBackdrop {
    Dark,
    Light,
    Checker,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PreviewScale {
    X1,
    X2,
    X4,
}

impl PreviewScale {
    pub const fn factor(self) -> usize {
        match self {
            Self::X1 => 1,
            Self::X2 => 2,
            Self::X4 => 4,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::X1 => "1×",
            Self::X2 => "2×",
            Self::X4 => "4×",
        }
    }
}

#[inline]
fn premul_bgra_to_rgba_hex(p: u32) -> u32 {
    let a = (p >> 24) & 0xff;
    if a == 0 {
        return 0;
    }
    let r_pm = (p >> 16) & 0xff;
    let g_pm = (p >> 8) & 0xff;
    let b_pm = p & 0xff;
    let r = ((r_pm * 255 + a / 2) / a).min(255);
    let g = ((g_pm * 255 + a / 2) / a).min(255);
    let b = ((b_pm * 255 + a / 2) / a).min(255);
    (r << 24) | (g << 16) | (b << 8) | a
}

/// Renders a delicate studio dot grid + the centered pixel-exact reticle in one synchronous
/// Direct2D pass (zero flicker at 120Hz).
fn paint_gallery_stage(
    bmp: &Bitmap,
    zoom: usize,
    stage_w: f32,
    stage_h: f32,
    backdrop: StageBackdrop,
) -> Painter {
    let dark_surface = matches!(backdrop, StageBackdrop::Dark);

    let top_r = (OVERLAY_CORNER_RADIUS - 1.0).max(0.0);
    let mut p = Painter::new()
        .begin_path()
        .round_rect_corners(
            Bounds::new(
                Point::new(px(0.0), px(0.0)),
                Size::new(px(stage_w), px(stage_h)),
            ),
            Corners {
                top_left: px(top_r),
                top_right: px(top_r),
                bottom_right: px(0.0),
                bottom_left: px(0.0),
            },
        )
        .clip();

    match backdrop {
        StageBackdrop::Checker => {
            let tile = 16.0_f32;
            let cols = (stage_w / tile).ceil() as usize;
            let rows = (stage_h / tile).ceil() as usize;
            p = p
                .fill_color(rgb(0xDCE0E6))
                .fill_rect(0.0, 0.0, stage_w, stage_h)
                .fill_color(rgb(0x323842));
            for r in 0..rows {
                for c in 0..cols {
                    if (r + c) % 2 == 1 {
                        p = p.fill_rect(c as f32 * tile, r as f32 * tile, tile, tile);
                    }
                }
            }
        }
        _ => {
            // Calm studio dot grid with a generous clear halo around the center reticle.
            let dot_col = if dark_surface {
                rgba(0xFFFFFF14)
            } else {
                rgba(0x00000014)
            };
            let cx = stage_w * 0.5;
            let cy = stage_h * 0.5;
            let step = 20.0_f32;
            p = p.fill_color(dot_col);
            let cols = ((cx - 16.0) / step) as i32;
            let rows = ((cy - 12.0) / step) as i32;
            for ix in -cols..=cols {
                for iy in -rows..=rows {
                    let dx = ix as f32 * step;
                    let dy = iy as f32 * step;
                    if dx * dx + dy * dy < 38.0 * 38.0 {
                        continue;
                    }
                    p = p.fill_rect((cx + dx).floor(), (cy + dy).floor(), 1.5, 1.5);
                }
            }
        }
    }

    let bw = bmp.width.max(0) as usize;
    let bh = bmp.height.max(0) as usize;
    if bw == 0 || bh == 0 || zoom == 0 {
        return p;
    }
    let z = zoom as f32;
    let ox = ((stage_w - bw as f32 * z) * 0.5).floor();
    let oy = ((stage_h - bh as f32 * z) * 0.5).floor();

    let mut last_color: u32 = 0;
    for by in 0..bh {
        let row = &bmp.pixels[by * bw..(by + 1) * bw];
        let mut bx = 0;
        while bx < bw {
            let raw = row[bx];
            if (raw >> 24) == 0 {
                bx += 1;
                continue;
            }
            let start = bx;
            bx += 1;
            while bx < bw && row[bx] == raw {
                bx += 1;
            }
            let col = premul_bgra_to_rgba_hex(raw);
            if col != last_color {
                p = p.fill_color(rgba(col));
                last_color = col;
            }
            p = p.fill_rect(
                ox + start as f32 * z,
                oy + by as f32 * z,
                (bx - start) as f32 * z,
                z,
            );
        }
    }
    p
}

fn blit_bitmap_opaque(buf: &mut [u8], dst_w: usize, dst_h: usize, bmp: &Bitmap, zoom: usize) {
    let bw = bmp.width.max(0) as usize;
    let bh = bmp.height.max(0) as usize;
    if bw == 0 || bh == 0 || zoom == 0 {
        return;
    }
    let scaled_w = bw * zoom;
    let scaled_h = bh * zoom;
    let ox = (dst_w as isize - scaled_w as isize) / 2;
    let oy = (dst_h as isize - scaled_h as isize) / 2;

    for by in 0..bh {
        for bx in 0..bw {
            let p = bmp.pixels[by * bw + bx];
            let sa = (p >> 24) & 0xff;
            if sa == 0 {
                continue;
            }
            let sr = (p >> 16) & 0xff;
            let sg = (p >> 8) & 0xff;
            let sb = p & 0xff;
            let inv_a = 255 - sa;

            for zy in 0..zoom {
                let py = oy + (by * zoom + zy) as isize;
                if py < 0 || py >= dst_h as isize {
                    continue;
                }
                for zx in 0..zoom {
                    let px_x = ox + (bx * zoom + zx) as isize;
                    if px_x < 0 || px_x >= dst_w as isize {
                        continue;
                    }
                    let idx = ((py as usize) * dst_w + (px_x as usize)) * 4;
                    let dr = buf[idx] as u32;
                    let dg = buf[idx + 1] as u32;
                    let db = buf[idx + 2] as u32;
                    buf[idx] = (sr + (dr * inv_a + 127) / 255).min(255) as u8;
                    buf[idx + 1] = (sg + (dg * inv_a + 127) / 255).min(255) as u8;
                    buf[idx + 2] = (sb + (db * inv_a + 127) / 255).min(255) as u8;
                    buf[idx + 3] = 255;
                }
            }
        }
    }
}

pub fn render_preset_thumbnail(style: &Style, screen: &ScreenInfo, _dark: bool) -> ImageSrc {
    let side = 72usize;
    let r = ((style.color >> 16) & 0xFF) as f32;
    let g = ((style.color >> 8) & 0xFF) as f32;
    let b = (style.color & 0xFF) as f32;
    let luma = (0.299 * r + 0.587 * g + 0.114 * b) / 255.0;
    // Match the main crosshair preview's dark studio stage so neon FPS crosshairs pop crisply;
    // switch to light stage only when a dark un-outlined reticle needs contrast.
    let bg = if !style.outline_enabled && luma < 0.25 {
        [0xF0, 0xF2, 0xF5, 0xFF]
    } else {
        [0x1E, 0x22, 0x28, 0xFF]
    };
    let mut pixels = vec![0u8; side * side * 4];
    for chunk in pixels.chunks_exact_mut(4) {
        chunk.copy_from_slice(&bg);
    }
    let bmp = Bitmap::render(style, screen.width, screen.height);
    let max_dim = bmp.width.max(bmp.height).max(1) as usize;
    let zoom = (48 / max_dim).clamp(1, 4);
    blit_bitmap_opaque(&mut pixels, side, side, &bmp, zoom);
    ImageSrc::rgba(side as u32, side as u32, pixels).size(Size::new(px(36.0), px(36.0)))
}

fn compact_pill<T: Copy + PartialEq + 'static>(
    items: Vec<(Box<dyn Fn() -> SharedString>, T)>,
    current: Signal<T>,
) -> impl IntoElement {
    segmented_compact(items, move || current.get(), move |val| current.set(val))
}

/// Minimalist WinUI 3 Gallery single-stage preview card following the active app theme.
pub fn live_preview_card(
    store: AppStore,
    backdrop: Signal<StageBackdrop>,
    scale: Signal<PreviewScale>,
) -> impl IntoElement {
    let stage_w = signal(656.0_f32);
    let stage_h = 132.0_f32;

    let stage_canvas = canvas(move || {
        let bmp = store.rendered_bitmap.get().0;
        let max_side = bmp.width.max(bmp.height).max(1) as usize;
        let max_fit = ((stage_h as usize).saturating_sub(20) / max_side).max(1);
        let eff_zoom = scale.get().factor().min(max_fit);
        paint_gallery_stage(&bmp, eff_zoom, stage_w.get(), stage_h, backdrop.get())
    })
    .size_full()
    .pointer_events(PointerEvents::None);

    let backdrop_pills = compact_pill(
        vec![
            (
                Box::new(move || SharedString::from(store.tr("深色", "Dark"))),
                StageBackdrop::Dark,
            ),
            (
                Box::new(move || SharedString::from(store.tr("浅色", "Light"))),
                StageBackdrop::Light,
            ),
            (
                Box::new(move || SharedString::from(store.tr("格纹", "Grid"))),
                StageBackdrop::Checker,
            ),
        ],
        backdrop,
    );

    let scale_pills = compact_pill(
        vec![
            (
                Box::new(|| SharedString::from(PreviewScale::X1.label())),
                PreviewScale::X1,
            ),
            (
                Box::new(|| SharedString::from(PreviewScale::X2.label())),
                PreviewScale::X2,
            ),
            (
                Box::new(|| SharedString::from(PreviewScale::X4.label())),
                PreviewScale::X4,
            ),
        ],
        scale,
    );

    let inner_r = (OVERLAY_CORNER_RADIUS - 1.0).max(0.0);

    let footer = view()
        .h(px(38.0))
        .px(px(14.0))
        .rounded_bl(px(inner_r))
        .rounded_br(px(inner_r))
        .flex_row()
        .items_center()
        .justify_end()
        .gap(px(8.0))
        .bg(FluentColors::card_secondary())
        .child(backdrop_pills)
        .child(scale_pills);

    view()
        .w_full()
        .rounded(px(OVERLAY_CORNER_RADIUS))
        .border(px(1.0))
        .border_color(FluentColors::card_stroke())
        .bg(FluentColors::card_default())
        .overflow_hidden()
        .child(
            view()
                .h(px(stage_h))
                .w_full()
                .rounded_tl(px(inner_r))
                .rounded_tr(px(inner_r))
                .overflow_hidden()
                .bg(move || match backdrop.get() {
                    StageBackdrop::Dark => AdaptiveColor::new(rgb(0x181B21), rgb(0x181B21)),
                    StageBackdrop::Light => AdaptiveColor::new(rgb(0xF3F5F8), rgb(0xF3F5F8)),
                    StageBackdrop::Checker => FluentColors::surface_preview(),
                })
                .on_layout(
                    move |b: &nsh_core::geometry::Bounds<nsh_core::geometry::Points>| {
                        let w = b.size.width.0.max(64.0);
                        if (stage_w.get_untracked() - w).abs() > 0.5 {
                            stage_w.set(w);
                        }
                    },
                )
                .child(stage_canvas),
        )
        .child(divider())
        .child(footer)
}
