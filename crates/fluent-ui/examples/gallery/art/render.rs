//! Original procedural art. All dimensions are DIPs on a 520-wide stage.
//! The sheet and controls share one projective transform. Distance fields
//! give their rims and shadows antialiased coverage at fractional DPI.
pub(super) const HEIGHT: f32 = 220.;

#[derive(Copy, Clone)]
struct Ink(f32, f32, f32);
const WHITE: Ink = rgb(0xffffff);
const BLACK: Ink = rgb(0);
const fn rgb(c: u32) -> Ink {
    Ink((c >> 16) as f32, ((c >> 8) & 255) as f32, (c & 255) as f32)
}

impl Ink {
    #[inline]
    fn mix(self, b: Self, t: f32) -> Self {
        let t = t.clamp(0., 1.);
        Self(
            self.0 + (b.0 - self.0) * t,
            self.1 + (b.1 - self.1) * t,
            self.2 + (b.2 - self.2) * t,
        )
    }
    #[inline]
    fn over(&mut self, b: Self, t: f32) {
        *self = self.mix(b, t);
    }
    fn pixel(self) -> u32 {
        let byte = |x: f32| (x + 0.5).clamp(0., 255.) as u32;
        0xff000000 | (byte(self.0) << 16) | (byte(self.1) << 8) | byte(self.2)
    }
}

#[inline]
fn soft(x: f32) -> f32 {
    let t = x.clamp(0., 1.);
    t * t * (3. - 2. * t)
}
#[inline]
fn radius(x: f32, y: f32) -> f32 {
    (x * x + y * y).sqrt()
}
#[inline]
fn rounded(x: f32, y: f32, w: f32, h: f32, r: f32) -> f32 {
    let dx = x.abs() - w / 2. + r;
    let dy = y.abs() - h / 2. + r;
    radius(dx.max(0.), dy.max(0.)) + dx.max(dy).min(0.) - r
}

struct Fold {
    edge: f32,
    span: f32,
    lip: Ink,
    face: Ink,
    shade: Ink,
}
impl Fold {
    // Each cross-section rolls from a bright translucent lip into a
    // saturated body. The far edge picks up a narrow reflected highlight.
    fn shade(&self, t: f32, aa: f32, base: &mut Ink) {
        let offset = t - self.edge;
        if offset < -32. || offset > self.span + aa {
            return;
        }
        if offset < -aa {
            base.over(rgb(0x1e2c88), 0.12 * soft(1. + offset / 32.));
            return;
        }
        let k = offset / self.span;
        let light = (1. - k).max(0.);
        if offset < 0. {
            base.over(rgb(0x1e2c88), 0.12 * soft(1. + offset / 32.));
        }
        let color = self
            .shade
            .mix(self.face, (1. - k * k) * 0.94)
            .mix(self.lip, light.powi(6))
            .mix(WHITE, 0.75 * soft(1. - offset / 3.))
            .mix(self.lip, 0.78 * soft((k - 0.89) * 9.09));
        base.over(
            color,
            (0.5 + offset.min(self.span - offset) / aa).clamp(0., 1.),
        );
    }
}

// Curves run along the rising diagonal (x-y). Precompute a cross-section
// for each diagonal instead of evaluating every trigonometric term per pixel.
fn folds(s: f32) -> [Fold; 4] {
    let twist = (s * 0.016 - 0.3).sin();
    let glint = soft((s * 0.025 + 0.9).sin() * 0.55 + 0.5);
    let blue = rgb(0x1bbcff).mix(rgb(0x724dfe), glint);
    let arc = 228. + 67. * (s * 0.021 - 1.27).sin() + 26. * (s * 0.014).cos();
    [
        Fold {
            edge: 236. + 71. * (s * 0.019 - 1.).sin(),
            span: 159.,
            lip: rgb(0xe3d6ff),
            face: rgb(0x916efa),
            shade: rgb(0x4231ac),
        },
        Fold {
            edge: arc - 14.,
            span: 90. + 28. * twist,
            lip: rgb(0xaffaff),
            face: rgb(0x208dff),
            shade: rgb(0x1b24bf),
        },
        Fold {
            edge: arc + 10. + 18. * twist,
            span: 112. - 35. * twist,
            lip: rgb(0x94faff),
            face: rgb(0x066cf7),
            shade: rgb(0x070a89),
        },
        Fold {
            edge: 265. + 63. * (s * 0.021 + 0.48).sin() + 9. * (s * 0.035).cos(),
            span: 99. - 53. * twist,
            lip: rgb(0x78f3ff).mix(rgb(0xe6a1ff), glint),
            face: blue,
            shade: rgb(0x2823ae),
        },
    ]
}

