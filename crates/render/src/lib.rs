//! Ordered physical-pixel display list with a software reference renderer.
use nativyra_core::Rect;
use std::sync::Arc;

#[cfg(feature = "text")]
mod cache;
#[cfg(feature = "text")]
mod text;
#[cfg(feature = "text")]
pub use text::*;

pub type Rgba = [u8; 4];
pub const fn rgb(hex: u32) -> Rgba {
    [(hex >> 16) as u8, (hex >> 8) as u8, hex as u8, 255]
}

#[derive(Debug)]
struct Pixels {
    width: u32,
    height: u32,
    data: Data,
}
#[derive(Debug)]
enum Data {
    Color(Vec<Rgba>),
    /// Opacity only. The color comes from the image that shows it.
    Mask(Vec<u8>),
}
impl Pixels {
    fn new(width: u32, height: u32, data: Data) -> Option<Self> {
        let len = match &data {
            Data::Color(v) => v.len(),
            Data::Mask(v) => v.len(),
        };
        (width > 0 && height > 0 && width as u64 * height as u64 == len as u64).then_some(Self {
            width,
            height,
            data,
        })
    }
    #[cfg(feature = "text")]
    fn bytes(&self) -> usize {
        match &self.data {
            Data::Color(v) => v.len() * 4,
            Data::Mask(v) => v.len(),
        }
    }
}

/// Straight-alpha colors, or 8-bit coverage that is drawn in a single color.
/// Clones and differently tinted copies share their pixels in main memory and
/// on the GPU.
#[derive(Clone, Debug)]
pub struct Image {
    pixels: Arc<Pixels>,
    tint: Rgba,
}
impl Image {
    pub fn new(width: u32, height: u32, pixels: Vec<Rgba>) -> Option<Self> {
        Some(Self {
            pixels: Arc::new(Pixels::new(width, height, Data::Color(pixels))?),
            tint: [255; 4],
        })
    }
    /// One byte of coverage per pixel, for glyphs and single-color icons.
    pub fn mask(width: u32, height: u32, coverage: Vec<u8>, color: Rgba) -> Option<Self> {
        Some(Self {
            pixels: Arc::new(Pixels::new(width, height, Data::Mask(coverage))?),
            tint: color,
        })
    }
    /// The same pixels in another color. Images with their own colors only
    /// follow its alpha.
    pub fn tinted(&self, color: Rgba) -> Self {
        Self {
            pixels: self.pixels.clone(),
            tint: color,
        }
    }
    pub fn size(&self) -> (u32, u32) {
        (self.pixels.width, self.pixels.height)
    }
    /// Colors as drawn.
    #[cfg(all(test, feature = "text"))]
    fn rgba(&self) -> Vec<Rgba> {
        let [r, g, b, a] = self.tint;
        let dim = |v: u8| ((v as u32 * a as u32 + 127) / 255) as u8;
        match &self.pixels.data {
            Data::Color(v) => v.iter().map(|&[r, g, b, a]| [r, g, b, dim(a)]).collect(),
            Data::Mask(v) => v.iter().map(|&c| [r, g, b, dim(c)]).collect(),
        }
    }
}

