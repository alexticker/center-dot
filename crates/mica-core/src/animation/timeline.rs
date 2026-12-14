use super::{Duration, Easing, Interpolate, Sample};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Forward,
    Reverse,
    Alternate,
    AlternateReverse,
}

/// Absolute offsets, with an easing curve for the segment ending at each stop.
/// A finite timeline holds its last sample until removed or restarted.
#[derive(Clone, Debug, PartialEq)]
pub struct Keyframes<T> {
    stops: Vec<(Duration, T, Easing)>,
    delay: Duration,
    direction: Direction,
    iterations: Option<u32>,
}

impl<T: Interpolate> Keyframes<T> {
    pub fn new(start: T) -> Self {
        Self {
            stops: vec![(Duration::ZERO, start, Easing::Linear)],
            delay: Duration::ZERO,
            direction: Direction::Forward,
            iterations: Some(1),
        }
    }
    /// Offsets must be strictly increasing, starting after time zero.
    pub fn at(mut self, offset: Duration, value: T, easing: Easing) -> Self {
        assert!(offset > self.duration(), "keyframe times must increase");
        self.stops.push((offset, value, easing));
        self
    }
    pub fn delay(mut self, delay: Duration) -> Self {
        self.delay = delay;
        self
    }
    pub fn direction(mut self, direction: Direction) -> Self {
        self.direction = direction;
        self
    }
    pub fn iterations(mut self, count: u32) -> Self {
        assert!(count > 0);
        self.iterations = Some(count);
        self
    }
    pub fn forever(mut self) -> Self {
        self.iterations = None;
        self
    }
    pub fn duration(&self) -> Duration {
        self.stops.last().unwrap().0
    }
    fn reverse(&self, cycle: u128) -> bool {
        match self.direction {
            Direction::Forward => false,
            Direction::Reverse => true,
            Direction::Alternate => cycle % 2 == 1,
            Direction::AlternateReverse => cycle.is_multiple_of(2),
        }
    }
    /// Infinite motion uses its initial sample when animations are disabled.
    pub fn rest(&self) -> T {
        let first = self
            .iterations
            .map_or(!self.reverse(0), |n| self.reverse((n - 1) as u128));
        if first {
            self.stops[0].1
        } else {
            self.stops.last().unwrap().1
        }
    }
    pub fn sample(&self, elapsed: Duration) -> Sample<T> {
        let d = self.duration().as_nanos();
        if d == 0 {
            return Sample::end(self.stops[0].1);
        }
        let elapsed = elapsed.saturating_sub(self.delay).as_nanos();
        let cycle = elapsed / d;
        if self.iterations.is_some_and(|n| cycle >= n as u128) {
            return Sample::end(self.rest());
        }
        let offset = elapsed % d;
        let tick = if self.reverse(cycle) {
            d - offset
        } else {
            offset
        };
        let i = self.stops.partition_point(|s| s.0.as_nanos() < tick);
        let value = if i == 0 {
            self.stops[0].1
        } else {
            let (start, a, _) = self.stops[i - 1];
            let (end, b, curve) = self.stops[i];
            let t = (tick - start.as_nanos()) as f32 / (end - start).as_nanos() as f32;
            a.mix(b, curve.sample(t))
        };
        Sample {
            value,
            running: true,
        }
    }
}
