//! Identities of rows and sets of them. A set stores runs of neighboring keys,
//! so selecting all of a million rows takes a few bytes instead of an entry for
//! each of them.
use std::{collections::HashMap, ops::Range};

/// Which rows a table shows, in this order. A key identifies a row for as long
/// as it exists, for example its index in the unsorted data or a database id.
///
/// ```
/// # use nativyra_ui::RowKeys;
/// let plain = RowKeys::from(1_000_000);
/// let sorted = RowKeys::from(vec![7u32, 3, 5]);
/// assert_eq!((plain.get(9), sorted.get(1), sorted.get(3)), (Some(9), Some(3), None));
/// ```
#[derive(Clone, Debug)]
pub struct RowKeys(Keys);
#[derive(Clone, Debug)]
enum Keys {
    /// The position is the key.
    Count(usize),
    Small(Vec<u32>),
    Large(Vec<u64>),
}
impl From<usize> for RowKeys {
    fn from(count: usize) -> Self {
        Self(Keys::Count(count))
    }
}
impl From<Vec<u32>> for RowKeys {
    fn from(keys: Vec<u32>) -> Self {
        Self(Keys::Small(keys))
    }
}
impl From<Vec<u64>> for RowKeys {
    fn from(keys: Vec<u64>) -> Self {
        Self(Keys::Large(keys))
    }
}
impl RowKeys {
    pub fn len(&self) -> usize {
        match &self.0 {
            Keys::Count(n) => *n,
            Keys::Small(keys) => keys.len(),
            Keys::Large(keys) => keys.len(),
        }
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
    /// Key of the row at a position.
    pub fn get(&self, position: usize) -> Option<u64> {
        match &self.0 {
            Keys::Count(n) => (position < *n).then_some(position as u64),
            Keys::Small(keys) => keys.get(position).map(|&k| k.into()),
            Keys::Large(keys) => keys.get(position).copied(),
        }
    }
    /// Position of a row. Looks at all rows unless the keys are positions.
    pub fn position(&self, key: u64) -> Option<usize> {
        match &self.0 {
            Keys::Count(n) => usize::try_from(key).ok().filter(|k| k < n),
            Keys::Small(keys) => {
                let key = u32::try_from(key).ok()?;
                keys.iter().position(|&k| k == key)
            }
            Keys::Large(keys) => keys.iter().position(|&k| k == key),
        }
    }
    /// The keys of some rows as a set.
    pub(super) fn set(&self, rows: Range<usize>) -> KeySet {
        let rows = rows.start.min(self.len())..rows.end.min(self.len());
        if rows.is_empty() {
            return KeySet::default();
        }
        match &self.0 {
            Keys::Count(_) => {
                let mut set = KeySet::default();
                set.insert(rows.start as u64, rows.end as u64 - 1);
                set
            }
            Keys::Small(keys) => KeySet::collect(keys[rows].iter().map(|&k| k.into())),
            Keys::Large(keys) => KeySet::collect(keys[rows].iter().copied()),
        }
    }
    /// Positions of the rows whose keys are in a map, in order.
    pub(super) fn locate<T: Copy>(&self, map: &HashMap<u64, T>) -> Vec<(usize, T)> {
        if let Keys::Count(n) = self.0 {
            let mut found: Vec<_> = (map.iter())
                .filter_map(|(&k, &v)| Some((usize::try_from(k).ok().filter(|&k| k < n)?, v)))
                .collect();
            found.sort_unstable_by_key(|f| f.0);
            return found;
        }
        let find = |i| Some((i, *map.get(&self.get(i)?)?));
        (0..self.len()).filter_map(find).collect()
    }
}

/// Keys as sorted runs with both ends included, never touching each other.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct KeySet {
    runs: Vec<(u64, u64)>,
    len: u64,
}
fn size(run: &(u64, u64)) -> u64 {
    (run.1 - run.0).saturating_add(1)
}
impl KeySet {
    pub fn len(&self) -> u64 {
        self.len
    }
    pub fn clear(&mut self) {
        *self = Self::default();
    }
    pub fn contains(&self, key: u64) -> bool {
        let i = self.runs.partition_point(|r| r.1 < key);
        self.runs.get(i).is_some_and(|r| r.0 <= key)
    }
    pub fn iter(&self) -> impl Iterator<Item = u64> + '_ {
        self.runs.iter().flat_map(|&(a, b)| a..=b)
    }
    #[cfg(test)]
    pub fn runs(&self) -> usize {
        self.runs.len()
    }
    fn splice(&mut self, range: Range<usize>, new: impl IntoIterator<Item = (u64, u64)>) {
        let mut added = 0u64;
        let new = new.into_iter().inspect(|r| added += size(r));
        let removed: u64 = self.runs.splice(range, new).map(|r| size(&r)).sum();
        self.len = self.len.wrapping_add(added).wrapping_sub(removed);
    }
    /// Add all keys from `a` to `b`.
    pub fn insert(&mut self, a: u64, b: u64) {
        let first = self.runs.partition_point(|r| r.1 < a.saturating_sub(1));
        let last = self.runs.partition_point(|r| r.0 <= b.saturating_add(1));
        let joined = self.runs[first..last]
            .iter()
            .fold((a, b), |(a, b), r| (a.min(r.0), b.max(r.1)));
        self.splice(first..last, [joined]);
    }
    /// Take out all keys from `a` to `b`.
    pub fn remove(&mut self, a: u64, b: u64) {
        let first = self.runs.partition_point(|r| r.1 < a);
        let last = self.runs.partition_point(|r| r.0 <= b);
        if first >= last {
            return;
        }
        let (left, right) = (self.runs[first].0, self.runs[last - 1].1);
        let before = (left < a).then(|| (left, a - 1));
        let after = (right > b).then(|| (b + 1, right));
        self.splice(first..last, before.into_iter().chain(after));
    }
    /// Keys in any order. Dense ones are marked in a bitmap, which is much
    /// faster than sorting them.
    pub fn collect(keys: impl ExactSizeIterator<Item = u64> + Clone) -> Self {
        let count = keys.len();
        let ends = keys.clone().fold(None, |ends: Option<(u64, u64)>, k| {
            Some(ends.map_or((k, k), |(a, b)| (a.min(k), b.max(k))))
        });
        let Some((least, most)) = ends else {
            return Self::default();
        };
        let mut runs: Vec<(u64, u64)> = Vec::new();
        let mut add = |key: u64| match runs.last_mut() {
            Some(last) if last.1 == key => {}
            Some(last) if last.1 + 1 == key => last.1 = key,
            _ => runs.push((key, key)),
        };
        if most - least < 64 * count as u64 {
            let mut bits = vec![0u64; ((most - least) / 64 + 1) as usize];
            for k in keys {
                bits[((k - least) / 64) as usize] |= 1 << ((k - least) % 64);
            }
            for (i, mut word) in bits.into_iter().enumerate() {
                while word != 0 {
                    add(least + i as u64 * 64 + u64::from(word.trailing_zeros()));
                    word &= word - 1;
                }
            }
        } else {
            let mut keys: Vec<u64> = keys.collect();
            keys.sort_unstable();
            keys.into_iter().for_each(&mut add);
        }
        // Growing may have doubled it, and a selection stays for long.
        runs.shrink_to_fit();
        let len = runs.iter().map(size).sum();
        Self { runs, len }
    }
    pub fn union(&mut self, other: Self) {
        if self.runs.is_empty() {
            *self = other;
            return;
        }
        if other.runs.len() <= 4 {
            for (a, b) in other.runs {
                self.insert(a, b);
            }
            return;
        }
        let mut all = std::mem::take(&mut self.runs);
        all.extend(other.runs);
        // Two sorted parts, which this sort detects.
        all.sort();
        for (a, b) in all {
            match self.runs.last_mut() {
                Some(last) if a <= last.1.saturating_add(1) => last.1 = last.1.max(b),
                _ => self.runs.push((a, b)),
            }
        }
        self.len = self.runs.iter().map(size).sum();
    }
    /// Keep only what is also in the other set.
    pub fn intersect(&mut self, other: &Self) {
        let (mut i, mut j) = (0, 0);
        let mut runs = Vec::new();
        while let (Some(a), Some(b)) = (self.runs.get(i), other.runs.get(j)) {
            let (start, end) = (a.0.max(b.0), a.1.min(b.1));
            if start <= end {
                runs.push((start, end));
            }
            if a.1 < b.1 {
                i += 1;
            } else {
                j += 1;
            }
        }
        self.len = runs.iter().map(size).sum();
        self.runs = runs;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    fn check(set: &KeySet, model: &BTreeSet<u64>, what: &str) {
        assert!(set.iter().eq(model.iter().copied()), "{what}");
        assert_eq!(set.len(), model.len() as u64, "{what}");
        let apart = set.runs.windows(2).all(|w| w[0].1 + 1 < w[1].0);
        assert!(apart, "{what}: {:?}", set.runs);
    }
    #[test]
    fn sets_equal_a_plain_one() {
        let mut seed = 0x1234_5678_9abc_def1u64;
        let mut random = |n: u64| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed >> 20) % n
        };
        for round in 0..200 {
            let (mut set, mut model) = (KeySet::default(), BTreeSet::new());
            for step in 0..60 {
                let a = random(120);
                let b = a + random(15);
                let what = format!("round {round}, step {step}");
                match random(6) {
                    0..3 => {
                        set.insert(a, b);
                        model.extend(a..=b);
                    }
                    3 => {
                        set.remove(a, b);
                        model.retain(|k| !(a..=b).contains(k));
                    }
                    n => {
                        // Far apart keys are sorted, near ones use a bitmap.
                        let far = if random(2) == 0 { 1 } else { 1 << 40 };
                        let keys: Vec<u64> = (0..random(20)).map(|_| random(130) * far).collect();
                        let other = KeySet::collect(keys.iter().copied());
                        let plain: BTreeSet<u64> = keys.into_iter().collect();
                        check(&other, &plain, &what);
                        if n == 4 {
                            set.union(other);
                            model.extend(plain);
                        } else {
                            set.intersect(&other);
                            model.retain(|k| plain.contains(k));
                        }
                    }
                }
                check(&set, &model, &what);
                for key in 0..140 {
                    assert_eq!(set.contains(key), model.contains(&key), "{what}");
                }
            }
        }
        let mut all = KeySet::default();
        all.insert(0, u64::MAX);
        all.remove(5, 5);
        assert!(!all.contains(5) && all.contains(u64::MAX) && all.runs() == 2);
        all.insert(5, 5);
        assert_eq!(all.runs(), 1);
    }
    #[test]
    fn rows_of_each_kind() {
        let kinds = [
            RowKeys::from(4),
            RowKeys::from(vec![0u32, 1, 2, 3]),
            RowKeys::from(vec![0u64, 1, 2, 3]),
        ];
        let map: HashMap<u64, char> = [(9, 'x'), (3, 'b'), (1, 'a')].into();
        for rows in kinds {
            assert_eq!((rows.len(), rows.get(3), rows.get(4)), (4, Some(3), None));
            assert_eq!((rows.position(2), rows.position(4)), (Some(2), None));
            assert_eq!(rows.position(u64::MAX), None);
            assert_eq!(rows.set(1..99).iter().collect::<Vec<_>>(), [1, 2, 3]);
            assert_eq!(rows.set(4..9).len(), 0);
            assert_eq!(rows.locate(&map), [(1, 'a'), (3, 'b')]);
        }
        assert!(RowKeys::from(0).is_empty());
    }
}
