// Rasterize the 16-unit SVG geometry for Explorer and the per-theme tray icon.
pub fn frame(n: usize, light_background: bool, active: bool) -> Vec<u8> {
    let mut out = Vec::new();
    let stride = n.div_ceil(32) * 4;
    for field in [40, n as u32, 2 * n as u32, 32 << 16 | 1, 0, 0, 0, 0, 0, 0] {
        out.extend(field.to_le_bytes());
    }
    let mut mask = vec![0u8; stride * n];
    for y in 0..n {
        for x in 0..n {
            let mut coverage = 0;
            let scale = 16.0 / n as f32;
            for sub in 0..64 {
                let pos =
                    |i: usize, s: usize| ((i as f32 + (s as f32 + 0.5) / 8.0) * scale - 8.0).abs();
                let a = pos(x, sub % 8);
                let b = pos(y, sub / 8);
                let r = (a * a + b * b).sqrt();
                let tip = (a.max(b) - 7.15).max(0.0);
                let tick = a.max(b) >= 5.45 && tip * tip + a.min(b).powi(2) <= 0.5625 * 0.5625;
                if tick || (r - 5.45).abs() <= 0.5625 || (active && r <= 1.7) {
                    coverage += 1;
                }
            }
            if coverage == 0 {
                mask[y * stride + x / 8] |= 128 >> (x % 8);
            }
            let rgb = if light_background { 24 } else { 250 };
            out.extend([rgb, rgb, rgb, ((coverage * 255 + 32) / 64) as u8]);
        }
    }
    out.extend(mask);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tray_center_tracks_visibility_on_both_themes() {
        for n in [16, 20, 24, 32, 36, 48] {
            for light in [false, true] {
                let offset = 40 + (n / 2 * n + n / 2) * 4;
                let active = frame(n, light, true);
                let hidden = frame(n, light, false);
                assert_eq!(active[offset + 3], 255);
                assert_eq!(hidden[offset + 3], 0);
                assert_eq!(active[offset], if light { 24 } else { 250 });
                assert_eq!(active.len(), 40 + 4 * n * n + n * n.div_ceil(32) * 4);
            }
        }
    }
}
