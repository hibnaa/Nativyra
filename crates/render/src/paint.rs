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

#[inline(never)]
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
// Alone, the compiler knows that the slices do not overlap and vectorizes the
// loop. Inlined into its caller it sometimes did not, which doubled the time.
#[inline(never)]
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
#[inline(never)]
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
/// Share of a pixel covered by a rounded rectangle at the origin. The mask is
/// complete half a pixel inside the edge.
fn coverage(px: f32, py: f32, w: f32, h: f32, radius: f32) -> f32 {
    let dx = ((px - 0.5 * w).abs() - 0.5 * w + radius).max(0.);
    let dy = ((py - 0.5 * h).abs() - 0.5 * h + radius).max(0.);
    if dx == 0. && dy == 0. {
        1.
    } else {
        (radius + 0.5 - (dx * dx + dy * dy).sqrt()).clamp(0., 1.)
    }
}
/// Pixels `left..left + len` of a row where that coverage is complete, as
/// offsets from `left`.
fn complete(r: Rect, radius: f32, py: f32, left: usize, len: usize) -> (usize, usize) {
    let distance = (py - r.y).min(r.y + r.h - py);
    let flat = distance >= radius;
    let pad = if flat { 0.5 } else { radius.max(0.5) };
    if !flat && distance < 0.5 {
        return (0, 0);
    }
    middle(r, pad, left, len)
}
/// Pixels that are at least `pad` away from the left and right edge.
fn middle(r: Rect, pad: f32, left: usize, len: usize) -> (usize, usize) {
    let at = |x: f32| edge(x).saturating_sub(left).min(len);
    let start = at(r.x + pad);
    (start, at(r.x + r.w - pad).max(start))
}
/// Overlap of a pixel at distance `d` with a strip around zero.
fn strip(d: f32, half: f32) -> f32 {
    ((d + 0.5).min(half) - (d - 0.5).max(-half)).max(0.)
}
fn mix(from: Rgba, to: Rgba, t: f32) -> [f32; 4] {
    std::array::from_fn(|i| from[i] as f32 + (to[i] as f32 - from[i] as f32) * t)
}

