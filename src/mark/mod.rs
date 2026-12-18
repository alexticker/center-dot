//! Marker rasterization and built-in styles.
pub mod presets;

use crate::config::{Shape, Style};

pub struct Bitmap {
    pub width: i32,
    pub height: i32,
    pub pixels: Vec<u32>,
}

// Signed distance to the visible mark, in physical pixels.
fn distance(style: &Style, x: f32, y: f32) -> f32 {
    let r = style.size as f32 / 2.;
    if style.shape == Shape::Cross {
        let cross = &style.cross;
        let half = cross.thickness as f32 / 2.;
        let start = cross.gap as f32 / 2.;
        let stop = start + cross.arm as f32;
        let arm = |axis: f32, perp: f32| (start - axis).max(axis - stop).max(perp.abs() - half);
        let vertical = if cross.tee { y } else { y.abs() };
        return arm(x.abs(), y).min(arm(vertical, x));
    }
    let d = (x * x + y * y).sqrt();
    let line = (r * 0.3).clamp(1., 2.);
    let ring = (d - r + line / 2.).abs() - line / 2.;
    match style.shape {
        Shape::Dot => d - r,
        Shape::Ring => ring,
        Shape::Cross => unreachable!(),
        Shape::Bullseye => ring.min(d - r * 0.31),
    }
}

impl Bitmap {
    // Match each display axis's parity so the bitmap and screen centers coincide.
    pub fn dimensions(style: &Style, screen_w: i32, screen_h: i32) -> (i32, i32) {
        let cross = &style.cross;
        let diameter = if style.shape == Shape::Cross {
            (cross.arm * 2 + cross.gap)
                .max(cross.thickness)
                .max(if cross.dot { cross.diameter } else { 0 })
        } else {
            style.size
        };
        let outline = style.border();
        let base = (diameter + 1) / 2 * 2 + 2 * (outline + 1);
        (base + (screen_w & 1), base + (screen_h & 1))
    }

