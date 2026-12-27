//! Exact area coverage of polygons.
use crate::{Data, Pixels, cache::Cache};
use nativyra_core::Rect;
use std::{cell::RefCell, sync::Arc};

/// Rows that are accumulated at once.
const BAND: usize = 64;

type Masks = Cache<Box<[u32]>, Arc<Pixels>>;
thread_local! {
    /// Masks by the bits of the visible area and the points, and a buffer for
    /// building keys. Scenes do not outlive a frame, so masks cannot be kept
    /// there. Unused ones leave after some 4 MiB of others were drawn.
    static MASKS: RefCell<(Masks, Vec<u32>)> =
        RefCell::new((Cache::new(2 << 20, 4 << 20), Vec::new()));
}

/// Position and coverage of the part inside `clip`, which has to lie within
/// the scene.
pub(crate) fn cached(points: &[(f32, f32)], clip: Rect) -> Option<(u32, u32, Arc<Pixels>)> {
    let area = area(points, clip)?;
    let [x, y, w, h] = area;
    MASKS.with_borrow_mut(|(masks, key)| {
        key.clear();
        key.extend(area);
        key.extend(points.iter().flat_map(|p| [p.0.to_bits(), p.1.to_bits()]));
        if let Some(found) = masks.get(key.as_slice()) {
            return Some((x, y, found.clone()));
        }
        let mask = Data::Mask(rasterize(points, area));
        let pixels = Arc::new(Pixels::new(w, h, mask)?);
        let bytes = size_of_val(key.as_slice()) + pixels.bytes();
        masks.insert(key.as_slice().into(), pixels.clone(), bytes);
        Some((x, y, pixels))
    })
}

/// Visible pixels: position and size.
fn area(points: &[(f32, f32)], clip: Rect) -> Option<[u32; 4]> {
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
    Some([x0, y0, x1 - x0, y1 - y0].map(|v| v as u32))
}

/// One byte of coverage per pixel of an area.
fn rasterize(points: &[(f32, f32)], [x0, y0, w, h]: [u32; 4]) -> Vec<u8> {
    let (w, h) = (w as usize, h as usize);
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
    mask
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
    /// Position, size and coverage without the cache.
    fn rasterize(points: &[(f32, f32)], clip: Rect) -> Option<(u32, u32, u32, u32, Vec<u8>)> {
        let area @ [x, y, w, h] = area(points, clip)?;
        Some((x, y, w, h, super::rasterize(points, area)))
    }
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
    #[test]
    fn unchanged_polygons_are_rasterized_once() {
        let shape = |i: i32| [(1., 1.), (60., 2. + i as f32 / 512.), (9., 190.)];
        let pixels = |i, clip| cached(&shape(i), clip).unwrap().2;
        let first = pixels(0, CLIP);
        // A clip that cuts nothing does not matter, one that does is respected.
        let wide = Rect::new(0., 0., 100., 300.);
        assert!(Arc::ptr_eq(&first, &pixels(0, wide)));
        let cut = pixels(0, Rect::new(0., 0., 30., 200.));
        assert_eq!((first.width, cut.width), (59, 29));
        // Animated neighbors neither displace it nor pile up.
        for i in 1..5000 {
            pixels(i, CLIP);
            assert!(Arc::ptr_eq(&first, &pixels(0, CLIP)), "{i}");
        }
        let kept = MASKS.with_borrow(|(m, _)| m.values().map(|p| p.bytes()).sum::<usize>());
        assert!(kept < 12 << 20, "{kept}");
        for i in 0..2000 {
            pixels(5000 + i, CLIP);
        }
        assert!(!Arc::ptr_eq(&first, &pixels(0, CLIP)));
    }
}