fn spectrum(angle: f32) -> Ink {
    let band = angle * 3. / std::f32::consts::PI;
    let channel =
        |offset: f32| (((band + offset).rem_euclid(6.) - 3.).abs() - 1.).clamp(0., 1.) * 244. + 11.;
    Ink(channel(0.), channel(4.), channel(2.))
}

struct Scene {
    dark: bool,
    px: f32,
    paper: Ink,
    ink: Ink,
    accent: Ink,
}

impl Scene {
    fn coverage(&self, d: f32) -> f32 {
        (0.5 - d / self.px).clamp(0., 1.)
    }

    fn controls(&self, x: f32, y: f32, c: &mut Ink) {
        let white = WHITE;
        let muted = self.paper.mix(self.ink, 0.27);
        let tray = rounded(x, y - 10., 269., 127., 11.);
        c.over(self.ink, self.coverage(tray) * 0.072);
        c.over(white, self.coverage(tray.abs() - 0.48) * 0.62);
        // A compact title bar with a three-dot menu and a primary switch.
        if y < -49. {
            for i in 0..3 {
                let cx = x + 126. - i as f32 * 10.;
                c.over(self.ink, self.coverage(radius(cx, y + 70.) - 2.35) * 0.66);
            }
            let toggle = rounded(x - 32., y + 70., 34., 17., 8.5);
            c.over(self.accent, self.coverage(toggle));
            c.over(self.paper, self.coverage(radius(x - 40., y + 70.) - 5.));
            c.over(
                self.ink,
                self.coverage(rounded(x + 51., y + 70., 72., 5., 2.5)) * 0.18,
            );
            return;
        }
        // A lacquered color wheel and the selection indicator.
        if x < -18. {
            let u = x + 76.;
            let v = y - 10.;
            let r = radius(u, v);
            if r < 50. {
                let color = spectrum((-v).atan2(u));
                let ink = white.mix(color, (r / 47.).powf(0.77));
                c.over(ink, self.coverage(r - 46.));
                c.over(self.ink, self.coverage((r - 46.).abs() - 0.5) * 0.15);
                let d = radius(u - 10., v - 32.);
                c.over(BLACK, 0.4 * soft(1. - (d - 5.).abs() / 3.));
                c.over(white, self.coverage((d - 5.).abs() - 1.4));
            }
            return;
        }
        // Three independently tinted tracks and raised white thumbs.
        let track = y + 23.;
        let row = (track / 23.).round().clamp(0., 2.);
        let dy = track - row * 23.;
        if dy.abs() < 13. {
            let d = rounded(x - 54., dy, 125., 5., 2.5);
            let k = (x + 8.) / 124.;
            let tint = match row as usize {
                0 => spectrum((1. - k) * std::f32::consts::TAU),
                1 => white.mix(rgb(0x504bfd), k),
                _ => rgb(0x121439).mix(rgb(0x13bcff), k),
            };
            c.over(tint, self.coverage(d));
            let dx = x - [34., 85., 66.][row as usize];
            let r = radius(dx, dy);
            c.over(BLACK, soft((11. - radius(dx, dy - 1.)) / 5.) * 0.33);
            c.over(white, self.coverage(r - 7.));
            c.over(rgb(0x3b48b8), self.coverage(r - 3.7));
        }
        if y > 34. {
            let field = rounded(x - 35., y - 51., 86., 19., 4.);
            c.over(self.paper, self.coverage(field));
            c.over(muted, self.coverage(field.abs() - 0.5));
            c.over(
                self.accent,
                self.coverage(rounded(x - 101., y - 51., 31., 19., 4.)),
            );
            for i in 0..5 {
                c.over(
                    self.accent,
                    self.coverage(rounded(x - 2. - i as f32 * 8., y - 51., 5., 5., 2.5)),
                );
            }
        }
    }