impl Item {
    /// Blend one row from pixel `left` on into `dst`.
    fn row(&self, dst: &mut [u32], left: usize, y: usize) {
        let r = self.rect;
        let py = y as f32 + 0.5;
        // A run of one color, and pixels in the middle that stay untouched.
        let (mut run, mut hole) = ((0, 0), (0, 0));
        let (mut from, mut to) = (0, dst.len());
        match self.shape {
            Shape::Blit => return self.blit(dst, left, py),
            Shape::Fill | Shape::Gradient(_, true) => {
                run = complete(r, self.radius, py, left, dst.len());
            }
            Shape::Border(width) => {
                let inner = r.inset(width);
                if py > inner.y && py < inner.y + inner.h {
                    let radius = (self.radius - width).max(0.);
                    hole = complete(inner, radius, py, left, dst.len());
                }
            }
            Shape::Shadow(_) => {
                // Closer to the top or bottom than to the sides, or beyond.
                let distance = (py - r.y).min(r.y + r.h - py);
                run = middle(r, distance.max(self.radius), left, dst.len());
            }
            Shape::Line(width) => {
                let length = r.w.hypot(r.h);
                if r.h.abs() > length * 0.01 {
                    let x = r.x + (py - r.y) * r.w / r.h;
                    let reach = (width * 0.5 + 0.5) * length / r.h.abs() + 1.;
                    from = edge(x - reach).saturating_sub(left).min(to);
                    to = edge(x + reach).saturating_sub(left).clamp(from, to);
                }
            }
            Shape::Gradient(_, false) | Shape::Image => {}
        }
        let px = |i: usize| (left + i) as f32 + 0.5;
        let soft = |dst: &mut [u32], range: std::ops::Range<usize>| {
            for (d, i) in dst[range.clone()].iter_mut().zip(range) {
                let (color, alpha) = self.shade(px(i), py);
                *d = blend(*d, pack(color), alpha.round() as u32);
            }
        };
        if run.1 > run.0 {
            let (color, alpha) = self.shade(px(run.0), py);
            solid(&mut dst[run.0..run.1], pack(color), alpha.round() as u32);
            hole = run;
        }
        if hole.1 > hole.0 {
            soft(dst, from..hole.0);
            soft(dst, hole.1..to);
        } else {
            soft(dst, from..to);
        }
    }
    fn blit(&self, dst: &mut [u32], left: usize, py: f32) {
        let Some(image) = &self.image else { return };
        let width = image.width as usize;
        let x = (left as f32 + 0.5 - self.rect.x) as usize;
        let y = (py - self.rect.y) as usize;
        if x >= width || y >= image.height as usize {
            return;
        }
        let part = y * width + x..y * width + width.min(x + dst.len());
        match &image.data {
            Data::Mask(v) => mask(dst, &v[part], self.color),
            Data::Color(v) => colors(dst, &v[part], self.color[3]),
        }
    }
    /// Color and alpha from 0 to 255 of a pixel inside the clip.
    fn shade(&self, px: f32, py: f32) -> (Rgba, f32) {
        let r = self.rect;
        let (x, y) = (px - r.x, py - r.y);
        let round = || coverage(x, y, r.w, r.h, self.radius);
        let mut color = self.color;
        let mut alpha = color[3] as f32;
        let share = match self.shape {
            Shape::Fill => round(),
            Shape::Border(width) => {
                let size = 2. * width;
                let radius = (self.radius - width).max(0.);
                let inner = coverage(x - width, y - width, r.w - size, r.h - size, radius);
                round() * (1. - inner)
            }
            Shape::Gradient(to, vertical) => {
                let t = if vertical { y / r.h } else { x / r.w };
                let c = mix(color, to, t.clamp(0., 1.));
                color = c.map(|v| v.round() as u8);
                alpha = c[3];
                round()
            }
            Shape::Shadow(blur) => {
                let dx = (x - 0.5 * r.w).abs() - 0.5 * r.w + self.radius;
                let dy = (y - 0.5 * r.h).abs() - 0.5 * r.h + self.radius;
                let (ox, oy) = (dx.max(0.), dy.max(0.));
                let outside = (ox * ox + oy * oy).sqrt();
                let distance = dx.max(dy).min(0.) + outside - self.radius;
                let t = ((distance + blur) / (2. * blur)).clamp(0., 1.);
                1. - t * t * (3. - 2. * t)
            }
            Shape::Line(width) => {
                let length = (r.w * r.w + r.h * r.h).sqrt();
                let (ux, uy) = (r.w / length, r.h / length);
                let along = x * ux + y * uy - 0.5 * length;
                strip(x * uy - y * ux, 0.5 * width) * strip(along, 0.5 * length)
            }
            Shape::Blit | Shape::Image => {
                let Some(image) = &self.image else {
                    return (color, 0.);
                };
                let sample = image.sample(
                    x * (image.width as f32 / r.w) - 0.5,
                    y * (image.height as f32 / r.h) - 0.5,
                );
                if let Data::Color(_) = image.data {
                    color = sample.map(|v| v.round() as u8);
                }
                sample[3] / 255. * round()
            }
        };
        (color, alpha * share)
    }
}
impl Pixels {
    /// Bilinear filtering between pixel centers at whole numbers. Colors are
    /// weighted by alpha, so transparent pixels do not bleed into others.
    fn sample(&self, x: f32, y: f32) -> [f32; 4] {
        let (left, top) = (x.floor(), y.floor());
        let (fx, fy) = (x - left, y - top);
        let mut sum = [0.; 4];
        for (dx, dy, weight) in [
            (0., 0., (1. - fx) * (1. - fy)),
            (1., 0., fx * (1. - fy)),
            (0., 1., (1. - fx) * fy),
            (1., 1., fx * fy),
        ] {
            let ix = ((left + dx).max(0.) as usize).min(self.width as usize - 1);
            let iy = ((top + dy).max(0.) as usize).min(self.height as usize - 1);
            let i = iy * self.width as usize + ix;
            let [r, g, b, a] = match &self.data {
                Data::Color(v) => v[i],
                Data::Mask(v) => [0, 0, 0, v[i]],
            };
            let weight = weight * a as f32;
            for (sum, v) in sum.iter_mut().zip([r, g, b]) {
                *sum += weight * v as f32;
            }
            sum[3] += weight;
        }
        if sum[3] > 0. {
            for i in 0..3 {
                sum[i] /= sum[3];
            }
        }
        sum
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
                let ([r, g, b, _], alpha) = match item.shape {
                    Shape::Blit => texel(item, px, py),
                    _ => {
                        let (color, alpha) = item.shade(px, py);
                        (color, alpha.round() as u32)
                    }
                };
                let mix = |channel: u8, shift: u32| {
                    (channel as u32 * alpha + (*dst >> shift & 255) * (255 - alpha) + 127) / 255
                };
                *dst = mix(r, 16) << 16 | mix(g, 8) << 8 | mix(b, 0);
            }
        }
        pixels
    }
    fn texel(item: &Item, px: f32, py: f32) -> (Rgba, u32) {
        let image = item.image.as_ref().unwrap();
        let (x, y) = ((px - item.rect.x) as usize, (py - item.rect.y) as usize);
        let i = y * image.width as usize + x;
        let (color, coverage) = match &image.data {
            Data::Color(v) => (v[i], item.color[3]),
            Data::Mask(v) => (item.color, v[i]),
        };
        (color, (color[3] as u32 * coverage as u32 + 127) / 255)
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
    fn draw(add: impl Fn(&mut Scene, Rect)) -> Vec<u32> {
        let mut scene = Scene::new(16, 16, 0);
        let clip = scene.bounds();
        add(&mut scene, clip);
        let mut pixels = vec![0; 256];
        scene.paint(&mut pixels, clip).unwrap();
        pixels.iter().map(|p| p & 255).collect()
    }
    #[test]
    fn primitives_have_the_expected_shape() {
        let white = rgb(0xffffff);
        let r = Rect::new(2., 2., 12., 12.);
        let p = draw(|s, c| s.border(r, 0., 2., white, c));
        for (i, v) in p.iter().enumerate() {
            let near = |v: usize| (2..14).contains(&v);
            let deep = |v: usize| (4..12).contains(&v);
            let (x, y) = (i % 16, i / 16);
            let on = near(x) && near(y) && !(deep(x) && deep(y));
            assert_eq!(*v, if on { 255 } else { 0 }, "{x},{y}");
        }
        // A border as wide as the box fills it.
        assert_eq!(
            draw(|s, c| s.border(r, 3., 6., white, c)),
            draw(|s, c| s.fill_clipped(r, 3., white, c))
        );
        let p = draw(|s, c| s.gradient(s.bounds(), 0., rgb(0), white, false, c));
        assert!((0..15).all(|x| p[x] < p[x + 1] && p[x] == p[x + 240]));
        assert_eq!((p[0], p[15]), (8, 247));
        let p = draw(|s, c| s.shadow(Rect::new(5., 5., 6., 6.), 0., 3., white, c));
        assert!((2..7).all(|x| p[8 * 16 + x] < p[8 * 16 + x + 1]));
        assert!(
            p[8 * 16 + 1] == 0 && (100..156).contains(&(p[8 * 16 + 4] + p[8 * 16 + 5]).div_ceil(2))
        );
        // Aligned lines are sharp and slanted ones keep their area.
        let p = draw(|s, c| s.line((2., 5.), (12., 5.), 2., white, c));
        let on = |i: usize| (4..6).contains(&(i / 16)) && (2..12).contains(&(i % 16));
        assert!(
            p.iter()
                .enumerate()
                .all(|(i, v)| *v == if on(i) { 255 } else { 0 })
        );
        let p = draw(|s, c| s.line((3., 3.), (12., 10.), 1.5, white, c));
        let area = p.iter().sum::<u32>() as f32 / 255.;
        assert!((area - 1.5 * 130f32.sqrt()).abs() < 0.6, "{area}");
        // Nothing to draw.
        for width in [0., -1., f32::NAN] {
            assert_eq!(
                draw(|s, c| s.line((1., 1.), (9., 9.), width, white, c)),
                [0; 256]
            );
            assert_eq!(draw(|s, c| s.border(r, 2., width, white, c)), [0; 256]);
        }
    }
    #[test]
    fn images_scale_without_bleeding() {
        let two = |a, b| Arc::new(Image::new(2, 1, vec![a, b]).unwrap());
        let image = two(rgb(0), rgb(0xffffff));
        let p = draw(|s, c| s.image(s.bounds(), image.clone(), 0., 1., c));
        assert_eq!((p[0], p[3], p[12], p[15]), (0, 0, 255, 255));
        assert!((3..12).all(|x| p[x] < p[x + 1]));
        // Half the opacity, and only the corners are cut.
        let half = draw(|s, c| s.image(s.bounds(), image.clone(), 6., 0.5, c));
        assert_eq!((half[15], half[8 * 16 + 15]), (0, 128));
        // A transparent neighbor does not darken an opaque color.
        let image = two(rgb(0xffffff), [0, 0, 0, 0]);
        let mut scene = Scene::new(16, 16, 0xffffff);
        scene.image(scene.bounds(), image, 0., 1., scene.bounds());
        let mut pixels = vec![0; 256];
        scene.paint(&mut pixels, scene.bounds()).unwrap();
        assert!(pixels.iter().all(|&p| p == 0xffffff));
        // Original size needs no filter.
        let mut scene = Scene::new(4, 4, 0);
        let image = Arc::new(Image::mask(2, 2, vec![1, 2, 3, 4], rgb(9)).unwrap());
        scene.image(Rect::new(1., 1., 2., 2.), image, 0., 1., scene.bounds());
        assert_eq!(scene.items[0].shape, Shape::Blit);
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
                match random.next() % 8 {
                    0 => scene.fill_clipped(rect, random.within(0., 30.), color, clip),
                    3 => {
                        let width = random.within(0., 9.);
                        scene.border(rect, random.within(0., 30.), width, color, clip);
                    }
                    4 => {
                        let (to, down) = (random.color(), random.next().is_multiple_of(2));
                        scene.gradient(rect, random.within(0., 30.), color, to, down, clip);
                    }
                    5 => {
                        let blur = random.within(0., 20.);
                        scene.shadow(rect, random.within(0., 30.), blur, color, clip);
                    }
                    6 => {
                        let to = random.rect();
                        let width = random.within(0.1, 9.);
                        scene.line((rect.x, rect.y), (to.x, to.y), width, color, clip);
                    }
                    7 => {
                        let pixels = (0..w * h).map(|_| random.color()).collect();
                        let image = Arc::new(Image::new(w, h, pixels).unwrap());
                        scene.image(rect, image, random.within(0., 30.), 0.7, clip);
                    }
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
