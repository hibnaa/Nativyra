//! When the caret of a text field shows.
use std::time::{Duration, Instant};

#[derive(Clone, Copy)]
pub(crate) struct Blink {
    /// Between showing and hiding.
    pub(crate) time: Duration,
    /// Without input for so long, the caret stays and the process can sleep.
    pub(crate) stop: Duration,
}
impl Blink {
    /// The setting of the user. None for a caret that does not blink.
    pub(crate) fn system() -> Option<Self> {
        #[cfg(windows)]
        {
            let blink = nativyra_platform::caret_blink()?;
            Some(Self {
                time: blink.time,
                stop: blink.stop,
            })
        }
        #[cfg(not(windows))]
        Some(Self {
            time: Duration::from_millis(500),
            stop: Duration::from_secs(10),
        })
    }
}

#[derive(Default)]
pub(crate) struct Caret {
    start: Option<Instant>,
    /// When it changes next.
    pub(crate) next: Option<Instant>,
}
impl Caret {
    /// Show it for a full period, after input and while nobody can type.
    pub(crate) fn restart(&mut self) {
        *self = Self::default();
    }
    /// Whether the caret shows now.
    pub(crate) fn shows(&mut self, now: Instant, blink: Option<Blink>) -> bool {
        let start = *self.start.get_or_insert(now);
        let rested = now.saturating_duration_since(start);
        let blink = blink.filter(|b| !b.time.is_zero() && rested < b.stop);
        self.next = None;
        let Some(blink) = blink else { return true };
        let periods = rested.as_nanos() / blink.time.as_nanos();
        let past = Duration::from_nanos((rested.as_nanos() % blink.time.as_nanos()) as u64);
        self.next = Some(now + (blink.time - past));
        periods.is_multiple_of(2)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn blinks_until_the_user_rests() {
        let ms = Duration::from_millis;
        let blink = Some(Blink {
            time: ms(500),
            stop: ms(2000),
        });
        let start = Instant::now();
        let mut caret = Caret::default();
        for (at, shows, next) in [
            (0, true, Some(500)),
            (499, true, Some(500)),
            (500, false, Some(1000)),
            (1700, false, Some(2000)),
            (2000, true, None),
            (9999, true, None),
        ] {
            assert_eq!(caret.shows(start + ms(at), blink), shows, "{at}");
            assert_eq!(caret.next, next.map(|n| start + ms(n)), "{at}");
        }
        caret.restart();
        assert!(caret.shows(start + ms(700), blink));
        assert_eq!(caret.next, Some(start + ms(1200)));
        assert!(caret.shows(start + ms(1300), None) && caret.next.is_none());
    }
}
