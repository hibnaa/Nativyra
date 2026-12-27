//! Exact area coverage of polygons.
use nativyra_core::Rect;

/// Rows that are accumulated at once.
const BAND: usize = 64;

/// Coverage of the part inside `clip`, which has to lie within the scene:
/// position, size and one byte per pixel.
pub(crate) fn rasterize(
    points: &[(f32, f32)],
    clip: Rect,
) -> Option<(u32, u32, u32, u32, Vec<u8>)> {
    let first = *points.first()?;
    if points.len() < 3 || points.iter().any(|p| !p.0.is_finite() || !p.1.is_finite()) {
        return None;
    }
    let (min, max) = points.iter().fold((first, first), |(a, b), p| {
        ((a.0.min(p.0), a.1.min(p.1)), (b.0.max(p.0), b.1.max(p.1)))
    });
    // Compare corners, because the size of huge polygons may overflow.
    let x0 = min.0.max(clip.x).floor();
    let y0 = min.1.max(clip.y).floor();
    let x1 = max.0.min(clip.x + clip.w).ceil();
    let y1 = max.1.min(clip.y + clip.h).ceil();
    if x1 <= x0 || y1 <= y0 {
        return None;
    }
    let (w, h) = ((x1 - x0) as usize, (y1 - y0) as usize);
    let local = |p: (f32, f32)| (p.0 as f64 - x0 as f64, p.1 as f64 - y0 as f64);
    let mut mask = vec![0; w * h];
    // Every edge adds its signed height to the pixels right of it, stored as
    // differences between neighbors.
    let stride = w + 2;
    let mut sums = vec![0f32; stride * BAND.min(h)];
    for (n, rows) in mask.chunks_mut(w * BAND).enumerate() {
        sums.fill(0.);
        let top = (n * BAND) as f64;
        let height = (rows.len() / w) as f64;
        for (i, &p) in points.iter().enumerate() {
            let (a, b) = (local(p), local(points[(i + 1) % points.len()]));
            let (a, b) = ((a.0, a.1 - top), (b.0, b.1 - top));
            if a.1 < b.1 {
                edge(&mut sums, w, height, a, b, 1.);
            } else if b.1 < a.1 {
                edge(&mut sums, w, height, b, a, -1.);
            }
        }
        for (row, sums) in rows.chunks_mut(w).zip(sums.chunks(stride)) {
            let mut sum = 0.;
            for (out, step) in row.iter_mut().zip(sums) {
                sum += step;
                *out = (sum.abs().min(1.) * 255.).round() as u8;
            }
        }
    }
    Some((x0 as u32, y0 as u32, w as u32, h as u32, mask))
}

