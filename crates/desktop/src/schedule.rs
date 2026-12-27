//! Timers of one window. The event loop sleeps until the earliest one.
use std::time::{Duration, Instant};

/// Identifies a timer started with `Window::after` or `Window::every`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Timer(u64);

/// Shorter delays would keep the event loop busy.
const SHORTEST: Duration = Duration::from_millis(1);

struct Entry {
    timer: Timer,
    at: Instant,
    every: Option<Duration>,
}
#[derive(Default)]
pub(crate) struct Schedule {
    entries: Vec<Entry>,
    last: u64,
}
impl Schedule {
    pub(crate) fn add(&mut self, now: Instant, delay: Duration, repeat: bool) -> Timer {
        self.last += 1;
        let timer = Timer(self.last);
        let delay = delay.max(SHORTEST);
        // A delay beyond the clock's range never elapses.
        if let Some(at) = now.checked_add(delay) {
            self.entries.push(Entry {
                timer,
                at,
                every: repeat.then_some(delay),
            });
        }
        timer
    }
    pub(crate) fn cancel(&mut self, timer: Timer) -> bool {
        let count = self.entries.len();
        self.entries.retain(|e| e.timer != timer);
        count != self.entries.len()
    }
    pub(crate) fn next(&self) -> Option<Instant> {
        self.entries.iter().map(|e| e.at).min()
    }
    /// Take the earliest elapsed timer. Repeating timers skip missed periods.
    pub(crate) fn due(&mut self, now: Instant) -> Option<Timer> {
        let (i, _) = self
            .entries
            .iter()
            .enumerate()
            .filter(|(_, e)| e.at <= now)
            .min_by_key(|(_, e)| e.at)?;
        let entry = &mut self.entries[i];
        let timer = entry.timer;
        match entry.every {
            Some(every) => {
                entry.at += every;
                if entry.at <= now {
                    entry.at = now + every;
                }
            }
            None => {
                self.entries.swap_remove(i);
            }
        }
        Some(timer)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn timers_fire_in_order_and_leave_nothing_behind() {
        let now = Instant::now();
        let ms = Duration::from_millis;
        let mut s = Schedule::default();
        assert_eq!(s.next(), None);
        let late = s.add(now, ms(20), false);
        let early = s.add(now, ms(10), false);
        let gone = s.add(now, ms(5), false);
        assert!(s.cancel(gone) && !s.cancel(gone));
        assert_eq!(s.next(), Some(now + ms(10)));
        assert_eq!(s.due(now + ms(9)), None);
        assert_eq!(s.due(now + ms(30)), Some(early));
        assert_eq!(s.due(now + ms(30)), Some(late));
        assert_eq!(s.due(now + ms(30)), None);
        assert_eq!(s.next(), None);
        s.add(now, Duration::MAX, false);
        assert_eq!(s.next(), None);
    }
    #[test]
    fn repeating_timer_keeps_phase_and_skips_missed_periods() {
        let now = Instant::now();
        let ms = Duration::from_millis;
        let mut s = Schedule::default();
        let tick = s.add(now, ms(10), true);
        assert_eq!(s.due(now + ms(12)), Some(tick));
        assert_eq!(s.next(), Some(now + ms(20)));
        assert_eq!(s.due(now + ms(95)), Some(tick));
        assert_eq!(s.due(now + ms(95)), None);
        assert_eq!(s.next(), Some(now + ms(105)));
        assert!(s.cancel(tick));
        assert_eq!(s.next(), None);
        let busy = s.add(now, Duration::ZERO, true);
        assert_eq!(s.due(now), None, "zero delays must not spin");
        assert_eq!(s.due(now + SHORTEST), Some(busy));
    }
}
