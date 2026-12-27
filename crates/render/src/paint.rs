//! Software renderer. It defines the pixels that the GPU has to match.
use super::*;

// Pixels are 0x00RRGGBB. Red and blue are far enough apart to share one
// multiplication, which also lets the compiler vectorize whole rows.
const PAIR: u32 = 0x00ff_00ff;
const HALF: u32 = 0x007f_007f;

/// Exact division by 255 of two 16-bit values up to 65152.
#[inline(always)]
fn div255(n: u32) -> u32 {
    ((n + 0x0001_0001 + ((n >> 8) & PAIR)) >> 8) & PAIR
}
/// `(source * alpha + dst * (255 - alpha) + 127) / 255` for every channel.
#[inline(always)]
fn blend(dst: u32, source: u32, alpha: u32) -> u32 {
    let keep = 255 - alpha;
    let rb = (source & PAIR) * alpha + (dst & PAIR) * keep + HALF;
    let g = (source >> 8 & 255) * alpha + (dst >> 8 & 255) * keep + 127;
    div255(rb) | div255(g) << 8
}
#[inline(always)]
fn dim(a: u8, by: u8) -> u32 {
    div255(a as u32 * by as u32 + 127)
}
#[inline(always)]
fn pack([r, g, b, _]: Rgba) -> u32 {
    u32::from_be_bytes([0, r, g, b])
}

fn solid(dst: &mut [u32], source: u32, alpha: u32) {
    match alpha {
        0 => {}
        255 => dst.fill(source),
        _ => {
            let keep = 255 - alpha;
            let rb = (source & PAIR) * alpha + HALF;
            let g = (source >> 8 & 255) * alpha + 127;
            for d in dst {
                let low = div255((*d & PAIR) * keep + rb);
                *d = low | div255((*d >> 8 & 255) * keep + g) << 8;
            }
        }
    }
}
/// Most of a text mask is empty, and much of the rest is solid.
fn mask(dst: &mut [u32], coverage: &[u8], color: Rgba) {
    let source = pack(color);
    let (chunks, rest) = dst.as_chunks_mut::<8>();
    let (masks, tail) = coverage.as_chunks::<8>();
    for (dst, mask) in chunks.iter_mut().zip(masks) {
        match u64::from_ne_bytes(*mask) {
            0 => {}
            u64::MAX if color[3] == 255 => *dst = [source; 8],
            _ => {
                for (d, &c) in dst.iter_mut().zip(mask) {
                    *d = blend(*d, source, dim(c, color[3]));
                }
            }
        }
    }
    for (d, &c) in rest.iter_mut().zip(tail) {
        *d = blend(*d, source, dim(c, color[3]));
    }
}
fn colors(dst: &mut [u32], pixels: &[Rgba], opacity: u8) {
    let (chunks, rest) = dst.as_chunks_mut::<8>();
    let (sources, tail) = pixels.as_chunks::<8>();
    for (dst, source) in chunks.iter_mut().zip(sources) {
        let all = source.iter().fold(opacity, |all, p| all & p[3]);
        if all == 255 {
            for (d, &p) in dst.iter_mut().zip(source) {
                *d = pack(p);
            }
        } else if source.iter().any(|p| p[3] > 0) {
            for (d, &p) in dst.iter_mut().zip(source) {
                *d = blend(*d, pack(p), dim(p[3], opacity));
            }
        }
    }
    for (d, &p) in rest.iter_mut().zip(tail) {
        *d = blend(*d, pack(p), dim(p[3], opacity));
    }
}

