//! Range mapping shared by pointer, keyboard and UI Automation.
use super::Rect;

/// Travel of the thumb center and the radius that captures a drag, in DIPs.
/// The skin supplies these so pointer coordinates agree with its drawing.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SliderGeometry {
    pub inset: f32,
    pub grip_radius: f32,
}

impl SliderGeometry {
    pub fn track(self, area: Rect) -> Rect {
        let inset = self
            .inset
            .max(0.)
            .min((area.right - area.left).max(0.) * 0.5);
        Rect {
            left: area.left + inset,
            right: area.right - inset,
            ..area
        }
    }
    pub fn value(self, area: Rect, x: f32, (lo, hi): (i32, i32)) -> i32 {
        let track = self.track(area);
        let fraction = (x - track.left) / (track.right - track.left).max(f32::EPSILON);
        (lo as f64 + (fraction.clamp(0., 1.) as f64 * (hi as f64 - lo as f64)).round()) as i32
    }
}
/// A slider's normalized position. Painting and pointer capture share this mapping.
pub fn fraction(value: i32, (lo, hi): (i32, i32)) -> f32 {
    if hi <= lo {
        return 0.;
    }
    ((value.clamp(lo, hi) as f64 - lo as f64) / (hi as f64 - lo as f64)) as f32
}

/// Page Up/Down and the advertised UIA LargeChange must agree. Keep
/// arithmetic wide for ranges spanning the entire signed 32-bit domain.
pub(crate) fn range_step(lo: i32, hi: i32) -> i32 {
    ((i64::from(hi) - i64::from(lo)) / 10).max(1) as i32
}
