//! Cache shaped and rasterized single-line labels independently of position.
use super::*;
use crate::cache::{Cache, ENTRY};
use cosmic_text::{Attrs, Buffer, Color, FontSystem, Metrics, Shaping, SwashCache, Wrap};
use std::{
    borrow::Borrow,
    hash::{Hash, Hasher},
};

/// Text, size bits, how a width limit was applied and color.
type Params = (u32, Fit, Rgba);
#[derive(Clone, Copy, Hash, Eq, PartialEq)]
enum Fit {
    Natural,
    Shrunk(u32),
    Elided(u32),
}
#[derive(Eq, PartialEq)]
struct Key(Box<str>, Params);
// Look up by borrowed text, so that a hit allocates nothing.
trait Parts {
    fn parts(&self) -> (&str, Params);
}
impl Parts for Key {
    fn parts(&self) -> (&str, Params) {
        (&self.0, self.1)
    }
}
impl Parts for (&str, Params) {
    fn parts(&self) -> (&str, Params) {
        *self
    }
}
impl Hash for dyn Parts + '_ {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.parts().hash(state)
    }
}
impl PartialEq for dyn Parts + '_ {
    fn eq(&self, other: &Self) -> bool {
        self.parts() == other.parts()
    }
}
impl Eq for dyn Parts + '_ {}
impl Hash for Key {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.parts().hash(state)
    }
}
impl<'a> Borrow<dyn Parts + 'a> for Key {
    fn borrow(&self) -> &(dyn Parts + 'a) {
        self
    }
}
/// Line, size bits and byte ranges.
type SpanKey = (String, u32, Vec<(u32, u32)>);
const MIB: usize = 1024 * 1024;

/// Fonts plus bounded caches of shaped and rasterized text.
///
/// Entries used in the current or previous frame are never dropped, however
/// many there are. Call [`Text::begin_frame`] once before building each scene.
/// Without it frames are estimated from the amount of text that was drawn,
/// which keeps memory bounded but retains more idle entries.
pub struct Text {
    fonts: FontSystem,
    glyphs: SwashCache,
    glyph_bytes: usize,
    images: Cache<Key, Arc<Image>>,
    family: Option<String>,
    spans: Cache<SpanKey, Arc<[(f32, f32)]>>,
}
impl Default for Text {
    fn default() -> Self {
        Self {
            fonts: FontSystem::new(),
            glyphs: SwashCache::new(),
            glyph_bytes: 0,
            images: Cache::new(8 * MIB, 24 * MIB),
            family: None,
            spans: Cache::new(MIB, 4 * MIB),
        }
    }
}
pub struct LineGeometry {
    pub caret: f32,
    pub highlights: Vec<(f32, f32)>,
    pub hit: Option<usize>,
}