/// First pixel whose center is not before `v`, as in `Rect::contains`.
fn edge(v: f32) -> usize {
    (v - 0.5).ceil() as usize
}
impl Item {
    /// Blend one row from pixel `left` on into `dst`.
    fn row(&self, dst: &mut [u32], left: usize, y: usize) {
        let r = self.rect;
        let py = y as f32 + 0.5;
        if let Some(image) = &self.image {
            let width = image.width as usize;
            let x = (left as f32 + 0.5 - r.x) as usize;
            let y = (py - r.y) as usize;
            if x >= width || y >= image.height as usize {
                return;
            }
            let part = y * width + x..y * width + width.min(x + dst.len());
            match &image.data {
                Data::Mask(v) => mask(dst, &v[part], self.color),
                Data::Color(v) => colors(dst, &v[part], self.color[3]),
            }
            return;
        }
        // Away from the corners and the vertical edges coverage is complete.
        let distance = (py - r.y).min(r.y + r.h - py);
        let flat = distance >= self.radius;
        let pad = if flat { 0.5 } else { self.radius.max(0.5) };
        let (mut start, mut end) = (0, 0);
        if flat || distance >= 0.5 {
            let at = |x: f32| edge(x).saturating_sub(left).min(dst.len());
            start = at(r.x + pad);
            end = at(r.x + r.w - pad).max(start);
        }
        let source = pack(self.color);
        let (before, rest) = dst.split_at_mut(start);
        let (inside, after) = rest.split_at_mut(end - start);
        solid(inside, source, self.color[3] as u32);
        let soft = |dst: &mut [u32], from: usize| {
            for (i, d) in dst.iter_mut().enumerate() {
                let px = (from + i) as f32 + 0.5;
                let alpha = self.color[3] as f32 * self.coverage(px, py);
                *d = blend(*d, source, alpha.round() as u32);
            }
        };
        soft(before, left);
        soft(after, left + end);
    }
    fn coverage(&self, px: f32, py: f32) -> f32 {
        let (r, rad) = (self.rect, self.radius);
        let dx = ((px - r.x - 0.5 * r.w).abs() - 0.5 * r.w + rad).max(0.);
        let dy = ((py - r.y - 0.5 * r.h).abs() - 0.5 * r.h + rad).max(0.);
        if dx == 0. && dy == 0. {
            1.
        } else {
            (rad + 0.5 - (dx * dx + dy * dy).sqrt()).clamp(0., 1.)
        }
    }
}

