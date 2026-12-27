//! Places of rows, of which some have a height of their own.
use super::RowKeys;
use std::collections::{HashMap, HashSet};

pub(super) struct Heights {
    base: f64,
    /// Rows with another height by key.
    own: HashMap<u64, f32>,
    /// The same rows by position, with their top edges.
    places: Vec<Place>,
    /// Added to the total by them.
    extra: f64,
}
struct Place {
    row: usize,
    top: f64,
    height: f64,
}
impl Heights {
    pub fn new(base: f32) -> Self {
        Self {
            base: base.into(),
            own: HashMap::new(),
            places: Vec::new(),
            extra: 0.,
        }
    }
    /// Returns false when nothing changed.
    pub fn set(&mut self, key: u64, height: Option<f32>) -> bool {
        match height {
            Some(h) => self.own.insert(key, h) != Some(h),
            None => self.own.remove(&key).is_some(),
        }
    }
    /// Follow a change of the rows or of a height.
    pub fn update(&mut self, rows: &RowKeys) {
        self.places.clear();
        self.extra = 0.;
        if self.own.is_empty() {
            return;
        }
        for (row, height) in rows.locate(&self.own) {
            let height = f64::from(height);
            self.places.push(Place {
                row,
                top: row as f64 * self.base + self.extra,
                height,
            });
            self.extra += height - self.base;
        }
    }
    pub fn prune(&mut self, rows: &RowKeys) {
        if self.own.len() > self.places.len() {
            let shown = |p: &Place| rows.get(p.row);
            let shown: HashSet<u64> = self.places.iter().filter_map(shown).collect();
            self.own.retain(|key, _| shown.contains(key));
        }
    }
    pub fn total(&self, count: usize) -> f64 {
        count as f64 * self.base + self.extra
    }
    /// The last row with its own height that is not behind `row`.
    fn before(&self, row: usize) -> Option<&Place> {
        let i = self.places.partition_point(|p| p.row <= row);
        self.places.get(i.checked_sub(1)?)
    }
    /// Top edge and height.
    pub fn row(&self, row: usize) -> (f64, f64) {
        match self.before(row) {
            None => (row as f64 * self.base, self.base),
            Some(p) if p.row == row => (p.top, p.height),
            Some(p) => {
                let behind = (row - p.row - 1) as f64;
                (p.top + p.height + behind * self.base, self.base)
            }
        }
    }
    /// Row at a distance from the top, which may lie behind the last one.
    pub fn at(&self, y: f64) -> usize {
        let i = self.places.partition_point(|p| p.top <= y);
        match i.checked_sub(1).map(|i| &self.places[i]) {
            None => (y / self.base).max(0.) as usize,
            Some(p) if y < p.top + p.height => p.row,
            Some(p) => p.row + 1 + ((y - p.top - p.height) / self.base) as usize,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn places_follow_keys_through_a_new_order() {
        let mut h = Heights::new(20.);
        assert_eq!((h.row(7), h.at(159.), h.total(9)), ((140., 20.), 7, 180.));
        assert!(h.set(2, Some(50.)) && !h.set(2, Some(50.)) && h.set(3, Some(10.)));
        let check = |h: &Heights, count: usize| {
            let mut y = 0.;
            for row in 0..count {
                let (top, height) = h.row(row);
                assert_eq!(top, y, "row {row}");
                assert_eq!((h.at(top), h.at(top + height - 0.5)), (row, row));
                y += height;
            }
            assert_eq!(h.total(count), y);
        };
        h.update(&RowKeys::from(6));
        assert_eq!((h.row(2), h.row(3)), ((40., 50.), (90., 10.)));
        check(&h, 6);
        h.update(&RowKeys::from(vec![3u32, 9, 8, 2]));
        assert_eq!((h.row(0), h.row(3)), ((0., 10.), (50., 50.)));
        check(&h, 4);
        assert!(h.set(2, None) && !h.set(2, None) && h.set(3, None));
        h.update(&RowKeys::from(6));
        assert_eq!(h.row(3), (60., 20.));
    }
}
