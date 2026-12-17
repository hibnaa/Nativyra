//! Cache shaped and rasterized single-line labels independently of position.
use super::*;
use cosmic_text::{Attrs, Buffer, Color, FontSystem, Metrics, Shaping, SwashCache, Wrap};
use std::collections::HashMap;

#[derive(Hash, Eq, PartialEq)]
struct Key {
    label: String,
    size: u32,
    color: Rgba,
}
pub struct Text {
    fonts: FontSystem,
    glyphs: SwashCache,
    cache: HashMap<Key, Arc<Image>>,
    bytes: usize,
    oversized: HashMap<Key, u32>,
}
impl Default for Text {
    fn default() -> Self {
        Self {
            fonts: FontSystem::new(),
            glyphs: SwashCache::new(),
            cache: HashMap::new(),
            bytes: 0,
            oversized: HashMap::new(),
        }
    }
}
pub struct LineGeometry {
    pub caret: f32,
    pub highlights: Vec<(f32, f32)>,
    pub hit: Option<usize>,
}

impl Text {
    fn shape(&mut self, line: &str, size: f32) -> Option<Buffer> {
        if line.len() > 4096 || line.contains(['\r', '\n']) || !(1.0..=512.).contains(&size) {
            return None;
        }
        let height = (size * 1.4).ceil();
        let mut buf = Buffer::new(&mut self.fonts, Metrics::new(size, height));
        buf.set_wrap(Wrap::None);
        buf.set_text(line, &Attrs::new(), Shaping::Advanced, None);
        buf.shape_until_scroll(&mut self.fonts, false);
        Some(buf)
    }
    /// Physical line advance and line box height, without rasterizing.
    pub fn measure(&mut self, line: &str, size: f32) -> Option<(f32, f32)> {
        let buf = self.shape(line, size)?;
        let run = buf.layout_runs().next()?;
        Some((run.line_w, run.line_height))
    }
    /// Pixel data currently owned by the bitmap cache.
    pub fn cached_bytes(&self) -> usize {
        self.bytes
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
        for _ in 0..4 {
            let limit = if size <= 1. { u32::MAX } else { width as u32 };
            match self.raster(label, size, color, limit)? {
                Ok(image) => return Some(image),
                Err(advance) => size = (size * width.floor() / advance as f32 * 0.98).max(1.),
            }
        }
        self.label(label, size, color)
    }
    pub fn label(&mut self, label: &str, size: f32, color: Rgba) -> Option<Arc<Image>> {
        self.raster(label, size, color, u32::MAX)?.ok()
    }

    // Return the measured width of rejected candidates. Avoid allocating
    // large temporary images while fitting text into narrow controls.
    fn raster(
        &mut self,
        label: &str,
        size: f32,
        color: Rgba,
        limit: u32,
    ) -> Option<Result<Arc<Image>, u32>> {
        if label.is_empty() || label.len() > 4096 {
            return None;
        }
        let key = Key {
            label: label.into(),
            size: size.to_bits(),
            color,
        };
        if let Some(image) = self.cache.get(&key) {
            return Some(if image.width > limit {
                Err(image.width)
            } else {
                Ok(image.clone())
            });
        }
        if let Some(&width) = self.oversized.get(&key)
            && width > limit
        {
            return Some(Err(width));
        }
        let height = (size * 1.4).ceil() as u32;
        let mut buf = self.shape(label, size)?;
        let width = buf.layout_runs().next()?.line_w.ceil() as u32;
        if width > limit {
            if self.oversized.len() >= 128 {
                self.oversized.clear();
            }
            self.oversized.insert(key, width);
            return Some(Err(width));
        }
        if width == 0 || width > 16384 {
            return None;
        }
        let mut pixels = vec![[0; 4]; (width * height) as usize];
        let [r, g, b, a] = color;
        buf.draw(
            &mut self.fonts,
            &mut self.glyphs,
            Color::rgba(r, g, b, a),
            |x, y, w, h, c| {
                for py in y.max(0)..(y + h as i32).min(height as i32) {
                    for px in x.max(0)..(x + w as i32).min(width as i32) {
                        let dst = &mut pixels[(py as u32 * width + px as u32) as usize];
                        let [red, green, blue, alpha] = c.as_rgba();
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
        let image = Arc::new(Image::new(width, height, pixels)?);
        let bytes = image.pixels.len() * 4;
        const BUDGET: usize = 8 * 1024 * 1024;
        if self.bytes + bytes > BUDGET || self.cache.len() >= 512 {
            self.cache.clear();
            self.glyphs = SwashCache::new();
            self.bytes = 0;
        }
        if bytes <= BUDGET {
            self.bytes += bytes;
            self.cache.insert(key, image.clone());
        }
        Some(Ok(image))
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
