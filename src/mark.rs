use crate::config::{Shape, Style};

pub struct Bitmap {
    pub width: i32,
    pub height: i32,
    pub pixels: Vec<u32>,
}

// Signed distance to the visible mark, in physical pixels.
fn distance(shape: Shape, x: f32, y: f32, r: f32) -> f32 {
    let d = (x * x + y * y).sqrt();
    let line = (r * 0.3).clamp(1., 2.);
    let ring = (d - r + line / 2.).abs() - line / 2.;
    match shape {
        Shape::Dot => d - r,
        Shape::Ring => ring,
        Shape::Cross => (x.abs().min(y.abs()) - line / 2.).max(x.abs().max(y.abs()) - r),
        Shape::Bullseye => ring.min(d - r * 0.31),
    }
}

impl Bitmap {
    // Match each display axis's parity so the bitmap and screen centers coincide.
    pub fn render(style: &Style, screen_w: i32, screen_h: i32) -> Self {
        let margin = style.outline + 1;
        let base = (style.size + 1) / 2 * 2 + 2 * margin;
        let width = base + (screen_w & 1);
        let height = base + (screen_h & 1);
        let mut pixels = Vec::with_capacity((width * height) as usize);
        for y in 0..height {
            for x in 0..width {
                let mut fill = 0u32;
                let mut border = 0u32;
                for s in 0..64 {
                    let dx = x as f32 - width as f32 / 2. + ((s % 8) as f32 + 0.5) / 8.;
                    let dy = y as f32 - height as f32 / 2. + ((s / 8) as f32 + 0.5) / 8.;
                    let d = distance(style.shape, dx, dy, style.size as f32 / 2.);
                    if d <= 0. {
                        fill += 1;
                    } else if d <= style.outline as f32 {
                        border += 1;
                    }
                }
                // UpdateLayeredWindow expects premultiplied BGRA.
                let scale = |v: u32| (v * style.opacity as u32 + 3200) / 6400;
                let mut px = scale(255 * (fill + border)) << 24;
                for shift in [0, 8, 16] {
                    let c = |rgb: u32| (rgb >> shift) & 255;
                    px |= scale(fill * c(style.color) + border * c(style.outline_color)) << shift;
                }
                pixels.push(px);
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
