//! Independent layout primitives. All coordinates are logical pixels.
use nativyra_core::Rect;
use std::ops::Range;

mod grid;
mod style;
mod tree;
pub use style::{Display, Edges, GridTrack, Insets, Justify, Layout, Length, Place};
pub use tree::{LayoutId, LayoutTree};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Axis {
    Horizontal,
    Vertical,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Track {
    min: f32,
    max: f32,
    weight: f32,
}
impl Track {
    pub fn new(min: f32, max: f32, weight: f32) -> Option<Self> {
        (min.is_finite() && min >= 0. && max >= min && weight.is_finite() && weight >= 0.)
            .then_some(Self { min, max, weight })
    }
    pub const FLEX: Self = Self {
        min: 0.,
        max: f32::INFINITY,
        weight: 1.,
    };
}

/// A stack caches its last allocation. Compose stacks by passing child
/// rectangles to other stacks. Minima overflow the parent when space runs out.
#[derive(Default)]
pub struct Stack {
    input: Option<(Rect, Axis, f32)>,
    tracks: Vec<Track>,
    rects: Vec<Rect>,
    lengths: Vec<f64>,
    caps: Vec<(f64, usize)>,
}
impl Stack {
    pub fn arrange(&mut self, bounds: Rect, axis: Axis, gap: f32, tracks: &[Track]) -> &[Rect] {
        let gap = if gap.is_finite() { gap.max(0.) } else { 0. };
        let key = Some((bounds, axis, gap));
        if self.input == key && self.tracks == tracks {
            return &self.rects;
        }
        self.input = key;
        self.tracks.clear();
        self.tracks.extend_from_slice(tracks);
        self.rects.clear();
        self.caps.clear();
        self.lengths.clear();
        if !bounds.valid() {
            self.rects.resize(tracks.len(), Rect::default());
            return &self.rects;
        }
        let horizontal = axis == Axis::Horizontal;
        let extent = if horizontal { bounds.w } else { bounds.h };
        let mut free = extent as f64 - gap as f64 * tracks.len().saturating_sub(1) as f64;
        for (i, t) in tracks.iter().enumerate() {
            free -= t.min as f64;
            self.lengths.push(t.min as f64);
            if t.weight > 0. && t.max > t.min {
                self.caps
                    .push(((t.max as f64 - t.min as f64) / t.weight as f64, i));
            }
        }
        // Saturate tracks in order of space per unit weight. Suffix weights
        // avoid cancellation when a large capped track precedes a small one.
        self.caps.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
        let mut sum = 0.;
        for &(_, i) in self.caps.iter().rev() {
            sum += tracks[i].weight as f64;
            self.lengths[i] = sum;
        }
        let mut unit = None;
        for &(cap, i) in &self.caps {
            let t = tracks[i];
            let share = unit.unwrap_or_else(|| free.max(0.) / self.lengths[i]);
            if share >= cap {
                self.lengths[i] = t.max as f64;
                free -= t.max as f64 - t.min as f64;
            } else {
                unit = Some(share);
                self.lengths[i] = t.min as f64 + share * t.weight as f64;
            }
        }
        let mut pos = if horizontal { bounds.x } else { bounds.y } as f64;
        for &len in &self.lengths {
            let start = pos as f32;
            pos += len;
            let size = pos as f32 - start;
            self.rects.push(if horizontal {
                Rect::new(start, bounds.y, size, bounds.h)
            } else {
                Rect::new(bounds.x, start, bounds.w, size)
            });
            pos += gap as f64;
        }
        &self.rects
    }
}

/// Greedy horizontal wrapping by track minima. Each line uses the same
/// weighted growth and caps as Stack. Oversize items occupy their own line.
/// Parents decide how to clip or scroll rows exceeding available height.
#[derive(Default)]
pub struct Flow {
    row: Stack,
    rects: Vec<Rect>,
}
impl Flow {
    pub fn arrange(&mut self, bounds: Rect, height: f32, gap: f32, tracks: &[Track]) -> &[Rect] {
        self.rects.clear();
        if !bounds.valid() || !height.is_finite() || height <= 0. || !gap.is_finite() || gap < 0. {
            self.rects.resize(tracks.len(), Rect::default());
            return &self.rects;
        }
        let mut start = 0;
        let mut y = f64::from(bounds.y);
        while start < tracks.len() {
            let mut end = start + 1;
            let mut width = f64::from(tracks[start].min);
            while let Some(next) = tracks.get(end) {
                width += f64::from(gap) + f64::from(next.min);
                if width > f64::from(bounds.w) {
                    break;
                }
                end += 1;
            }
            let row = Rect::new(bounds.x, y as f32, bounds.w, height);
            self.rects.extend_from_slice(self.row.arrange(
                row,
                Axis::Horizontal,
                gap,
                &tracks[start..end],
            ));
            y += f64::from(height) + f64::from(gap);
            start = end;
        }
        &self.rects
    }
}

/// Row-major uniform grid with no per-cell allocation.
#[derive(Clone, Copy, Debug)]
pub struct Grid {
    bounds: Rect,
    cols: u32,
    rows: u32,
    gap: f32,
}
impl Grid {
    pub fn new(bounds: Rect, cols: u32, rows: u32, gap: f32) -> Option<Self> {
        (bounds.valid()
            && cols > 0
            && rows > 0
            && gap.is_finite()
            && gap >= 0.
            && bounds.w > gap * (cols - 1) as f32
            && bounds.h > gap * (rows - 1) as f32)
            .then_some(Self {
                bounds,
                cols,
                rows,
                gap,
            })
    }
    pub fn cell(self, index: u64) -> Option<Rect> {
        let row = index / self.cols as u64;
        if row >= self.rows as u64 {
            return None;
        }
        let col = index % self.cols as u64;
        let b = self.bounds;
        let dx = (b.w + self.gap) / self.cols as f32;
        let dy = (b.h + self.gap) / self.rows as f32;
        Some(Rect::new(
            b.x + col as f32 * dx,
            b.y + row as f32 * dy,
            dx - self.gap,
            dy - self.gap,
        ))
    }
}

/// Fixed-height virtualization. Does not allocate or visit hidden rows.
pub fn visible_rows(
    count: usize,
    height: f64,
    offset: f64,
    viewport: f64,
    overscan: usize,
) -> Range<usize> {
    if !height.is_finite()
        || height <= 0.
        || !offset.is_finite()
        || !viewport.is_finite()
        || viewport <= 0.
    {
        return 0..0;
    }
    let offset = offset.max(0.);
    let first = (offset / height).floor() as usize;
    if first >= count {
        return count..count;
    }
    let end = ((offset + viewport) / height).ceil() as usize;
    first.saturating_sub(overscan)..end.saturating_add(overscan).min(count)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn redistribution_and_resize() {
        let mut s = Stack::default();
        let tracks = [
            Track::new(10., 20., 3.).unwrap(),
            Track::FLEX,
            Track::new(5., 5., 0.).unwrap(),
        ];
        let b = Rect::new(0., 0., 105., 7.);
        let a = s.arrange(b, Axis::Horizontal, 2., &tracks);
        assert_eq!(a[1], Rect::new(22., 0., 76., 7.));
        assert_eq!(a[2].x, 100.);
        assert_eq!(s.arrange(b, Axis::Vertical, 0., &tracks)[2].y, 10.);
        assert!(Track::new(5., 3., 0.).is_none());
    }
    #[test]
    fn wrap_respects_minima_gaps_and_row_caps() {
        let mut f = Flow::default();
        let mut r = Rect::new(2., 3., 100.5, 100.);
        let tracks = [
            Track::new(48., 50., 1.).unwrap(),
            Track::new(50., 100., 1.).unwrap(),
            Track::new(120., 120., 0.).unwrap(),
        ];
        let rects = f.arrange(r, 20., 2.5, &tracks);
        assert_eq!(rects[1], Rect::new(52.5, 3., 50., 20.));
        assert_eq!(rects[2], Rect::new(2., 25.5, 120., 20.));
        r.w = 100.;
        let rects = f.arrange(r, 20., 2.5, &tracks);
        assert_eq!(rects[0].w, 50.);
        assert_eq!(rects[1], Rect::new(2., 25.5, 100., 20.));
        assert_eq!(rects[2].y, 48.);
        assert!(f.arrange(r, 1., 0., &[]).is_empty());
        assert!(!f.arrange(r, f32::NAN, 0., &tracks)[0].valid());
    }
    #[test]
    fn nested_fractional() {
        let mut s = Stack::default();
        let r = s.arrange(
            Rect::new(2., 3., 90., 50.),
            Axis::Vertical,
            1.,
            &[Track::FLEX; 2],
        )[1];
        let g = Grid::new(r, 2, 1, 2.).unwrap();
        assert_eq!(g.cell(1), Some(Rect::new(48., 28.5, 44., 24.5)));
        assert!(g.cell(2).is_none());
        assert!(Grid::new(r, 0, 1, 0.).is_none());
    }
    #[test]
    fn million_rows() {
        assert_eq!(
            visible_rows(1_000_000, 20., 500_001., 100., 2),
            24998..25008
        );
        assert_eq!(
            visible_rows(1_000_000, 20., 19_999_980., 100., 2),
            999997..1_000_000
        );
        assert_eq!(visible_rows(1_000_000, 20., 0., 100., 0), 0..5);
        assert!(visible_rows(42, 0., 0., 2., 3).is_empty());
    }
}