impl Text {
    /// Mark a frame boundary. Idle entries above the cache budgets are
    /// reclaimed here, entries of the last two frames always stay.
    pub fn begin_frame(&mut self) {
        // Announced frames are the real bound, so the estimate only has to
        // catch endless work inside a single frame.
        self.images.set_span(64 * MIB);
        self.spans.set_span(16 * MIB);
        self.images.advance();
        self.spans.advance();
    }
    fn shape(&mut self, line: &str, size: f32) -> Option<Buffer> {
        if line.len() > 4096 || line.contains(['\r', '\n']) || !(1.0..=512.).contains(&size) {
            return None;
        }
        let height = (size * 1.4).ceil();
        let mut buf = Buffer::new(&mut self.fonts, Metrics::new(size, height));
        buf.set_wrap(Wrap::None);
        let attrs = match &self.family {
            Some(name) => Attrs::new().family(cosmic_text::Family::Name(name)),
            None => Attrs::new(),
        };
        buf.set_text(line, &attrs, Shaping::Advanced, None);
        buf.shape_until_scroll(&mut self.fonts, false);
        Some(buf)
    }
    /// Prefer an installed family. Missing glyphs use the usual fallbacks and
    /// an unknown name has no effect.
    pub fn set_family(&mut self, name: &str) {
        self.family = self
            .fonts
            .db()
            .faces()
            .any(|f| f.families.iter().any(|(n, _)| n == name))
            .then(|| name.to_owned());
        self.images.clear();
        self.spans.clear();
    }
    /// Horizontal extents of byte ranges, cached for repeated frames.
    pub fn spans(&mut self, line: &str, size: f32, ranges: &[(u32, u32)]) -> Arc<[(f32, f32)]> {
        let key = (line.to_owned(), size.to_bits(), ranges.to_vec());
        if let Some(found) = self.spans.get(&key) {
            return found.clone();
        }
        let mut out = Vec::new();
        for &(a, b) in ranges {
            let range = a as usize..b as usize;
            if let Some(g) = self.line_geometry(line, size, 0, range, None) {
                out.extend(g.highlights);
            }
        }
        let out: Arc<[_]> = out.into();
        let bytes = line.len() + size_of_val(ranges) + size_of_val(&*out);
        self.spans.insert(key, out.clone(), bytes);
        out
    }
    /// Keep the size and replace the end with an ellipsis when too wide.
    pub fn elided_label(
        &mut self,
        label: &str,
        size: f32,
        color: Rgba,
        width: f32,
    ) -> Option<Arc<Image>> {
        if !width.is_finite() || width < 1. {
            return None;
        }
        let limit = width as u32;
        // Neither lookup shapes text, so narrow columns cost no more than
        // wide ones once a frame has been drawn.
        if let Some(image) = self.cached(label, size, Fit::Natural, color)
            && image.width <= limit
        {
            return Some(image);
        }
        if let Some(image) = self.cached(label, size, Fit::Elided(limit), color) {
            return Some(image);
        }
        let buf = self.shape(label, size)?;
        let run = buf.layout_runs().next()?;
        if label.is_empty() || run.line_w.ceil() as u32 <= limit {
            return self.label(label, size, color);
        }
        let dots = self.measure("…", size)?.0;
        // Cut before the first cluster that ends beyond the free space. In
        // right-to-left text this keeps the logical start as well.
        let mut used = 0.;
        let mut glyphs: Vec<_> = run.glyphs.iter().map(|g| (g.start, g.end, g.w)).collect();
        glyphs.sort_by_key(|g| g.0);
        let mut end = 0;
        for (start, stop, w) in glyphs {
            used += w;
            if used + dots > limit as f32 - 1. {
                end = start;
                break;
            }
            end = stop;
        }
        let mut short = label[..end].trim_end().to_owned();
        short.push('…');
        let image = self.raster(&short, size, color)?;
        self.store(label, size, Fit::Elided(limit), color, &image);
        Some(image)
    }
    /// Physical line advance and line box height, without rasterizing.
    pub fn measure(&mut self, line: &str, size: f32) -> Option<(f32, f32)> {
        let buf = self.shape(line, size)?;
        let run = buf.layout_runs().next()?;
        Some((run.line_w, run.line_height))
    }
    /// Pixel data currently owned by the bitmap cache.
    pub fn cached_bytes(&self) -> usize {
        self.images.values().map(|i| size_of_val(&*i.pixels)).sum()
    }
    /// UTF-8 byte indices, physical coordinates. Uses the label shaping settings.
    pub fn line_geometry(
        &mut self,
        line: &str,
        size: f32,
        caret: usize,
        selection: std::ops::Range<usize>,
        x: Option<f32>,
    ) -> Option<LineGeometry> {
        use cosmic_text::Cursor;
        if !line.is_char_boundary(caret) || line.get(selection.clone()).is_none() {
            return None;
        }
        let height = (size * 1.4).ceil();
        let buf = self.shape(line, size)?;
        let run = buf.layout_runs().next()?;
        let cursor = |i| Cursor::new(0, i);
        Some(LineGeometry {
            caret: run.cursor_position(&cursor(caret)).unwrap_or(0.),
            highlights: run
                .highlight(cursor(selection.start), cursor(selection.end))
                .collect(),
            hit: x
                .filter(|x| x.is_finite())
                .and_then(|x| buf.hit(x, height * 0.5))
                .map(|c| c.index),
        })
    }

