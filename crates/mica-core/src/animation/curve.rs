/// Easing curves in normalized time. Bézier x control points are clamped
/// to `[0,1]` for a single-valued time function. Y can overshoot.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Easing {
    Linear,
    /// WinUI ControlFastOutSlowInKeySpline (0,0,0,1).
    Control,
    CubicBezier(f32, f32, f32, f32),
    Steps(std::num::NonZeroU32),
}

impl Easing {
    pub fn sample(self, t: f32) -> f32 {
        let t = t.clamp(0., 1.);
        if t == 0. || t == 1. {
            return t;
        }
        match self {
            Self::Linear => t,
            Self::Control => {
                let u = t.cbrt();
                u * u * (3. - 2. * u)
            }
            Self::Steps(n) => {
                let n = n.get() as f32;
                (t * n).floor() / n
            }
            Self::CubicBezier(x1, y1, x2, y2) => {
                let bez = |u: f32, a: f32, b: f32| {
                    let v = 1. - u;
                    u * (3. * v * (v * a + u * b) + u * u)
                };
                let (mut lo, mut hi) = (0., 1.);
                let (a, b) = (x1.clamp(0., 1.), x2.clamp(0., 1.));
                for _ in 0..22 {
                    let u = (lo + hi) * 0.5;
                    let x = bez(u, a, b);
                    if x == t {
                        return bez(u, y1, y2);
                    }
                    if x < t {
                        lo = u;
                    } else {
                        hi = u;
                    }
                }
                bez((lo + hi) * 0.5, y1, y2)
            }
        }
    }
    pub(super) fn slope(self, t: f32) -> f32 {
        match self {
            Self::Linear => 1.,
            Self::Steps(_) => 0.,
            _ => {
                let (a, b) = ((t - 0.0005).max(0.), (t + 0.0005).min(1.));
                (self.sample(b) - self.sample(a)) / (b - a)
            }
        }
    }
}

/// Damped oscillator, specified by natural frequency in Hz and damping
/// ratio. A ratio of 1 is critically damped. Lower ratios overshoot.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spring {
    omega: f32,
    ratio: f32,
}

impl Default for Spring {
    fn default() -> Self {
        Self::new(3., 0.82)
    }
}

impl Spring {
    pub fn new(hz: f32, damping_ratio: f32) -> Self {
        assert!(hz.is_finite() && hz > 0. && damping_ratio.is_finite() && damping_ratio > 0.);
        Self {
            omega: std::f32::consts::TAU * hz,
            ratio: damping_ratio,
        }
    }
    // Fundamental solution of x'' + 2 z w x' + w² x = 0.
    // Return the state transition matrix, applied to every component.
    pub(super) fn response(self, t: f32) -> [f32; 4] {
        let w = self.omega;
        let k = w * self.ratio;
        let h = (k * k - w * w).abs().sqrt();
        let (c, s) = if h == 0. {
            let e = (-k * t).exp();
            (e, e * t)
        } else if k < w {
            let e = (-k * t).exp();
            let (sin, cos) = (h * t).sin_cos();
            (e * cos, e * sin / h)
        } else {
            // Use the two decaying modes instead of exp(-kt)*cosh(ht).
            let slow = (-w * w / (k + h) * t).exp();
            let fast = (-(k + h) * t).exp();
            ((slow + fast) * 0.5, (slow - fast) / (2. * h))
        };
        [c + k * s, s, -w * w * s, c - k * s]
    }
}