    pub fn render(style: &Style, screen_w: i32, screen_h: i32) -> Self {
        let (width, height) = Self::dimensions(style, screen_w, screen_h);
        let outline = style.border();
        let cross = &style.cross;
        let dot = style.shape == Shape::Cross && cross.dot;
        let dot_radius = if dot { cross.diameter as f32 / 2. } else { 0. };
        let dot_color = cross.dot_color.unwrap_or(style.color);
        let outline_f = outline as f32;
        // Max Euclidean distance from pixel center to any 8×8 subpixel sample is sqrt(2)*0.4375 ≈ 0.619.
        // Because all SDFs are 1-Lipschitz, ±0.65 guarantees exact bit-for-bit classification without
        // running the 64-sample inner loop on interior or exterior pixels.
        const SAMPLE_RADIUS: f32 = 0.65;
        let half_w = width as f32 / 2.;
        let half_h = height as f32 / 2.;
        let mut pixels = Vec::with_capacity((width * height) as usize);
        let encode = |fill: u32, border: u32, center: u32| -> u32 {
            let scale = |v: u32| (v * style.opacity as u32 + 3200) / 6400;
            let mut px = scale(255 * (fill + border + center)) << 24;
            for shift in [0, 8, 16] {
                let c = |rgb: u32| (rgb >> shift) & 255;
                px |= scale(
                    fill * c(style.color) + border * c(style.outline_color) + center * c(dot_color),
                ) << shift;
            }
            px
        };
        let px_fill = encode(64, 0, 0);
        let px_border = encode(0, 64, 0);
        let px_center = encode(0, 0, 64);

        for y in 0..height {
            let cy = y as f32 - half_h + 0.5;
            for x in 0..width {
                let cx = x as f32 - half_w + 0.5;
                let dc = distance(style, cx, cy);
                let ddc = if dot {
                    (cx * cx + cy * cy).sqrt() - dot_radius
                } else {
                    f32::INFINITY
                };
                let min_d = dc.min(ddc);
                if min_d > outline_f + SAMPLE_RADIUS {
                    pixels.push(0);
                    continue;
                }
                if dot && ddc < -SAMPLE_RADIUS {
                    pixels.push(px_center);
                    continue;
                }
                if dc < -SAMPLE_RADIUS && (!dot || ddc > SAMPLE_RADIUS) {
                    pixels.push(px_fill);
                    continue;
                }
                if dc > SAMPLE_RADIUS && ddc > SAMPLE_RADIUS && min_d < outline_f - SAMPLE_RADIUS {
                    pixels.push(px_border);
                    continue;
                }

                let mut fill = 0u32;
                let mut border = 0u32;
                let mut center = 0u32;
                for s in 0..64 {
                    let dx = x as f32 - half_w + ((s % 8) as f32 + 0.5) / 8.;
                    let dy = y as f32 - half_h + ((s / 8) as f32 + 0.5) / 8.;
                    let d = distance(style, dx, dy);
                    let d_dot = if dot {
                        (dx * dx + dy * dy).sqrt() - dot_radius
                    } else {
                        f32::INFINITY
                    };
                    if d_dot <= 0. {
                        center += 1;
                    } else if d <= 0. {
                        fill += 1;
                    } else if d.min(d_dot) <= outline_f {
                        border += 1;
                    }
                }
                pixels.push(encode(fill, border, center));
            }
        }
        Self {
            width,
            height,
            pixels,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn geometry_and_alpha() {
        for shape in [Shape::Dot, Shape::Ring, Shape::Cross, Shape::Bullseye] {
            for (w, h) in [(2560, 1440), (1365, 767), (1919, 1080), (1280, 721)] {
                for size in [1, 4, 7, 20] {
                    let s = Style {
                        shape,
                        size,
                        opacity: 71,
                        ..Default::default()
                    };
                    let b = Bitmap::render(&s, w, h);
                    assert_eq!((w - b.width) % 2, 0);
                    assert_eq!((h - b.height) % 2, 0);
                    assert!(b.pixels.iter().any(|px| *px != 0));
                    assert!(b.pixels.iter().eq(b.pixels.iter().rev()));
                    for px in b.pixels {
                        assert!(px >> 24 <= 182);
                        for shift in [0, 8, 16] {
                            assert!((px >> shift) & 255 <= px >> 24);
                        }
                    }
                }
            }
        }
    }
    #[test]
    fn independent_cross_arms_gap_and_center() {
        let mut style = Style {
            shape: Shape::Cross,
            outline_enabled: false,
            ..Default::default()
        };
        style.cross.arm = 5;
        style.cross.gap = 6;
        let sample = |s: &Style, x: i32, y: i32| {
            let b = Bitmap::render(s, 1920, 1080);
            b.pixels[((b.height / 2 + y) * b.width + b.width / 2 + x) as usize]
        };
        assert_eq!(sample(&style, 0, 0), 0);
        assert_eq!(sample(&style, 2, 0), 0);
        assert_ne!(sample(&style, 3, 0), 0);
        assert_ne!(sample(&style, 7, 0), 0);
        assert_eq!(sample(&style, 8, 0), 0);
        assert_ne!(sample(&style, 0, -5), 0);
        style.cross.tee = true;
        style.cross.dot = true;
        style.cross.diameter = 3;
        style.cross.dot_color = Some(0xff0000);
        assert_eq!(sample(&style, 0, -5), 0);
        assert_eq!(sample(&style, 0, 0), 0xffff0000);
        assert_eq!(sample(&style, 0, 5), 0xff38ff64);
    }

    #[test]
    fn extreme_cross_has_clear_outer_margin() {
        let mut s = Style {
            shape: Shape::Cross,
            outline: 3,
            ..Default::default()
        };
        s.cross.thickness = 8;
        s.cross.dot = true;
        s.cross.diameter = 12;
        for (arm, gap) in [(1, 0), (24, 32)] {
            s.cross.arm = arm;
            s.cross.gap = gap;
            let b = Bitmap::render(&s, 1921, 1080);
            for row in b.pixels.chunks(b.width as usize) {
                assert_eq!(row[0] | row[row.len() - 1], 0);
            }
            assert!(b.pixels.iter().eq(b.pixels.iter().rev()));
        }
    }

    #[test]
    fn center_is_clear_for_ring() {
        let b = Bitmap::render(
            &Style {
                shape: Shape::Ring,
                size: 12,
                ..Default::default()
            },
            1921,
            1081,
        );
        assert_eq!(b.pixels[b.pixels.len() / 2], 0);
    }
}