    /// Fit a single line by reshaping at a smaller size, preserving glyph detail.
    pub fn fitted_label(
        &mut self,
        label: &str,
        mut size: f32,
        color: Rgba,
        width: f32,
    ) -> Option<Arc<Image>> {
        if !width.is_finite() || width < 1. {
            return None;
        }
        let (wanted, limit) = (size, width as u32);
        if let Some(image) = self.cached(label, wanted, Fit::Natural, color)
            && image.width <= limit
        {
            return Some(image);
        }
        if let Some(image) = self.cached(label, wanted, Fit::Shrunk(limit), color) {
            return Some(image);
        }
        for _ in 0..4 {
            if label.is_empty() {
                return None;
            }
            let advance = self.measure(label, size)?.0.ceil();
            if size <= 1. || advance as u32 <= limit {
                break;
            }
            size = (size * width.floor() / advance * 0.98).max(1.);
        }
        if size == wanted {
            return self.label(label, size, color);
        }
        let image = self.raster(label, size, color)?;
        self.store(label, wanted, Fit::Shrunk(limit), color, &image);
        Some(image)
    }
    pub fn label(&mut self, label: &str, size: f32, color: Rgba) -> Option<Arc<Image>> {
        if let Some(image) = self.cached(label, size, Fit::Natural, color) {
            return Some(image);
        }
        let image = self.raster(label, size, color)?;
        self.store(label, size, Fit::Natural, color, &image);
        Some(image)
    }
    fn cached(&mut self, text: &str, size: f32, fit: Fit, color: Rgba) -> Option<Arc<Image>> {
        let key = (text, (size.to_bits(), fit, color));
        self.images.get(&key as &dyn Parts).cloned()
    }
    fn store(&mut self, text: &str, size: f32, fit: Fit, color: Rgba, image: &Arc<Image>) {
        self.images.insert(
            Key(text.into(), (size.to_bits(), fit, color)),
            image.clone(),
            text.len() + size_of_val(&*image.pixels),
        );
    }

