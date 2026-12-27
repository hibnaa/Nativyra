//! Placement and track sizes of grid containers.
use crate::style::{GridTrack, Layout};

pub(crate) struct Cell {
    /// Node in the tree.
    pub slot: u32,
    pub column: usize,
    pub row: usize,
    pub columns: usize,
    pub rows: usize,
}
/// Results that later passes need again.
#[derive(Default)]
pub(crate) struct Grid {
    pub cells: Vec<Cell>,
    /// Smallest and preferred size of each track.
    pub columns: Vec<(f64, f64)>,
    pub rows: Vec<(f64, f64)>,
}

impl Grid {
    /// Assign cells in order. A child that does not fit into the rest of a row
    /// starts the next one.
    pub fn place<'a>(&mut self, style: &Layout, children: impl Iterator<Item = (u32, &'a Layout)>) {
        self.cells.clear();
        let mut count = style.columns.len().max(1);
        // First row below everything placed so far, for each column.
        let mut free = vec![0; count];
        let (mut row, mut column) = (0, 0);
        for (slot, child) in children {
            let (columns, rows) = (usize::from(child.span.0), usize::from(child.span.1));
            if let Some((c, r)) = child.cell {
                let (column, row) = (c.into(), r.into());
                count = count.max(column + columns);
                self.cells.push(Cell {
                    slot,
                    column,
                    row,
                    columns,
                    rows,
                });
                continue;
            }
            let columns = columns.min(free.len());
            let last = free.len() - columns;
            loop {
                let fits = |c: &usize| free[*c..c + columns].iter().all(|&f| f <= row);
                if let Some(c) = (column..=last).find(fits) {
                    column = c;
                    break;
                }
                // The first row with room, but at least the next one.
                let clear = |c: usize| free[c..c + columns].iter().copied().max();
                let first = (0..=last).filter_map(clear).min().unwrap_or(0);
                (row, column) = (first.max(row + 1), 0);
            }
            free[column..column + columns].fill(row + rows);
            self.cells.push(Cell {
                slot,
                column,
                row,
                columns,
                rows,
            });
            column += columns;
        }
        let height = self.cells.iter().map(|c| c.row + c.rows).max();
        self.columns.resize(count, (0., 0.));
        self.rows
            .resize(height.unwrap_or(0).max(style.rows.len()), (0., 0.));
    }
}

fn kind(tracks: &[GridTrack], i: usize) -> GridTrack {
    tracks.get(i).copied().unwrap_or_default()
}

/// Smallest and preferred sizes of the tracks from what lies in them, given
/// as first track, number of tracks, smallest and preferred size.
pub(crate) fn measure(
    tracks: &[GridTrack],
    sizes: &mut [(f64, f64)],
    gap: f64,
    items: impl Iterator<Item = (usize, usize, f64, f64)> + Clone,
) {
    for (i, size) in sizes.iter_mut().enumerate() {
        *size = match kind(tracks, i) {
            GridTrack::Fixed(v) => (v.into(), v.into()),
            _ => (0., 0.),
        };
    }
    for (at, _, min, preferred) in items.clone().filter(|i| i.1 == 1) {
        if !matches!(kind(tracks, at), GridTrack::Fixed(_)) {
            let size = &mut sizes[at];
            *size = (size.0.max(min), size.1.max(preferred));
        }
    }
    // What a child needs beyond its tracks goes to those that can give way.
    for (at, span, min, preferred) in items.filter(|i| i.1 > 1) {
        let covered = at..at + span;
        let elastic = |fraction: bool| {
            covered.clone().filter(move |&i| match kind(tracks, i) {
                GridTrack::Auto => !fraction,
                GridTrack::Fixed(_) => false,
                GridTrack::Fraction(_) => fraction,
            })
        };
        let fraction = elastic(true).next().is_some();
        let count = elastic(fraction).count();
        if count == 0 {
            continue;
        }
        let sum = |f: fn(&(f64, f64)) -> f64| sizes[covered.clone()].iter().map(f).sum::<f64>();
        let gaps = gap * (span - 1) as f64;
        let more_min = (min - gaps - sum(|s| s.0)).max(0.) / count as f64;
        let more = (preferred - gaps - sum(|s| s.1)).max(0.) / count as f64;
        for i in elastic(fraction) {
            sizes[i].0 += more_min;
            sizes[i].1 += more;
        }
    }
    // Fractions keep their proportions, so the neediest one decides.
    let weight = |i: usize| match kind(tracks, i) {
        GridTrack::Fraction(w) => Some(f64::from(w)),
        _ => None,
    };
    let units = sizes.iter().enumerate();
    let unit = units.filter_map(|(i, s)| Some(s.1 / weight(i)?));
    let unit = unit.fold(0., f64::max);
    for (i, size) in sizes.iter_mut().enumerate() {
        if let Some(w) = weight(i) {
            size.1 = unit * w;
        }
        size.1 = size.1.max(size.0);
    }
}

/// Final track sizes within `space`.
pub(crate) fn resolve(
    tracks: &[GridTrack],
    sizes: &[(f64, f64)],
    space: f64,
    gap: f64,
    out: &mut Vec<f64>,
) {
    out.clear();
    let mut fractions: Vec<(f64, f64, usize)> = Vec::new();
    for (i, size) in sizes.iter().enumerate() {
        if let GridTrack::Fraction(w) = kind(tracks, i) {
            fractions.push((size.0 / f64::from(w), w.into(), i));
            out.push(size.0);
        } else {
            out.push(size.1);
        }
    }
    let used: f64 = out.iter().sum::<f64>() + gap * sizes.len().saturating_sub(1) as f64;
    let free = space - used;
    if free < 0. {
        // Automatic tracks give back what they do not strictly need.
        let spare: f64 = (0..out.len()).map(|i| out[i] - sizes[i].0).sum();
        if spare > 0. {
            let part = (-free / spare).min(1.);
            for (length, size) in out.iter_mut().zip(sizes) {
                *length -= (*length - size.0) * part;
            }
        }
        return;
    }
    if fractions.is_empty() {
        return;
    }
    // Tracks whose content needs more than their share leave the division.
    fractions.sort_unstable_by(|a, b| b.0.total_cmp(&a.0).then(a.2.cmp(&b.2)));
    let mut rest = free + fractions.iter().map(|f| f.0 * f.1).sum::<f64>();
    let mut weights: Vec<f64> = fractions.iter().map(|f| f.1).collect();
    for i in (1..weights.len()).rev() {
        weights[i - 1] += weights[i];
    }
    for (n, &(least, weight, i)) in fractions.iter().enumerate() {
        let unit = rest / weights[n];
        if unit > least {
            for &(_, weight, i) in &fractions[n..] {
                out[i] = unit * weight;
            }
            return;
        }
        rest -= least * weight;
        out[i] = least * weight;
    }
}
