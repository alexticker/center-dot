//! Frame-clock animations. Sample explicitly with [Animated] or [Keyframes],
//! or let [crate::Element::animated] and [crate::Element::timeline] retain
//! playback state, invalidate visible bounds and honor reduced motion.
mod curve;
mod timeline;
mod value;
pub use curve::{Easing, Spring};
use std::time::{Duration, Instant};
pub use timeline::{Direction, Keyframes};
pub use value::Interpolate;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Curve {
    Tween(Duration, Easing),
    Spring(Spring),
}

/// Timing for a target change. Delays are per change, including reversals.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Transition {
    pub curve: Curve,
    pub delay: Duration,
}
impl Transition {
    pub const fn tween(duration: Duration, easing: Easing) -> Self {
        Self {
            curve: Curve::Tween(duration, easing),
            delay: Duration::ZERO,
        }
    }
    pub const fn spring(spring: Spring) -> Self {
        Self {
            curve: Curve::Spring(spring),
            delay: Duration::ZERO,
        }
    }
    pub const fn delay(mut self, delay: Duration) -> Self {
        self.delay = delay;
        self
    }
}
impl Default for Transition {
    fn default() -> Self {
        Self::tween(Duration::from_millis(167), Easing::Control)
    }
}

/// A value and the need for another frame. No timers or threads are owned by a sample.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sample<T> {
    pub value: T,
    pub running: bool,
}
impl<T> Sample<T> {
    fn end(value: T) -> Self {
        Self {
            value,
            running: false,
        }
    }
}

struct Flight<T> {
    start: Instant,
    curve: Transition,
    from: T,
    velocity: T,
}

/// Retargetable motion. Spring retargeting preserves both position and
/// velocity. Sampling is independent of frame rate, even after a long pause.
pub struct Animated<T> {
    target: T,
    flight: Option<Flight<T>>,
}

impl<T: Interpolate> Animated<T> {
    pub fn new(value: T) -> Self {
        Self {
            target: value,
            flight: None,
        }
    }
    pub fn target(&self) -> T {
        self.target
    }
    pub fn finish(&mut self) -> Sample<T> {
        self.flight = None;
        Sample::end(self.target)
    }
    pub fn retarget(&mut self, now: Instant, target: T, spec: Transition) {
        if self.target == target {
            return;
        }
        let (from, velocity) = self.state(now);
        self.flight = Some(Flight {
            start: now,
            curve: spec,
            from,
            velocity,
        });
        self.target = target;
    }
    pub fn sample(&mut self, now: Instant) -> Sample<T> {
        let (value, _) = self.state(now);
        Sample {
            value,
            running: self.flight.is_some(),
        }
    }
    fn state(&mut self, now: Instant) -> (T, T) {
        let Some(f) = &self.flight else {
            return (self.target, T::ZERO);
        };
        let Some(t) = now
            .saturating_duration_since(f.start)
            .checked_sub(f.curve.delay)
        else {
            return (f.from, T::ZERO);
        };
        let delta = f.from.combine(1., self.target, -1.);
        match f.curve.curve {
            Curve::Tween(d, easing) if t < d => {
                let u = t.as_secs_f32() / d.as_secs_f32();
                let v = easing.slope(u) / d.as_secs_f32();
                return (
                    f.from.mix(self.target, easing.sample(u)),
                    delta.combine(-v, T::ZERO, 0.),
                );
            }
            Curve::Spring(spring) => {
                let [a, b, c, d] = spring.response(t.as_secs_f32());
                let offset = delta.combine(a, f.velocity, b);
                let velocity = delta.combine(c, f.velocity, d);
                if offset.norm() > 0.0001 || velocity.norm() > 0.001 {
                    return (self.target.combine(1., offset, 1.), velocity);
                }
            }
            _ => {}
        }
        (self.finish().value, T::ZERO)
    }
}

#[cfg(test)]
mod tests;