    fn raster(&mut self, label: &str, size: f32, color: Rgba) -> Option<Arc<Image>> {
        if label.is_empty() {
            return None;
        }
        let height = (size * 1.4).ceil() as u32;
        let mut buf = self.shape(label, size)?;
        let width = buf.layout_runs().next()?.line_w.ceil() as u32;
        if width == 0 || width > 16384 {
            return None;
        }
        let known = self.glyphs.image_cache.len();
        let mut pixels = vec![[0; 4]; (width * height) as usize];
        let [r, g, b, a] = color;
        buf.draw(
            &mut self.fonts,
            &mut self.glyphs,
            Color::rgb(r, g, b),
            |x, y, w, h, c| {
                for py in y.max(0)..(y + h as i32).min(height as i32) {
                    for px in x.max(0)..(x + w as i32).min(width as i32) {
                        let dst = &mut pixels[(py as u32 * width + px as u32) as usize];
                        // Glyph masks carry coverage only, so the opacity of
                        // the requested color is applied here.
                        let [red, green, blue, alpha] = c.as_rgba();
                        let alpha = (alpha as u32 * a as u32 / 255) as u8;
                        let old = dst[3] as u32 * (255 - alpha as u32) / 255;
                        let total = alpha as u32 + old;
                        if total > 0 {
                            let mix = |v: u8, prev: u8| {
                                ((v as u32 * alpha as u32 + prev as u32 * old) / total) as u8
                            };
                            *dst = [
                                mix(red, dst[0]),
                                mix(green, dst[1]),
                                mix(blue, dst[2]),
                                total as u8,
                            ];
                        }
                    }
                }
            },
        );
        // Glyph bitmaps only speed up new labels, so losing them all at once
        // costs no more than drawing their glyphs again. New ones cannot
        // exceed the em box by much, which is precise enough for a budget.
        let new = self.glyphs.image_cache.len() - known;
        self.glyph_bytes += new * (ENTRY + (size * size) as usize);
        if self.glyph_bytes > 8 * MIB {
            self.glyphs = SwashCache::new();
            self.glyph_bytes = 0;
        }
        Some(Arc::new(Image::new(width, height, pixels)?))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fit_before_bitmap_allocation() {
        let mut t = Text::default();
        let line = "W".repeat(500);
        let (width, height) = t.measure(&line, 120.).unwrap();
        assert!(width > 16384. && height >= 120.);
        assert_eq!(t.cached_bytes(), 0);
        let image = t.fitted_label(&line, 120., rgb(0), 1000.).unwrap();
        assert!(image.width <= 1000);
        assert_eq!(t.cached_bytes(), image.pixels.len() * 4);
        let again = t.fitted_label(&line, 120., rgb(0), 1000.).unwrap();
        assert!(Arc::ptr_eq(&image, &again));
    }
    #[test]
    fn translucent_colors_dim_glyphs() {
        let mut t = Text::default();
        let mut peak = |alpha| {
            let mut color = rgb(0x336699);
            color[3] = alpha;
            let image = t.label("MWH", 40., color).unwrap();
            image.pixels.iter().map(|p| p[3]).max().unwrap()
        };
        assert_eq!(peak(255), 255);
        assert_eq!(peak(100), 100);
        assert_eq!(peak(0), 0);
    }
    #[test]
    fn elision_keeps_size_and_fits() {
        let mut t = Text::default();
        let long = "C:\\Users\\İpek\\Belgeler\\çok uzun bir dosya adı.txt";
        let full = t.label(long, 20., rgb(0)).unwrap();
        for width in [40., 90., 200., 5000.] {
            let image = t.elided_label(long, 20., rgb(0), width).unwrap();
            assert_eq!(image.height, full.height);
            assert!(image.width as f32 <= width, "{} {width}", image.width);
            let again = t.elided_label(long, 20., rgb(0), width).unwrap();
            assert!(Arc::ptr_eq(&image, &again));
        }
        let marks = t.spans(long, 20., &[(0, 2), (3, 8)]);
        assert_eq!(marks.len(), 2);
        assert!(marks[0].0 < marks[1].0 && marks[1].1 > 10.);
        t.set_family("No such font family");
        assert!(t.family.is_none());
    }
    #[test]
    fn large_working_sets_are_rasterized_once() {
        // Above the former limits of 2048 labels, 8 MiB and 128 rejected
        // widths, with and without announced frames.
        for announced in [false, true] {
            let mut t = Text::default();
            let mut first = Vec::new();
            for frame in 0..3 {
                if announced {
                    t.begin_frame();
                }
                let mut draw = Vec::new();
                for i in 0..2500 {
                    draw.push(t.label(&format!("Item {i}"), 9., rgb(0)).unwrap());
                }
                for i in 0..500 {
                    let text = format!("{i} is too long for a narrow cell");
                    draw.push(t.elided_label(&text, 12., rgb(0), 60.).unwrap());
                    draw.push(t.fitted_label(&text, 12., rgb(0), 60.).unwrap());
                }
                if frame == 0 {
                    first = draw;
                } else {
                    let same = |(a, b): (&_, &_)| Arc::ptr_eq(a, b);
                    assert!(first.iter().zip(&draw).all(same), "{announced} {frame}");
                }
            }
        }
    }
    #[test]
    fn idle_images_are_reclaimed() {
        let mut t = Text::default();
        for frame in 0..40 {
            t.begin_frame();
            for i in 0..4 {
                t.label(&format!("{frame} {i} MMMMMMMMMMMM"), 90., rgb(0));
            }
        }
        assert!(t.cached_bytes() <= 12 * MIB, "{}", t.cached_bytes());
    }
    #[test]
    fn system_font_and_cache() {
        let mut t = Text::default();
        let mut get = || t.label("İşlem 42", 20., rgb(0x123456)).unwrap();
        let a = get();
        assert!(a.pixels.iter().any(|p| p[3] > 0));
        assert!(Arc::ptr_eq(&a, &get()));
        let long = t
            .fitted_label("0,3333333333333333333333333333", 50., rgb(0), 230.)
            .unwrap();
        assert!(long.width <= 230 && long.height < 70);
        assert!(t.label("x", f32::NAN, [0; 4]).is_none());
    }
}