struct Item {
    rect: Rect,
    clip: Rect,
    radius: f32,
    color: Rgba,
    image: Option<Arc<Pixels>>,
}
impl Item {
    /// The part of the image inside the clip: x0, y0, x1 and y1 in its pixels.
    #[cfg(feature = "gpu")]
    fn visible(&self) -> [f32; 4] {
        let (x, y) = (self.clip.x - self.rect.x, self.clip.y - self.rect.y);
        [x, y, x + self.clip.w, y + self.clip.h]
    }
}
pub struct Scene {
    width: u32,
    height: u32,
    clear: Rgba,
    items: Vec<Item>,
}
impl Scene {
    /// Clear color is opaque. Subsequent colors use straight alpha.
    pub fn new(width: u32, height: u32, background: u32) -> Self {
        Self {
            width,
            height,
            clear: rgb(background),
            items: Vec::new(),
        }
    }
    pub fn size(&self) -> (u32, u32) {
        (self.width, self.height)
    }
    pub fn bounds(&self) -> Rect {
        Rect::new(0., 0., self.width as f32, self.height as f32)
    }
    pub fn fill(&mut self, rect: Rect, radius: f32, color: Rgba) {
        self.fill_clipped(rect, radius, color, self.bounds())
    }
    pub fn fill_clipped(&mut self, rect: Rect, radius: f32, color: Rgba, clip: Rect) {
        if let Some(clip) = self
            .bounds()
            .intersect(clip)
            .and_then(|r| r.intersect(rect))
        {
            self.items.push(Item {
                rect,
                clip,
                radius: radius.max(0.).min(rect.w.min(rect.h) * 0.5),
                color,
                image: None,
            });
        }
    }
    pub fn blit(&mut self, x: f32, y: f32, image: Arc<Image>, clip: Rect) {
        let (w, h) = image.size();
        let rect = Rect::new(x.round(), y.round(), w as f32, h as f32);
        if let Some(clip) = self
            .bounds()
            .intersect(clip)
            .and_then(|r| r.intersect(rect))
        {
            self.items.push(Item {
                rect,
                clip,
                radius: 0.,
                color: image.tint,
                image: Some(image.pixels.clone()),
            });
        }
    }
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
        let [r, g, b, _] = self.clear;
        for row in y0..y1 {
            pixels[row * stride + x0..row * stride + x1].fill(u32::from_be_bytes([0, r, g, b]));
        }
        for item in &self.items {
            let Some(c) = item.clip.intersect(region) else {
                continue;
            };
            let r = item.rect;
            // Pixel centers use the same half-open rule as Rect::contains.
            let edge = |v: f32| (v - 0.5).ceil() as usize;
            let left = edge(c.x).max(x0);
            let right = edge(c.x + c.w).min(x1);
            if left >= right {
                continue;
            }
            let opaque = item.image.is_none() && item.color[3] == 255;
            let [red, green, blue, _] = item.color;
            let packed = u32::from_be_bytes([0, red, green, blue]);
            for y in edge(c.y).max(y0)..edge(c.y + c.h).min(y1) {
                // The interior of an opaque rounded rectangle needs neither
                // destination reads nor coverage calculations.
                let py = y as f32 + 0.5;
                let edge_distance = (py - r.y).min(r.y + r.h - py);
                let flat = edge_distance >= item.radius;
                let pad = if flat { 0.5 } else { item.radius.max(0.5) };
                let start = edge(r.x + pad).clamp(left, right);
                let end = edge(r.x + r.w - pad).clamp(left, right);
                let (before, after) = if opaque && (flat || edge_distance >= 0.5) && end > start {
                    pixels[y * stride + start..y * stride + end].fill(packed);
                    (start, end)
                } else {
                    (right, right)
                };
                for x in (left..before).chain(after..right) {
                    let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                    let (color, coverage) = if let Some(image) = &item.image {
                        let ix = (px - r.x) as usize;
                        let iy = (py - r.y) as usize;
                        if ix >= image.width as usize || iy >= image.height as usize {
                            continue;
                        }
                        let i = iy * image.width as usize + ix;
                        let ([r, g, b, a], tint) = match &image.data {
                            Data::Color(v) => (v[i], item.color[3]),
                            Data::Mask(v) => (item.color, v[i]),
                        };
                        let alpha = (a as u32 * tint as u32 + 127) / 255;
                        ([r, g, b, alpha as u8], 1.)
                    } else {
                        let rad = item.radius;
                        let dx = ((px - r.x - 0.5 * r.w).abs() - 0.5 * r.w + rad).max(0.);
                        let dy = ((py - r.y - 0.5 * r.h).abs() - 0.5 * r.h + rad).max(0.);
                        let coverage = if dx == 0. && dy == 0. {
                            1.
                        } else {
                            (rad + 0.5 - (dx * dx + dy * dy).sqrt()).clamp(0., 1.)
                        };
                        (item.color, coverage)
                    };
                    let dst = &mut pixels[y * stride + x];
                    let [red, green, blue, a] = color;
                    let alpha = (a as f32 * coverage).round() as u32;
                    let mix = |channel: u8, shift: u32| {
                        (channel as u32 * alpha + ((*dst >> shift) & 255) * (255 - alpha) + 127)
                            / 255
                    };
                    *dst = (mix(red, 16) << 16) | (mix(green, 8) << 8) | mix(blue, 0);
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn opaque_spans_match_reference_coverage() {
        for radius in [0., 0.25, 1., 3.5, 20.] {
            let mut scene = Scene::new(24, 16, 0);
            let rect = Rect::new(-1.25, 1.4, 22.5, 12.75);
            let clip = Rect::new(0.5, 0.5, 20., 14.);
            scene.fill_clipped(rect, radius, rgb(0xffffff), clip);
            let mut pixels = [0; 384];
            scene.paint(&mut pixels, scene.bounds()).unwrap();
            let rad = radius.min(rect.h / 2.);
            for (i, pixel) in pixels.into_iter().enumerate() {
                let x = (i % 24) as f32 + 0.5;
                let y = (i / 24) as f32 + 0.5;
                let dx = (x - rect.x).min(rect.x + rect.w - x);
                let dy = (y - rect.y).min(rect.y + rect.h - y);
                let dist = (rad - dx).max(0.).hypot((rad - dy).max(0.));
                let coverage = if !rect.contains(x, y) || !clip.contains(x, y) {
                    0.
                } else if dist == 0. {
                    1.
                } else {
                    (rad + 0.5 - dist).clamp(0., 1.)
                };
                assert!(
                    (pixel & 255).abs_diff((255. * coverage).round() as u32) <= 1,
                    "{x},{y} r={radius}"
                );
            }
        }
    }
    #[test]
    fn compositing_and_damage() {
        let mut s = Scene::new(4, 2, 0x0000ff);
        s.fill(Rect::new(-1., 0., 4., 2.), 0., [255, 0, 0, 128]);
        s.fill_clipped(s.bounds(), 0., rgb(0xffffff), Rect::new(1., 1., 1., 1.));
        let mut buf = [0; 8];
        s.paint(&mut buf, Rect::new(1., 0., 3., 2.)).unwrap();
        assert_eq!(
            buf,
            [0, 0x80007f, 0x80007f, 255, 0, 0xffffff, 0x80007f, 255]
        );
        assert!(s.paint(&mut buf[..7], s.bounds()).is_err());
    }
    #[test]
    fn rounded_corners_and_blit() {
        let mut s = Scene::new(8, 8, 0);
        s.fill(s.bounds(), 4., rgb(0xffffff));
        s.blit(
            -1.,
            0.,
            Arc::new(Image::new(2, 1, vec![rgb(5), rgb(9)]).unwrap()),
            s.bounds(),
        );
        let mut buf = [0; 64];
        s.paint(&mut buf, s.bounds()).unwrap();
        assert_eq!((buf[0], buf[7], buf[36]), (9, 0, 0xffffff));
        assert!(buf[2] > 0 && buf[2] < 0xffffff);
    }
}

#[cfg(feature = "gpu")]
pub mod gpu;