/// An edge going down from `a` to `b`, cut to the band.
fn edge(sums: &mut [f32], w: usize, height: f64, a: (f64, f64), b: (f64, f64), sign: f64) {
    let slope = (b.0 - a.0) / (b.1 - a.1);
    let at = |y: f64| a.0 + (y - a.1) * slope;
    let (top, bottom) = (a.1.max(0.), b.1.min(height));
    let mut y = top;
    while y < bottom {
        let mut next = (y.floor() + 1.).min(bottom);
        let row = y as usize;
        // Cut again where the edge enters or leaves the visible columns.
        for x in [0., w as f64] {
            let cross = a.1 + (x - a.0) / slope;
            if cross > y && cross < next {
                next = cross;
            }
        }
        let (x0, x1) = (at(y), at(next));
        // Left of the mask it covers whole rows, right of it nothing.
        let limit = w as f64;
        if x0 < limit || x1 < limit {
            let (x0, x1) = (x0.clamp(0., limit), x1.clamp(0., limit));
            let row = &mut sums[row * (w + 2)..][..w + 2];
            step(row, x0.min(x1), x0.max(x1), sign * (next - y));
        }
        y = next;
    }
}
/// Distribute a height over the pixels that the edge crosses in one row.
fn step(row: &mut [f32], x0: f64, x1: f64, height: f64) {
    let first = x0 as usize;
    if x1 <= first as f64 + 1. {
        // Within one pixel, the mean position splits the area.
        let part = (x0 + x1) * 0.5 - first as f64;
        row[first] += (height * (1. - part)) as f32;
        row[first + 1] += (height * part) as f32;
        return;
    }
    // Area to the left of the edge up to column x, integrated over the row.
    let area = |x: f64| {
        let d = (x - x0).clamp(0., x1 - x0);
        d * d / (2. * (x1 - x0)) + (x - x1).max(0.)
    };
    let (mut filled, mut before) = (0., 0.);
    for (x, out) in (first..).zip(&mut row[first..]) {
        let total = area(x as f64 + 1.);
        let covered = total - filled;
        *out += (height * (covered - before)) as f32;
        (filled, before) = (total, covered);
        if x as f64 >= x1 {
            break;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const CLIP: Rect = Rect::new(0., 0., 64., 200.);

    #[test]
    fn coverage_is_the_exact_area() {
        let square = [(1.25, 1.5), (4.5, 1.5), (4.5, 3.), (1.25, 3.)];
        let (x, y, w, h, mask) = rasterize(&square, CLIP).unwrap();
        assert_eq!((x, y, w, h), (1, 1, 4, 2));
        assert_eq!(mask, [96, 128, 128, 64, 191, 255, 255, 128]);
        // The direction does not matter.
        let back: Vec<_> = square.into_iter().rev().collect();
        assert_eq!(rasterize(&back, CLIP).unwrap().4, mask);
        let (.., w, _, mask) = rasterize(&[(0., 0.), (8., 0.), (0., 4.)], CLIP).unwrap();
        assert_eq!(w, 8);
        assert_eq!(mask[..8], [255, 255, 255, 255, 255, 255, 191, 64]);
        let sum: u32 = mask.iter().map(|&a| a as u32).sum();
        assert!(sum.abs_diff(16 * 255) < 8, "{sum}");
    }
    #[test]
    fn clipping_equals_cutting_the_full_mask() {
        let star: Vec<_> = (0..5)
            .map(|i| {
                let a = (i * 2) as f32 * std::f32::consts::TAU / 5. + 0.1;
                (30. + 29. * a.cos(), 90. + 85. * a.sin())
            })
            .collect();
        let full = rasterize(&star, CLIP).unwrap();
        let pixel = |m: &(u32, u32, u32, u32, Vec<u8>), x: u32, y: u32| {
            let inside = x >= m.0 && y >= m.1 && x < m.0 + m.2 && y < m.1 + m.3;
            inside.then(|| m.4[((y - m.1) * m.2 + x - m.0) as usize])
        };
        let part = rasterize(&star, Rect::new(20., 60., 17., 31.)).unwrap();
        for (x, y) in (60..91).flat_map(|y| (20..37).map(move |x| (x, y))) {
            let (a, b) = (pixel(&full, x, y), pixel(&part, x, y));
            assert!(a.unwrap_or(0).abs_diff(b.unwrap_or(0)) <= 1, "{x},{y}");
        }
        // The center is wound twice and stays filled.
        assert_eq!(pixel(&full, 30, 90), Some(255));
    }
    #[test]
    fn unusual_input_is_harmless() {
        assert!(rasterize(&[(0., 0.), (9., 9.)], CLIP).is_none());
        assert!(rasterize(&[(0., 0.), (9., f32::NAN), (4., 1.)], CLIP).is_none());
        assert!(rasterize(&[(70., 0.), (90., 0.), (80., 9.)], CLIP).is_none());
        assert!(rasterize(&[(1., 1.); 5], CLIP).is_none());
        let m = f32::MAX;
        let huge = [(-m, -m), (m, -m), (m, m), (-m, m)];
        assert!(rasterize(&huge, CLIP).unwrap().4.iter().all(|&a| a == 255));
        assert!(rasterize(&[(-m, 0.), (m, 100.), (3., m)], CLIP).is_some());
    }
}
