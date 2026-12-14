use crate::element::Rect;
use windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F;

/// Linear animation space. Components may overshoot during a spring.
/// Clamp color channels or other constrained values at the paint boundary.
pub trait Interpolate: Copy + PartialEq + 'static {
    const ZERO: Self;
    fn combine(self, a: f32, other: Self, b: f32) -> Self;
    fn norm(self) -> f32;
    fn mix(self, other: Self, progress: f32) -> Self {
        self.combine(1. - progress, other, progress)
    }
}

impl Interpolate for f32 {
    const ZERO: Self = 0.;
    fn combine(self, a: f32, other: Self, b: f32) -> Self {
        self * a + other * b
    }
    fn norm(self) -> f32 {
        self.abs()
    }
}

impl<T: Interpolate, const N: usize> Interpolate for [T; N] {
    const ZERO: Self = [T::ZERO; N];
    fn combine(self, a: f32, other: Self, b: f32) -> Self {
        std::array::from_fn(|i| self[i].combine(a, other[i], b))
    }
    fn norm(self) -> f32 {
        self.into_iter().map(T::norm).fold(0., f32::max)
    }
}

macro_rules! components {
    ($name:ty, $($field:ident),+) => {
        impl Interpolate for $name {
            const ZERO:Self = Self {$($field:0.),+};
            fn combine(self,a:f32,other:Self,b:f32)->Self {
                Self {$($field:self.$field*a + other.$field*b),+}
            }
            fn norm(self)->f32 {0.0_f32$(.max(self.$field.abs()))+}
        }
    };
}
components!(Rect, left, top, right, bottom);
components!(D2D1_COLOR_F, r, g, b, a);