impl Scene {
    /// Repaint an arbitrary dirty region of an existing 0x00RRGGBB buffer.
    pub fn paint(&self, pixels: &mut [u32], damage: Rect) -> Result<(), &'static str> {
        if self.width as u64 * self.height as u64 != pixels.len() as u64 {
            return Err("framebuffer size mismatch");
        }
        let Some(d) = self.bounds().intersect(damage) else {
            return Ok(());
        };
        let stride = self.width as usize;
        let x0 = d.x.floor() as usize;
        let x1 = ((d.x + d.w).ceil() as usize).min(stride);
        let y0 = d.y.floor() as usize;
        let y1 = ((d.y + d.h).ceil() as usize).min(self.height as usize);
        let region = Rect::new(x0 as f32, y0 as f32, (x1 - x0) as f32, (y1 - y0) as f32);
        for row in y0..y1 {
            pixels[row * stride + x0..row * stride + x1].fill(pack(self.clear));
        }
        for item in &self.items {
            let Some(c) = item.clip.intersect(region) else {
                continue;
            };
            let left = edge(c.x).max(x0);
            let right = edge(c.x + c.w).min(x1);
            if left >= right {
                continue;
            }
            for y in edge(c.y).max(y0)..edge(c.y + c.h).min(y1) {
                item.row(&mut pixels[y * stride + left..y * stride + right], left, y);
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The formula that rows have to reproduce, one pixel at a time.
    fn reference(scene: &Scene) -> Vec<u32> {
        let stride = scene.width as usize;
        let mut pixels = vec![pack(scene.clear); stride * scene.height as usize];
        for (i, dst) in pixels.iter_mut().enumerate() {
            let (px, py) = ((i % stride) as f32 + 0.5, (i / stride) as f32 + 0.5);
            for item in scene.items.iter().filter(|i| i.clip.contains(px, py)) {
                let ([r, g, b, _], alpha) = item.shade(px, py);
                let mix = |channel: u8, shift: u32| {
                    (channel as u32 * alpha + (*dst >> shift & 255) * (255 - alpha) + 127) / 255
                };
                *dst = mix(r, 16) << 16 | mix(g, 8) << 8 | mix(b, 0);
            }
        }
        pixels
    }
    impl Item {
        fn shade(&self, px: f32, py: f32) -> (Rgba, u32) {
            let Some(image) = &self.image else {
                let alpha = self.color[3] as f32 * self.coverage(px, py);
                return (self.color, alpha.round() as u32);
            };
            let (x, y) = ((px - self.rect.x) as usize, (py - self.rect.y) as usize);
            let i = y * image.width as usize + x;
            let (color, coverage) = match &image.data {
                Data::Color(v) => (v[i], self.color[3]),
                Data::Mask(v) => (self.color, v[i]),
            };
            (color, (color[3] as u32 * coverage as u32 + 127) / 255)
        }
    }
    struct Random(u32);
    impl Random {
        fn next(&mut self) -> u32 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 17;
            self.0 ^= self.0 << 5;
            self.0
        }
        fn within(&mut self, a: f32, b: f32) -> f32 {
            a + (self.next() % 4096) as f32 / 4096. * (b - a)
        }
        /// Fully transparent and opaque values are as frequent as in practice.
        fn alpha(&mut self) -> u8 {
            match self.next() % 4 {
                0 => 0,
                1 => 255,
                _ => self.next() as u8,
            }
        }
        fn color(&mut self) -> Rgba {
            let [r, g, b, _] = self.next().to_ne_bytes();
            [r, g, b, self.alpha()]
        }
        fn rect(&mut self) -> Rect {
            let (x, y) = (self.within(-20., 90.), self.within(-20., 50.));
            Rect::new(x, y, self.within(0.1, 80.), self.within(0.1, 50.))
        }
    }

    #[test]
    fn blending_is_exact_for_all_values() {
        for alpha in 0..=255 {
            for (a, b) in (0..=255).flat_map(|a| (0..=255).map(move |b| (a, b))) {
                let exact = (a * alpha + b * (255 - alpha) + 127) / 255;
                assert_eq!(blend(b * 0x010101, a * 0x010101, alpha), exact * 0x010101);
            }
        }
    }
    #[test]
    fn rows_match_the_reference_bit_for_bit() {
        let mut random = Random(5);
        for round in 0..400 {
            let mut scene = Scene::new(97, 61, random.next());
            for _ in 0..8 {
                let (rect, clip) = (random.rect(), random.rect());
                let color = random.color();
                let (w, h) = (1 + random.next() % 70, 1 + random.next() % 40);
                match random.next() % 3 {
                    0 => scene.fill_clipped(rect, random.within(0., 30.), color, clip),
                    1 => {
                        // Runs, as in glyphs and icons.
                        let mut pixels = Vec::new();
                        while pixels.len() < (w * h) as usize {
                            let color = random.color();
                            pixels.extend(vec![color; 1 + random.next() as usize % 20]);
                        }
                        pixels.truncate((w * h) as usize);
                        let image = Image::new(w, h, pixels).unwrap().tinted(color);
                        scene.blit(rect.x, rect.y, Arc::new(image), clip);
                    }
                    _ => {
                        let mut mask = Vec::new();
                        while mask.len() < (w * h) as usize {
                            let alpha = random.alpha();
                            mask.extend(vec![alpha; 1 + random.next() as usize % 20]);
                        }
                        mask.truncate((w * h) as usize);
                        let image = Image::mask(w, h, mask, color).unwrap();
                        scene.blit(rect.x, rect.y, Arc::new(image), clip);
                    }
                }
            }
            let expected = reference(&scene);
            let mut pixels = vec![0; expected.len()];
            scene.paint(&mut pixels, scene.bounds()).unwrap();
            assert_eq!(pixels, expected, "round {round}");
            // Repainting a part changes nothing.
            scene.paint(&mut pixels, random.rect()).unwrap();
            assert_eq!(pixels, expected, "damage in round {round}");
        }
    }
}
