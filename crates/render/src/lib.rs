//! Ordered physical-pixel display list with a software reference renderer.
use nativyra_core::Rect;
use std::{borrow::Borrow, sync::Arc};

mod cache;
#[cfg(feature = "images")]
mod codec;
#[cfg(feature = "images")]
pub use codec::PictureError;
mod paint;
mod polygon;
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
    #[cfg(any(feature = "images", all(test, feature = "text")))]
    fn rgba(&self) -> Vec<Rgba> {
        let [r, g, b, a] = self.tint;
        let dim = |v: u8| ((v as u32 * a as u32 + 127) / 255) as u8;
        match &self.pixels.data {
            Data::Color(v) => v.iter().map(|&[r, g, b, a]| [r, g, b, dim(a)]).collect(),
            Data::Mask(v) => v.iter().map(|&c| [r, g, b, dim(c)]).collect(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Shape {
    Fill,
    /// Line width.
    Border(f32),
    /// Final color, and whether it is at the bottom instead of the right.
    Gradient(Rgba, bool),
    /// Distance from the edge over which the shadow fades, on both sides.
    Shadow(f32),
    /// Line width. The rectangle holds the start and the way to the end.
    Line(f32),
    /// Image pixels are scene pixels.
    Blit,
    /// Scaled with bilinear filtering.
    Image,
}
struct Item {
    rect: Rect,
    clip: Rect,
    shape: Shape,
    radius: f32,
    color: Rgba,
    image: Option<Arc<Pixels>>,
}
#[cfg(feature = "hardware")]
impl Item {
    /// The part of an image inside the clip: x0, y0, x1 and y1 in its pixels.
    fn visible(&self, image: &Pixels) -> [f32; 4] {
        let r = self.rect;
        let (sx, sy) = (image.width as f32 / r.w, image.height as f32 / r.h);
        let (x, y) = ((self.clip.x - r.x) * sx, (self.clip.y - r.y) * sy);
        [x, y, x + self.clip.w * sx, y + self.clip.h * sy]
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
    /// Number of shapes and images that something is visible of.
    pub fn shapes(&self) -> usize {
        self.items.len()
    }
    /// Make room for this many further shapes at once.
    pub fn reserve(&mut self, shapes: usize) {
        self.items.reserve(shapes)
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
        self.push(rect, rect, clip, Shape::Fill, radius, color, None);
    }
    /// Draw an image at its own size, with the position rounded to pixels.
    pub fn blit(&mut self, x: f32, y: f32, image: impl Borrow<Image>, clip: Rect) {
        let image = image.borrow();
        let (w, h) = image.size();
        let rect = Rect::new(x.round(), y.round(), w as f32, h as f32);
        let pixels = Some(image.pixels.clone());
        self.push(rect, rect, clip, Shape::Blit, 0., image.tint, pixels);
    }
    /// Scale an image to `rect` with rounded corners. `opacity` is 0 to 1.
    ///
    /// Filtering is bilinear. Provide a smaller version of images that are
    /// shown at less than half their size.
    pub fn image(&mut self, rect: Rect, image: Arc<Image>, radius: f32, opacity: f32, clip: Rect) {
        let mut color = image.tint;
        color[3] = (color[3] as f32 * opacity.clamp(0., 1.)).round() as u8;
        let (w, h) = image.size();
        let exact = Rect::new(rect.x.round(), rect.y.round(), w as f32, h as f32);
        let shape = if rect == exact && radius <= 0. {
            Shape::Blit
        } else {
            Shape::Image
        };
        let pixels = Some(image.pixels.clone());
        self.push(rect, rect, clip, shape, radius, color, pixels);
    }
    /// An outline of the given width along the inside of `rect`.
    pub fn border(&mut self, rect: Rect, radius: f32, width: f32, color: Rgba, clip: Rect) {
        if width > 0. {
            let shape = if width * 2. < rect.w.min(rect.h) {
                Shape::Border(width)
            } else {
                Shape::Fill
            };
            self.push(rect, rect, clip, shape, radius, color, None);
        }
    }
    /// A linear gradient from left to right, or from top to bottom if
    /// `vertical`. Colors and alpha are interpolated separately, so fade out
    /// to the same color with alpha 0.
    pub fn gradient(
        &mut self,
        rect: Rect,
        radius: f32,
        from: Rgba,
        to: Rgba,
        vertical: bool,
        clip: Rect,
    ) {
        let shape = Shape::Gradient(to, vertical);
        self.push(rect, rect, clip, shape, radius, from, None);
    }
    /// A soft shadow of a rounded rectangle. It fades out from `blur` pixels
    /// inside the edge to `blur` pixels outside of it. Move `rect` to offset
    /// the shadow, and draw the element itself afterwards.
    pub fn shadow(&mut self, rect: Rect, radius: f32, blur: f32, color: Rgba, clip: Rect) {
        if !(blur > 0. && rect.valid()) {
            return self.fill_clipped(rect, radius, color, clip);
        }
        let area = Rect::new(
            rect.x - blur,
            rect.y - blur,
            rect.w + 2. * blur,
            rect.h + 2. * blur,
        );
        // Blurring rounds the corners as well.
        let radius = radius.max(blur);
        self.push(rect, area, clip, Shape::Shadow(blur), radius, color, None);
    }
    /// An antialiased straight line with flat ends. Lines thinner than a pixel
    /// are drawn fainter instead.
    pub fn line(&mut self, from: (f32, f32), to: (f32, f32), width: f32, color: Rgba, clip: Rect) {
        let way = Rect::new(from.0, from.1, to.0 - from.0, to.1 - from.1);
        if width > 0. && way.w.hypot(way.h) > 0. {
            let pad = width * 0.5 + 1.;
            let area = Rect::new(
                from.0.min(to.0) - pad,
                from.1.min(to.1) - pad,
                way.w.abs() + 2. * pad,
                way.h.abs() + 2. * pad,
            );
            self.push(way, area, clip, Shape::Line(width), 0., color, None);
        }
    }
    /// A filled, antialiased polygon that is closed automatically. Parts that
    /// overlap in the same direction stay filled.
    ///
    /// The visible part is rasterized once and kept while the thread that
    /// builds the scenes continues to draw it. Colors may change freely.
    pub fn polygon(&mut self, points: &[(f32, f32)], color: Rgba, clip: Rect) {
        if let Some(clip) = self.bounds().intersect(clip)
            && let Some((x, y, pixels)) = polygon::cached(points, clip)
        {
            let image = Image {
                pixels,
                tint: color,
            };
            self.blit(x as f32, y as f32, image, clip);
        }
    }
    #[allow(clippy::too_many_arguments)]
    fn push(
        &mut self,
        rect: Rect,
        area: Rect,
        clip: Rect,
        shape: Shape,
        radius: f32,
        color: Rgba,
        image: Option<Arc<Pixels>>,
    ) {
        if let Some(clip) = self
            .bounds()
            .intersect(clip)
            .and_then(|r| r.intersect(area))
        {
            self.items.push(Item {
                rect,
                clip,
                shape,
                radius: radius.max(0.).min(rect.w.min(rect.h) * 0.5),
                color,
                image,
            });
        }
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

#[cfg(feature = "hardware")]
pub mod gpu;