    fn panel(&self, x: f32, y: f32, c: &mut Ink) {
        if x < 132. {
            return;
        }
        // Inverse projection of a plane leaning back and slightly to the left.
        let dx = x - 383.;
        let dy = y - 79.;
        let a = 0.94 * dx - 0.58 * dy;
        let b = 0.49 * dx + 1.07 * dy;
        let f = 1. / (1. + 0.00062 * a - 0.00037 * b);
        let u = a * f;
        let v = b * f;
        // Back-lit floating pane, rotated independently around the surface normal.
        let au = u - v * 0.12 + 22.;
        let av = v + u * 0.12 + 14.;
        let sheet = rounded(au, av, 323., 193., 20.);
        c.over(rgb(0x3557d8), 0.18 * soft(1. - sheet / 22.));
        c.over(
            if self.dark {
                rgb(0x394270)
            } else {
                rgb(0xe6f3ff)
            },
            0.63 * self.coverage(sheet),
        );
        c.over(WHITE, self.coverage(sheet.abs() - 0.72) * 0.61);
        c.over(
            WHITE,
            soft((-au - av - 34.) / 160.) * self.coverage(sheet) * 0.19,
        );
        let distance = rounded(u, v, 315., 188., 18.);
        if distance > 92. {
            return;
        }
        let shadow = rounded(u - 7., v - 18., 315., 188., 18.);
        c.over(
            if self.dark { BLACK } else { rgb(0x14215d) },
            soft(1. - shadow / 61.) * 0.30,
        );
        c.over(BLACK, soft(1. - shadow / 20.) * 0.22);
        let depth = rounded(u - 2., v - 5., 315., 188., 18.);
        c.over(
            self.ink
                .mix(self.paper, 0.55)
                .mix(self.paper, 0.34 * soft((-u + 70.) / 130.)),
            self.coverage(depth),
        );
        let glow = (0.5 - (u + v) / 320.).clamp(0., 1.);
        let mut face = self.paper.mix(
            if self.dark {
                rgb(0x4f65a3)
            } else {
                rgb(0xb4ccfa)
            },
            0.61 * (1. - glow),
        );
        face.over(
            WHITE,
            soft(((-u - v) - 40.) / 190.) * if self.dark { 0.16 } else { 0.66 },
        );
        c.over(face, self.coverage(distance));
        c.over(
            WHITE,
            self.coverage(distance.abs() - 0.8) * if self.dark { 0.42 } else { 0.95 },
        );
        if distance < -4. {
            self.controls(u, v, c);
        }
        // Broad reflection that crosses the wheel and the card bevel.
        let shine = soft(1. - (u + 74. + v * 0.94).abs() / 53.);
        c.over(WHITE, self.coverage(distance) * shine * 0.116);
    }
}

pub(super) fn generate(w: usize, h: usize, dark: bool) -> Vec<u32> {
    let k = w as f32 / h as f32 * HEIGHT / 520.;
    let px = 520. / w as f32;
    let scene = Scene {
        dark,
        px,
        paper: if dark { rgb(0x232748) } else { rgb(0xf8fbff) },
        ink: if dark { WHITE } else { rgb(0x1c2b59) },
        accent: if dark { rgb(0x70c8ff) } else { rgb(0x146be7) },
    };
    let end = if dark { rgb(0x27272a) } else { rgb(0xf7f8fa) };
    let top = if dark { rgb(0x1e273b) } else { rgb(0xdae5f3) };
    let sky = if dark { rgb(0x303349) } else { rgb(0xe6edf7) };
    let gleam = if dark { rgb(0x5559a2) } else { rgb(0xb1d7fb) };
    let origin = 100. - 100. / k;
    let sections: Vec<_> = (0..w + h)
        .map(|i| folds((i as f32 - h as f32) * px - origin))
        .collect();
    let scan = |j: usize, row: &mut [u32]| {
        let dip = (j as f32 + 0.5) * HEIGHT / h as f32;
        let y = origin + (j as f32 + 0.5) * px;
        let base = top.mix(sky, dip / 220.);
        let fade = soft((dip - (HEIGHT - 52.)) / 52.);
        for (i, p) in row.iter_mut().enumerate() {
            let x = (i as f32 + 0.5) * px;
            let strips = &sections[i + h - j];
            let mut c = base.mix(gleam, soft(x / 400.));
            for strip in strips {
                strip.shade(x + y, px * 1.8, &mut c);
            }
            c = base.mix(c, soft((x - 17.) / 101.));
            scene.panel(x, y, &mut c);
            *p = c.mix(end, fade).pixel();
        }
    };
    let mut image = vec![0; w * h];
    let lanes = if image.len() >= 140_000 {
        std::thread::available_parallelism().map_or(1, |n| n.get().min(4))
    } else {
        1
    };
    let rows = h.div_ceil(lanes);
    std::thread::scope(|threads| {
        for (lane, strip) in image.chunks_mut(rows * w).enumerate() {
            let mut run = move || {
                for (j, row) in strip.chunks_exact_mut(w).enumerate() {
                    scan(lane * rows + j, row);
                }
            };
            if (lane + 1) * rows >= h {
                run()
            } else {
                threads.spawn(run);
            }
        }
    });
    image
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn illustration_meets_the_title_gradient_and_the_page_without_seams() {
        let width = 520;
        let height = HEIGHT as usize;
        for (dark, background) in [(false, 0xfff7f8fa), (true, 0xff27272a)] {
            let pixels = generate(width, height, dark);
            assert_eq!(pixels.len(), width * height);
            assert!(pixels.iter().all(|p| p >> 24 == 255));
            for row in pixels.chunks_exact(width) {
                assert!(row[..16].iter().all(|&p| p == row[0]));
            }
            assert!(
                pixels[(height - 1) * width..]
                    .iter()
                    .all(|&p| p == background)
            );
        }
    }
}
