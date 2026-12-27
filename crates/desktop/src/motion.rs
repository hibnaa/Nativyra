//! Time for animated views.
use std::time::{Duration, Instant};

/// Passed to `Application::frame`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FrameTime {
    pub now: Instant,
    /// Time since the previous frame of an uninterrupted animation. Zero for
    /// its first frame.
    pub delta: Duration,
}

/// Cubic curves between the start and end of a transition.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Easing {
    Linear,
    /// Starts slowly.
    In,
    /// Ends slowly. Suits controls that answer input.
    #[default]
    Out,
    InOut,
}
impl Easing {
    /// Map progress to eased progress. Both run from 0 to 1.
    pub fn apply(self, progress: f32) -> f32 {
        let t = progress.clamp(0., 1.);
        let rest = 1. - t;
        match self {
            Self::Linear => t,
            Self::In => t * t * t,
            Self::Out => 1. - rest * rest * rest,
            Self::InOut if t < 0.5 => 4. * t * t * t,
            Self::InOut => 1. - 4. * rest * rest * rest,
        }
    }
}

/// A value that moves to its target over time.
#[derive(Clone, Copy, Debug)]
pub struct Transition {
    from: f32,
    to: f32,
    start: Option<Instant>,
    duration: Duration,
    easing: Easing,
}
impl Transition {
    pub fn new(value: f32, duration: Duration, easing: Easing) -> Self {
        Self {
            from: value,
            to: value,
            start: None,
            duration,
            easing,
        }
    }
    /// Move to a new target from wherever the value is now.
    pub fn to(&mut self, now: Instant, target: f32) {
        if target != self.to {
            self.from = self.value(now);
            self.to = target;
            self.start = Some(now);
        }
    }
    /// Take the target at once, for example when motion is reduced.
    pub fn jump(&mut self, target: f32) {
        self.to = target;
        self.start = None;
    }
    pub fn target(&self) -> f32 {
        self.to
    }
    pub fn value(&self, now: Instant) -> f32 {
        if !self.running(now) {
            return self.to;
        }
        let start = self.start.expect("running transitions have a start");
        let progress =
            now.saturating_duration_since(start).as_secs_f32() / self.duration.as_secs_f32();
        self.from + (self.to - self.from) * self.easing.apply(progress)
    }
    /// Whether later frames will show another value.
    pub fn running(&self, now: Instant) -> bool {
        self.start
            .is_some_and(|start| now.saturating_duration_since(start) < self.duration)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn curves_are_monotonic_and_meet_their_ends() {
        for easing in [Easing::Linear, Easing::In, Easing::Out, Easing::InOut] {
            assert_eq!(easing.apply(-1.), 0.);
            assert_eq!(easing.apply(2.), 1.);
            let mut last = 0.;
            for i in 0..=100 {
                let value = easing.apply(i as f32 / 100.);
                assert!(value >= last, "{easing:?} at {i}");
                last = value;
            }
        }
        assert!(Easing::In.apply(0.5) < 0.5 && Easing::Out.apply(0.5) > 0.5);
        assert_eq!(Easing::InOut.apply(0.5), 0.5);
    }
    #[test]
    fn transition_retargets_without_a_jump() {
        let start = Instant::now();
        let ms = Duration::from_millis;
        let mut t = Transition::new(0., ms(100), Easing::Linear);
        assert!(!t.running(start));
        t.to(start, 10.);
        assert_eq!(t.value(start), 0.);
        assert!((t.value(start + ms(50)) - 5.).abs() < 1e-4);
        t.to(start + ms(50), 0.);
        assert!((t.value(start + ms(50)) - 5.).abs() < 1e-4);
        assert!(t.running(start + ms(149)));
        assert!(!t.running(start + ms(150)));
        assert_eq!(t.value(start + ms(150)), 0.);
        t.to(start + ms(150), 3.);
        t.jump(7.);
        assert_eq!((t.value(start), t.running(start)), (7., false));
        let mut instant = Transition::new(0., Duration::ZERO, Easing::Out);
        instant.to(start, 1.);
        assert_eq!(instant.value(start), 1.);
    }
}
