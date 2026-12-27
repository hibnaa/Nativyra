//! A bounded cache that never drops what the last frames used.
use std::{borrow::Borrow, collections::HashMap, hash::Hash};

struct Entry<V> {
    value: V,
    bytes: usize,
    frame: u64,
}
/// Entries carry the frame of their last use. Reclaiming happens only between
/// frames and only among entries that recent frames did not touch, so a
/// working set above the budget costs memory but never repeated work.
pub(crate) struct Cache<K, V> {
    /// Seeded at random like the default, which takes several times longer for
    /// short texts.
    entries: HashMap<K, Entry<V>, foldhash::fast::RandomState>,
    frame: u64,
    bytes: usize,
    used: usize,
    /// Idle entries are kept up to this size.
    keep: usize,
    /// A frame that touches more than this is split, which bounds memory even
    /// if frames are never announced.
    span: usize,
}
/// Approximate cost of one entry besides its content.
pub(crate) const ENTRY: usize = 128;

impl<K: Hash + Eq, V> Cache<K, V> {
    pub fn new(keep: usize, span: usize) -> Self {
        Self {
            entries: HashMap::default(),
            frame: 2,
            bytes: 0,
            used: 0,
            keep,
            span,
        }
    }
    #[cfg(feature = "text")]
    pub fn set_span(&mut self, span: usize) {
        self.span = span;
    }
    pub fn get<Q: Hash + Eq + ?Sized>(&mut self, key: &Q) -> Option<&V>
    where
        K: Borrow<Q>,
    {
        let e = self.entries.get_mut(key)?;
        if e.frame != self.frame {
            e.frame = self.frame;
            self.used += e.bytes;
        }
        Some(&e.value)
    }
    /// `bytes` is the size of key and value beyond the entry itself.
    pub fn insert(&mut self, key: K, value: V, bytes: usize) {
        if self.used >= self.span {
            self.advance();
        }
        let bytes = bytes + ENTRY;
        let entry = Entry {
            value,
            bytes,
            frame: self.frame,
        };
        self.bytes += bytes;
        self.used += bytes;
        if let Some(old) = self.entries.insert(key, entry) {
            self.bytes -= old.bytes;
            if old.frame == self.frame {
                self.used -= old.bytes;
            }
        }
    }
    /// Start a frame. Entries used in the two frames before it survive.
    pub fn advance(&mut self) {
        self.frame += 1;
        self.used = 0;
        if self.bytes <= self.keep {
            return;
        }
        let recent = self.frame - 2;
        let mut idle: Vec<_> = self
            .entries
            .values()
            .filter(|e| e.frame < recent)
            .map(|e| (e.frame, e.bytes))
            .collect();
        // Oldest first, below the budget so that the scan is not repeated for
        // every following insertion.
        idle.sort_unstable();
        let mut left = self.bytes;
        let mut cut = 0;
        for (frame, bytes) in idle {
            if left <= self.keep / 4 * 3 && frame >= cut {
                break;
            }
            left -= bytes;
            cut = frame + 1;
        }
        if cut > 0 {
            self.entries.retain(|_, e| e.frame >= cut);
            self.bytes = left;
        }
    }
    #[cfg(any(feature = "text", test))]
    pub fn clear(&mut self) {
        self.entries.clear();
        self.bytes = 0;
        self.used = 0;
    }
    #[cfg(any(feature = "text", test))]
    pub fn values(&self) -> impl Iterator<Item = &V> {
        self.entries.values().map(|e| &e.value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const SIZE: usize = 1000 - ENTRY;

    #[test]
    fn working_sets_above_the_budget_always_hit() {
        let mut c = Cache::new(10_000, usize::MAX);
        for frame in 0..5 {
            c.advance();
            for i in 0..100 {
                assert_eq!(c.get(&i).is_some(), frame > 0);
                c.insert(i, (), SIZE);
            }
            assert_eq!((c.bytes, c.used), (100_000, 100_000));
        }
    }
    #[test]
    fn idle_entries_leave_oldest_first_down_to_the_budget() {
        let mut c = Cache::new(10_000, usize::MAX);
        for frame in 0..200 {
            c.advance();
            c.insert(frame, (), SIZE);
            // Two protected frames plus the new entry may exceed the budget.
            assert!(c.bytes <= 11_000);
            assert!(frame == 0 || c.entries.contains_key(&(frame - 1)));
        }
        assert!(c.get(&199).is_some() && c.get(&198).is_some() && c.get(&100).is_none());
        c.clear();
        assert!(c.bytes == 0 && c.get(&199).is_none());
    }
    #[test]
    fn unannounced_frames_stay_bounded_without_a_cliff() {
        let mut c = Cache::new(10_000, 50_000);
        for i in 0..10_000 {
            c.insert(i, (), SIZE);
            assert!(c.bytes <= 160_000);
        }
        // A cyclic working set larger than one span is still kept.
        c.clear();
        for round in 0..6 {
            for i in 0..90 {
                let hit = c.get(&i).is_some();
                assert_eq!(hit, round > 0, "{round} {i}");
                if !hit {
                    c.insert(i, (), SIZE);
                }
            }
        }
    }
}
