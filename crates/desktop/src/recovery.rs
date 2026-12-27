//! Reaction to failed GPU frames, independent of any graphics API.
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Fault {
    /// The surface was busy. The device is fine.
    Surface,
    DeviceLost,
    /// The scene does not fit the device.
    Limit,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Action {
    /// Keep the last frame on screen and draw again after this delay.
    Retry(Duration),
    /// Create a new device and draw this frame again.
    Rebuild,
    /// Draw this and the following frames on the CPU.
    Software,
}

const FIRST_RETRY: Duration = Duration::from_millis(16);
const LAST_RETRY: Duration = Duration::from_secs(1);
/// About 15 seconds of an unusable surface. It will not come back by itself.
const MAX_SKIPPED: u32 = 20;
/// A device that keeps dying costs a stall per frame. Accept a few losses a
/// minute, such as driver updates and resets.
const MAX_REBUILDS: u32 = 5;
const REBUILD_PERIOD: Duration = Duration::from_secs(60);
/// Doubles with each consecutive fallback, up to 16 minutes.
const COOLDOWN: Duration = Duration::from_secs(30);
const MAX_DOUBLINGS: u32 = 5;
/// A resize often removes the cause, so it shortens the wait. The remaining
/// wait keeps an interactive resize from creating a device per frame.
const RESIZED_SPEEDUP: u32 = 10;

#[derive(Default)]
pub(crate) struct Recovery {
    /// Consecutive frames without a surface.
    skipped: u32,
    /// No frame was shown since the last rebuild.
    rebuilt: bool,
    rebuilds: u32,
    period: Option<Instant>,
    /// When the CPU took over.
    fallback: Option<Instant>,
    /// When hardware was last tried again after a fallback.
    returned: Option<Instant>,
    doublings: u32,
}
impl Recovery {
    pub(crate) fn fault(&mut self, now: Instant, fault: Fault) -> Action {
        match fault {
            Fault::Surface if self.skipped < MAX_SKIPPED => {
                let delay = FIRST_RETRY * (1 << self.skipped.min(10));
                self.skipped += 1;
                Action::Retry(delay.min(LAST_RETRY))
            }
            Fault::Limit => self.fall_back(now),
            Fault::Surface | Fault::DeviceLost => {
                if self
                    .period
                    .is_none_or(|start| now.duration_since(start) > REBUILD_PERIOD)
                {
                    self.period = Some(now);
                    self.rebuilds = 0;
                }
                if self.rebuilt || self.rebuilds >= MAX_REBUILDS {
                    return self.fall_back(now);
                }
                self.skipped = 0;
                self.rebuilt = true;
                self.rebuilds += 1;
                Action::Rebuild
            }
        }
    }
    /// A hardware frame reached the screen.
    pub(crate) fn presented(&mut self) {
        self.skipped = 0;
        self.rebuilt = false;
    }
    /// Hardware is unusable. Later calls to `retry` decide when to go back.
    pub(crate) fn fall_back(&mut self, now: Instant) -> Action {
        let steady = self
            .returned
            .is_some_and(|start| now.duration_since(start) > self.cooldown());
        self.doublings = match self.returned {
            Some(_) if !steady => (self.doublings + 1).min(MAX_DOUBLINGS),
            _ => 0,
        };
        self.skipped = 0;
        self.rebuilt = false;
        self.fallback = Some(now);
        Action::Software
    }
    fn cooldown(&self) -> Duration {
        COOLDOWN * (1 << self.doublings)
    }
    /// Whether a frame drawn now should try hardware again. Only asked when a
    /// frame is due anyway, so waiting costs no wakeups.
    pub(crate) fn retry(&mut self, now: Instant, resized: bool) -> bool {
        let Some(start) = self.fallback else {
            return false;
        };
        let wait = self.cooldown() / if resized { RESIZED_SPEEDUP } else { 1 };
        if now.duration_since(start) < wait {
            return false;
        }
        self.fallback = None;
        self.returned = Some(now);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const SECOND: Duration = Duration::from_secs(1);

    #[test]
    fn busy_surface_backs_off_without_touching_the_device() {
        let now = Instant::now();
        let mut r = Recovery::default();
        let mut last = Duration::ZERO;
        for _ in 0..MAX_SKIPPED {
            let Action::Retry(delay) = r.fault(now, Fault::Surface) else {
                panic!("the device is healthy")
            };
            assert!(delay >= last && delay >= FIRST_RETRY && delay <= LAST_RETRY);
            last = delay;
        }
        assert_eq!(last, LAST_RETRY);
        // Permanently unusable: replace it once, then give up.
        assert_eq!(r.fault(now, Fault::Surface), Action::Rebuild);
        r.presented();
        assert_eq!(r.fault(now, Fault::Surface), Action::Retry(FIRST_RETRY));
    }

    #[test]
    fn lost_device_is_rebuilt_once_per_shown_frame() {
        let now = Instant::now();
        let mut r = Recovery::default();
        assert_eq!(r.fault(now, Fault::DeviceLost), Action::Rebuild);
        assert_eq!(r.fault(now, Fault::DeviceLost), Action::Software);
        let mut r = Recovery::default();
        for _ in 0..MAX_REBUILDS {
            assert_eq!(r.fault(now, Fault::DeviceLost), Action::Rebuild);
            r.presented();
        }
        assert_eq!(r.fault(now, Fault::DeviceLost), Action::Software);
        assert!(r.retry(now + 31 * SECOND, false));
        let later = now + REBUILD_PERIOD + SECOND;
        assert_eq!(r.fault(later, Fault::DeviceLost), Action::Rebuild);
    }

    #[test]
    fn limit_goes_to_cpu_and_returns_later() {
        let start = Instant::now();
        let mut r = Recovery::default();
        assert!(!r.retry(start, true), "nothing failed yet");
        assert_eq!(r.fault(start, Fault::Limit), Action::Software);
        assert!(!r.retry(start + SECOND, true));
        assert!(!r.retry(start + 5 * SECOND, false));
        assert!(r.retry(start + 5 * SECOND, true));
        assert!(!r.retry(start + 500 * SECOND, false), "already back");
    }

    #[test]
    fn repeated_limits_wait_longer_until_hardware_holds() {
        let mut now = Instant::now();
        let mut r = Recovery::default();
        r.fault(now, Fault::Limit);
        for doubling in 0..8u32 {
            let wait = COOLDOWN * (1 << doubling.min(MAX_DOUBLINGS));
            assert!(!r.retry(now + wait - SECOND, false));
            now += wait;
            assert!(r.retry(now, false));
            r.presented();
            assert_eq!(r.fault(now, Fault::Limit), Action::Software);
        }
        now += 2000 * SECOND;
        assert!(r.retry(now, false));
        r.presented();
        now += 2000 * SECOND;
        r.fault(now, Fault::Limit);
        assert!(r.retry(now + COOLDOWN, false), "steady use resets the wait");
    }
}
