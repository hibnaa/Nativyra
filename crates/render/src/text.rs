//! Cache shaped and rasterized single-line labels independently of position.
use super::*;
use crate::cache::{Cache, ENTRY};
use block::Block;
use cosmic_text::{Attrs, AttrsList, FontSystem, SwashCache, SwashContent, SwashImage};
use std::{
    borrow::Borrow,
    hash::{Hash, Hasher},
    sync::Weak,
};

mod block;
mod characters;
mod paragraph;
mod style;
pub use characters::CharacterRun;
use paragraph::PARAGRAPHS;
pub use paragraph::{ParagraphLayout, ParagraphLine};
pub use style::Span;
use style::{Style, normalize};

/// Text, size bits, how a width limit was applied and, only for text with
/// color glyphs, the color of its other glyphs.
type Params = (u32, Fit, Option<[u8; 3]>);
#[derive(Clone, Copy, Hash, Eq, PartialEq)]
enum Fit {
    Natural,
    Shrunk(u32),
    Elided(u32),
    /// Bits of the width of a paragraph.
    Wrapped(u32),
}
#[derive(Eq, PartialEq)]
struct Key(Box<str>, Params, Box<[Style]>);
// Look up by borrowed text, so that a hit allocates nothing.
trait Parts {
    fn parts(&self) -> (&str, Params, &[Style]);
}
impl Parts for Key {
    fn parts(&self) -> (&str, Params, &[Style]) {
        (&self.0, self.1, &self.2)
    }
}
impl Parts for (&str, Params, &[Style]) {
    fn parts(&self) -> (&str, Params, &[Style]) {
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
#[derive(Eq, PartialEq)]
struct SpanKey(Box<str>, u32, Box<[(u32, u32)]>);
type SpanParts<'a> = (&'a str, u32, &'a [(u32, u32)]);
trait Extent {
    fn parts(&self) -> SpanParts<'_>;
}
impl Extent for SpanKey {
    fn parts(&self) -> SpanParts<'_> {
        (&self.0, self.1, &self.2)
    }
}
impl Extent for SpanParts<'_> {
    fn parts(&self) -> SpanParts<'_> {
        *self
    }
}
impl Hash for dyn Extent + '_ {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.parts().hash(state)
    }
}
impl PartialEq for dyn Extent + '_ {
    fn eq(&self, other: &Self) -> bool {
        self.parts() == other.parts()
    }
}
impl Eq for dyn Extent + '_ {}
impl Hash for SpanKey {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.parts().hash(state)
    }
}
impl<'a> Borrow<dyn Extent + 'a> for SpanKey {
    fn borrow(&self) -> &(dyn Extent + 'a) {
        self
    }
}
/// Line of a paragraph by block, row, styles and, for color glyphs, color.
type RowKey = (u64, u32, Option<[u8; 3]>, Box<[Style]>);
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
    /// `None` marks text whose pixels depend on the color.
    images: Cache<Key, Option<Arc<Pixels>>>,
    /// Shaped lines whose geometry is needed again, such as text fields.
    blocks: Cache<Key, Arc<Block>>,
    paragraphs: Cache<Key, Arc<ParagraphLayout>>,
    /// The latest paragraphs, most recent first.
    recent: Vec<Weak<ParagraphLayout>>,
    rows: Cache<RowKey, Option<Arc<Pixels>>>,
    /// By block and row.
    characters: Cache<(u64, u32), Arc<[CharacterRun]>>,
    family: Option<String>,
    /// Counts changes of the family.
    generation: u64,
    spans: Cache<SpanKey, Arc<[(f32, f32)]>>,
}
/// The fonts of the system. The library asks for a monospaced font that is
/// rarely installed, so name one that is.
fn fonts() -> FontSystem {
    let mut fonts = FontSystem::new();
    let known = [
        "Cascadia Mono",
        "Consolas",
        "SF Mono",
        "Menlo",
        "DejaVu Sans Mono",
        "Liberation Mono",
        "Noto Sans Mono",
        "Courier New",
    ];
    let installed = |name: &&&str| {
        let mut faces = fonts.db().faces();
        faces.any(|f| f.families.iter().any(|(n, _)| n == **name))
    };
    if let Some(name) = known.iter().find(installed) {
        fonts.db_mut().set_monospace_family(*name);
    }
    fonts
}
impl Default for Text {
    fn default() -> Self {
        Self {
            fonts: fonts(),
            glyphs: SwashCache::new(),
            glyph_bytes: 0,
            images: Cache::new(8 * MIB, 24 * MIB),
            blocks: Cache::new(2 * MIB, 8 * MIB),
            paragraphs: Cache::new(PARAGRAPHS.0, PARAGRAPHS.1),
            recent: Vec::new(),
            rows: Cache::new(PARAGRAPHS.0, PARAGRAPHS.1),
            characters: Cache::new(MIB, 4 * MIB),
            family: None,
            generation: 0,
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
        self.blocks.set_span(64 * MIB);
        self.spans.set_span(16 * MIB);
        self.characters.set_span(16 * MIB);
        self.images.advance();
        self.blocks.advance();
        self.paragraphs.advance();
        self.rows.advance();
        self.characters.advance();
        self.spans.advance();
    }
    /// Shape a single line, up to the first other kind of line break.
    fn shape(&mut self, line: &str, size: f32, fonts: &[Style]) -> Option<Arc<Block>> {
        if line.len() > 4096 || line.contains(['\r', '\n']) || !(1.0..=512.).contains(&size) {
            return None;
        }
        let key = (line, (size.to_bits(), Fit::Natural, None), fonts);
        if let Some(found) = self.blocks.get(&key as &dyn Parts) {
            return Some(found.clone());
        }
        let line = line.split(block::separator).next()?;
        Some(Arc::new(self.block(line, size, None, fonts)))
    }
    /// Shape a line whose geometry is likely to be needed in the next frame.
    fn shape_cached(&mut self, line: &str, size: f32, fonts: &[Style]) -> Option<Arc<Block>> {
        let block = self.shape(line, size, fonts)?;
        let key = (line, (size.to_bits(), Fit::Natural, None), fonts);
        if self.blocks.get(&key as &dyn Parts).is_none() {
            let bytes = line.len() + block.bytes();
            self.blocks
                .insert(Key(line.into(), key.1, fonts.into()), block.clone(), bytes);
        }
        Some(block)
    }
    fn block(&mut self, line: &str, size: f32, width: Option<f32>, fonts: &[Style]) -> Block {
        let plain = match &self.family {
            Some(name) => Attrs::new().family(cosmic_text::Family::Name(name)),
            None => Attrs::new(),
        };
        let mut attrs = AttrsList::new(&plain);
        for style in fonts {
            let mut font = plain.clone();
            if style.flags & style::BOLD != 0 {
                font = font.weight(cosmic_text::Weight::BOLD);
            }
            if style.flags & style::ITALIC != 0 {
                font = font.style(cosmic_text::Style::Italic);
            }
            if style.flags & style::MONOSPACE != 0 {
                font = font.family(cosmic_text::Family::Monospace);
            }
            let end = line.len().min(style.end as usize);
            attrs.add_span(style.start as usize..end, &font);
        }
        Block::new(&mut self.fonts, line, attrs, size, width, fonts)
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
        self.blocks.clear();
        self.paragraphs.clear();
        self.rows.clear();
        self.characters.clear();
        self.generation += 1;
        self.spans.clear();
    }
    /// Horizontal extents of byte ranges, cached for repeated frames.
    pub fn spans(&mut self, line: &str, size: f32, ranges: &[(u32, u32)]) -> Arc<[(f32, f32)]> {
        let key: SpanParts = (line, size.to_bits(), ranges);
        if let Some(found) = self.spans.get(&key as &dyn Extent) {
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
        let key = SpanKey(line.into(), key.1, ranges.into());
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
        self.line(label, size, color, width).map(Arc::new)
    }
    /// The same as [`Text::elided_label`] without an allocation.
    pub fn line(&mut self, label: &str, size: f32, color: Rgba, width: f32) -> Option<Image> {
        self.elided(label, &[], size, color, width)
    }
    /// A label with different styles, like [`Text::label`], or with a width
    /// like [`Text::elided_label`].
    ///
    /// Bold, italic and monospaced parts are shaped on their own. Colors,
    /// underlines and strikethroughs are only drawn, so that changing them is
    /// cheap and letters keep joining across them. The ellipsis has the style
    /// of the text itself.
    pub fn rich_label(
        &mut self,
        label: &str,
        spans: &[Span],
        size: f32,
        color: Rgba,
        width: Option<f32>,
    ) -> Option<Arc<Image>> {
        let styles = normalize(label, spans);
        match width {
            Some(width) => self.elided(label, &styles, size, color, width),
            None => self.natural(label, &styles, size, color),
        }
        .map(Arc::new)
    }
    fn elided(
        &mut self,
        label: &str,
        styles: &[Style],
        size: f32,
        color: Rgba,
        width: f32,
    ) -> Option<Image> {
        if !width.is_finite() || width < 1. {
            return None;
        }
        let limit = width as u32;
        // Neither lookup shapes text, so narrow columns cost no more than
        // wide ones once a frame has been drawn.
        if let Some(image) = self.cached(label, styles, size, Fit::Natural, color)
            && image.size().0 <= limit
        {
            return Some(image);
        }
        if let Some(image) = self.cached(label, styles, size, Fit::Elided(limit), color) {
            return Some(image);
        }
        // The width changes with every step while a column is resized.
        let block = self.shape_cached(label, size, &style::fonts(styles))?;
        if label.is_empty() || block.rows[0].width.ceil() as u32 <= limit {
            return self.natural(label, styles, size, color);
        }
        let dots = self.measure("…", size)?.0;
        // Cut before the first cluster that ends beyond the free space. In
        // right-to-left text this keeps the logical start as well.
        let mut used = 0.;
        let mut end = 0;
        for (start, stop, w) in block.clusters(0) {
            used += w;
            if used + dots > limit as f32 - 1. {
                end = start;
                break;
            }
            end = stop;
        }
        let mut short = label[..end].trim_end().to_owned();
        let rest: Vec<_> = style::cut(styles, 0..short.len(), 0).collect();
        short.push('…');
        let image = self.raster(&short, &rest, size, color)?;
        self.store(label, styles, size, Fit::Elided(limit), &image);
        Some(image)
    }
    /// Physical line advance and line box height, without rasterizing.
    pub fn measure(&mut self, line: &str, size: f32) -> Option<(f32, f32)> {
        let block = self.shape_cached(line, size, &[])?;
        Some((block.rows[0].width, block::line_height(size)))
    }
    /// Pixel data currently owned by the bitmap cache.
    pub fn cached_bytes(&self) -> usize {
        let images = self.images.values().chain(self.rows.values());
        images.flatten().map(|p| p.bytes()).sum()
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
        if !line.is_char_boundary(caret) || line.get(selection.clone()).is_none() {
            return None;
        }
        let block = self.shape_cached(line, size, &[])?;
        Some(LineGeometry {
            caret: block.caret(0, caret),
            highlights: block.highlights(0, selection),
            hit: x.filter(|x| x.is_finite()).map(|x| block.hit(0, x)),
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
        if let Some(image) = self.cached(label, &[], wanted, Fit::Natural, color)
            && image.size().0 <= limit
        {
            return Some(Arc::new(image));
        }
        if let Some(image) = self.cached(label, &[], wanted, Fit::Shrunk(limit), color) {
            return Some(Arc::new(image));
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
        let image = self.raster(label, &[], size, color)?;
        self.store(label, &[], wanted, Fit::Shrunk(limit), &image);
        Some(Arc::new(image))
    }
    pub fn label(&mut self, label: &str, size: f32, color: Rgba) -> Option<Arc<Image>> {
        self.natural(label, &[], size, color).map(Arc::new)
    }
    fn natural(&mut self, label: &str, styles: &[Style], size: f32, color: Rgba) -> Option<Image> {
        if let Some(image) = self.cached(label, styles, size, Fit::Natural, color) {
            return Some(image);
        }
        let image = self.raster(label, styles, size, color)?;
        self.store(label, styles, size, Fit::Natural, &image);
        Some(image)
    }
    fn cached(
        &mut self,
        text: &str,
        styles: &[Style],
        size: f32,
        fit: Fit,
        color: Rgba,
    ) -> Option<Image> {
        let mut key = (text, (size.to_bits(), fit, None), styles);
        let mut found = self.images.get(&key as &dyn Parts)?.clone();
        if found.is_none() {
            let [r, g, b, _] = color;
            key.1.2 = Some([r, g, b]);
            found = self.images.get(&key as &dyn Parts)?.clone();
        }
        Some(Image {
            pixels: found?,
            tint: color,
        })
    }
    fn store(&mut self, text: &str, styles: &[Style], size: f32, fit: Fit, image: &Image) {
        let mut key = Key(text.into(), (size.to_bits(), fit, None), styles.into());
        let bytes = text.len() + size_of_val(styles);
        if let Data::Color(_) = image.pixels.data {
            self.images.insert(key, None, bytes);
            let [r, g, b, _] = image.tint;
            let params = (size.to_bits(), fit, Some([r, g, b]));
            key = Key(text.into(), params, styles.into());
        }
        let bytes = bytes + image.pixels.bytes();
        self.images.insert(key, Some(image.pixels.clone()), bytes);
    }

    fn raster(&mut self, label: &str, styles: &[Style], size: f32, color: Rgba) -> Option<Image> {
        if label.is_empty() {
            return None;
        }
        let block = self.shape(label, size, &style::fonts(styles))?;
        let width = block.rows[0].width;
        let pixels = self.rasterize(&block, 0, styles, size, (0., width), color)?;
        Some(Image {
            pixels,
            tint: color,
        })
    }
    /// Draw the glyphs of a row that start within an extent of left edge and
    /// width. Styles are relative to the text of the block.
    fn rasterize(
        &mut self,
        block: &Block,
        row: usize,
        styles: &[Style],
        size: f32,
        (left, width): (f32, f32),
        color: Rgba,
    ) -> Option<Arc<Pixels>> {
        let width = width.ceil() as u32;
        let height = block::line_height(size) as u32;
        if width == 0 || width > 16384 {
            return None;
        }
        let known = self.glyphs.image_cache.len();
        let mut canvas = Canvas {
            width: width as i32,
            height: height as i32,
            color,
            data: Data::Mask(vec![0; (width * height) as usize]),
        };
        // The alpha of the text is applied when the image is shown.
        let base = [color[0], color[1], color[2], 255];
        let baseline = block.rows[row].baseline;
        let bars = if styles.is_empty() {
            Vec::new()
        } else {
            bars(block, row, styles, base)
        };
        // Relative to the size instead of the font, so that lines continue
        // straight where the font changes.
        let thickness = (size / 14.).round().max(1.) as i32;
        let decorate = |canvas: &mut Canvas, flag: u8, top: f32| {
            let top = (baseline + top * size).round() as i32;
            for bar in bars.iter().filter(|b| b.flags & flag != 0) {
                let x = [bar.left, bar.right].map(|x| (x - left).round() as i32);
                canvas.fill(x, [top, top + thickness], bar.color);
            }
        };
        decorate(&mut canvas, style::UNDERLINE, 0.1);
        for glyph in block.glyphs(row) {
            let at = glyph.physical((-left, baseline), 1.);
            if let Some(image) = self.glyphs.get_image(&mut self.fonts, at.cache_key) {
                let style = style::at(styles, glyph.start);
                let color = style.and_then(|s| s.color).unwrap_or(base);
                canvas.draw(at.x, at.y, image, color);
            }
        }
        decorate(&mut canvas, style::STRIKETHROUGH, -0.3);
        // Glyph bitmaps only speed up new labels, so losing them all at once
        // costs no more than drawing their glyphs again. New ones cannot
        // exceed the em box by much, which is precise enough for a budget.
        let new = self.glyphs.image_cache.len() - known;
        self.glyph_bytes += new * (ENTRY + (size * size) as usize);
        if self.glyph_bytes > 8 * MIB {
            self.glyphs = SwashCache::new();
            self.glyph_bytes = 0;
        }
        Pixels::new(width, height, canvas.data).map(Arc::new)
    }
}

/// A part of a row with the same decoration.
struct Bar {
    left: f32,
    right: f32,
    flags: u8,
    color: Rgba,
}
/// Decorated parts of a row, from left to right.
fn bars(block: &Block, row: usize, styles: &[Style], base: Rgba) -> Vec<Bar> {
    let mut out: Vec<Bar> = Vec::new();
    for g in block.glyphs(row) {
        let Some(style) = style::at(styles, g.start) else {
            continue;
        };
        let flags = style.flags & style::DECORATION;
        if flags == 0 {
            continue;
        }
        let color = style.color.unwrap_or(base);
        let (left, right) = (g.x, g.x + g.w);
        if let Some(bar) = out.last_mut()
            && (bar.flags, bar.color) == (flags, color)
            && (bar.right - left).abs() < 0.5
        {
            bar.right = right;
        } else {
            out.push(Bar {
                left,
                right,
                flags,
                color,
            });
        }
    }
    out
}

/// Collects glyphs as coverage and changes to colors at the first one that
/// does not have the color of the text.
struct Canvas {
    width: i32,
    height: i32,
    /// Color of the text.
    color: Rgba,
    data: Data,
}
impl Canvas {
    fn use_colors(&mut self) {
        let [r, g, b, _] = self.color;
        if let Data::Mask(mask) = &self.data {
            self.data = Data::Color(mask.iter().map(|&a| [r, g, b, a]).collect());
        }
    }
    fn plain(&self, [r, g, b, a]: Rgba) -> bool {
        [r, g, b, a] == [self.color[0], self.color[1], self.color[2], 255]
    }
    fn fill(&mut self, [x0, x1]: [i32; 2], [y0, y1]: [i32; 2], color: Rgba) {
        if !self.plain(color) {
            self.use_colors();
        }
        let (x0, x1) = (x0.max(0), x1.min(self.width));
        if x0 >= x1 {
            return;
        }
        for y in y0.max(0)..y1.min(self.height) {
            let row = (y * self.width + x0) as usize..(y * self.width + x1) as usize;
            match &mut self.data {
                Data::Mask(mask) => mask[row].fill(255),
                Data::Color(pixels) => pixels[row].iter_mut().for_each(|dst| over(dst, color)),
            }
        }
    }
    fn draw(&mut self, x: i32, y: i32, glyph: &SwashImage, color: Rgba) {
        let colored = glyph.content == SwashContent::Color;
        if colored || !self.plain(color) {
            self.use_colors();
        }
        let (x, y) = (x + glyph.placement.left, y - glyph.placement.top);
        let (w, h) = (glyph.placement.width as i32, glyph.placement.height as i32);
        let (left, right) = ((-x).max(0), w.min(self.width - x));
        if left >= right {
            return;
        }
        let texel = if colored { 4 } else { 1 };
        for row in (-y).max(0)..h.min(self.height - y) {
            let source = ((row * w + left) * texel) as usize..((row * w + right) * texel) as usize;
            let Some(source) = glyph.data.get(source) else {
                return;
            };
            let start = ((y + row) * self.width + x + left) as usize;
            let target = start..start + (right - left) as usize;
            match &mut self.data {
                Data::Mask(mask) => {
                    for (dst, &a) in mask[target].iter_mut().zip(source) {
                        *dst = a + under(*dst, a) as u8;
                    }
                }
                Data::Color(pixels) if colored => {
                    for (dst, &src) in pixels[target].iter_mut().zip(source.as_chunks().0) {
                        over(dst, src);
                    }
                }
                Data::Color(pixels) => {
                    let [r, g, b, alpha] = color;
                    for (dst, &a) in pixels[target].iter_mut().zip(source) {
                        let a = (a as u32 * alpha as u32 + 127) / 255;
                        over(dst, [r, g, b, a as u8]);
                    }
                }
            }
        }
    }
}
/// What remains of an alpha below another one.
fn under(below: u8, alpha: u8) -> u32 {
    below as u32 * (255 - alpha as u32) / 255
}
fn over(dst: &mut Rgba, [r, g, b, a]: Rgba) {
    let old = under(dst[3], a);
    let total = a as u32 + old;
    if total > 0 {
        let mix = |v: u8, prev: u8| ((v as u32 * a as u32 + prev as u32 * old) / total) as u8;
        *dst = [mix(r, dst[0]), mix(g, dst[1]), mix(b, dst[2]), total as u8];
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    /// Nothing was rasterized again.
    fn same(a: &Image, b: &Image) -> bool {
        Arc::ptr_eq(&a.pixels, &b.pixels)
    }
    #[test]
    fn fit_before_bitmap_allocation() {
        let mut t = Text::default();
        let line = "W".repeat(500);
        let (width, height) = t.measure(&line, 120.).unwrap();
        assert!(width > 16384. && height >= 120.);
        assert_eq!(t.cached_bytes(), 0);
        let image = t.fitted_label(&line, 120., rgb(0), 1000.).unwrap();
        assert!(image.size().0 <= 1000);
        assert_eq!(t.cached_bytes(), image.pixels.bytes());
        let again = t.fitted_label(&line, 120., rgb(0), 1000.).unwrap();
        assert!(same(&image, &again));
    }
    #[test]
    fn translucent_colors_dim_glyphs() {
        let mut t = Text::default();
        let mut peak = |alpha| {
            let mut color = rgb(0x336699);
            color[3] = alpha;
            let image = t.label("MWH", 40., color).unwrap();
            image.rgba().iter().map(|p| p[3]).max().unwrap()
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
            assert_eq!(image.size().1, full.size().1);
            assert!(image.size().0 as f32 <= width, "{} {width}", image.size().0);
            let again = t.elided_label(long, 20., rgb(0), width).unwrap();
            assert!(same(&image, &again));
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
                    let all = first.iter().zip(&draw).all(|(a, b)| same(a, b));
                    assert!(all, "{announced} {frame}");
                }
            }
        }
    }
    #[test]
    fn unchanged_lines_are_shaped_once() {
        let mut t = Text::default();
        let line = "A text field that did not change since the last frame";
        let block = t.shape_cached(line, 16., &[]).unwrap();
        for caret in 0..50 {
            t.begin_frame();
            let g = t.line_geometry(line, 16., caret, 3..9, Some(caret as f32 * 7.));
            assert!(g.unwrap().highlights.len() == 1);
            t.label(line, 16., rgb(0)).unwrap();
            assert!(Arc::ptr_eq(&block, &t.shape(line, 16., &[]).unwrap()));
        }
        // Idle lines go first and other line breaks end a line.
        for i in 0..3000 {
            t.begin_frame();
            t.measure(&format!("{i} {line}"), 16.).unwrap();
        }
        assert!(!Arc::ptr_eq(&block, &t.shape(line, 16., &[]).unwrap()));
        assert_eq!(t.measure("ab\u{2029}שלום", 16.), t.measure("ab", 16.));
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
    fn colors_share_one_mask() {
        let mut t = Text::default();
        let dark = t.label("Tint", 20., rgb(0x102030)).unwrap();
        let bytes = t.cached_bytes();
        let light = t.label("Tint", 20., [250, 240, 230, 128]).unwrap();
        assert!(same(&dark, &light) && t.cached_bytes() == bytes);
        assert_eq!(bytes, (dark.size().0 * dark.size().1) as usize);
        for (d, l) in dark.rgba().iter().zip(light.rgba()) {
            assert_eq!(
                (d[..3].to_vec(), l[..3].to_vec()),
                (vec![16, 32, 48], vec![250, 240, 230])
            );
            assert_eq!(l[3], ((d[3] as u32 * 128 + 127) / 255) as u8);
        }
    }
    #[test]
    fn color_glyphs_keep_their_colors() {
        let mut t = Text::default();
        let mut get = |color| t.label("a\u{1F600}", 32., color).unwrap();
        let red = get(rgb(0xff0000));
        if let Data::Mask(_) = red.pixels.data {
            return; // No color font is installed.
        }
        let blue = get(rgb(0x0000ff));
        assert!(!same(&red, &blue) && same(&red, &get([255, 0, 0, 50])));
        // The letter follows the color, the emoji does not.
        let (red, blue) = (red.rgba(), blue.rgba());
        let shared = red.iter().zip(&blue).filter(|(a, b)| a == b && a[3] > 0);
        assert!(shared.count() > 100);
        assert!(red.contains(&[255, 0, 0, 255]) && blue.contains(&[0, 0, 255, 255]));
    }
    #[test]
    fn system_font_and_cache() {
        let mut t = Text::default();
        let mut get = || t.label("İşlem 42", 20., rgb(0x123456)).unwrap();
        let a = get();
        assert!(a.rgba().iter().any(|p| p[3] > 0));
        assert!(same(&a, &get()));
        let long = t
            .fitted_label("0,3333333333333333333333333333", 50., rgb(0), 230.)
            .unwrap();
        assert!(long.size().0 <= 230 && long.size().1 < 70);
        assert!(t.label("x", f32::NAN, [0; 4]).is_none());
    }
    fn span(text: &str, part: &str) -> Span {
        let start = text.find(part).unwrap();
        Span::new(start..start + part.len())
    }
    #[test]
    fn colored_parts_keep_their_shape() {
        let mut t = Text::default();
        let text = "office green e\u{301} שלום";
        let plain = t.label(text, 24., rgb(0x102030)).unwrap();
        assert!(same(
            &plain,
            &t.rich_label(text, &[], 24., rgb(0), None).unwrap()
        ));
        let green = Span {
            color: Some(rgb(0x00ff00)),
            ..span(text, "green")
        };
        let spans = [green.clone()];
        let rich = t
            .rich_label(text, &spans, 24., rgb(0x102030), None)
            .unwrap();
        assert_eq!(rich.size(), plain.size());
        let (from, to) = t
            .line_geometry(text, 24., 7, 0..12, None)
            .map(|g| (g.caret, g.highlights[0].1))
            .unwrap();
        for (i, (a, b)) in plain.rgba().iter().zip(rich.rgba()).enumerate() {
            assert_eq!(a[3], b[3]);
            let x = (i as u32 % plain.size().0) as f32;
            if b[3] > 0 && x > from + 1. && x < to - 1. {
                assert_eq!(b[..3], [0, 255, 0]);
            } else if b[3] > 0 && (x < from - 1. || x > to + 1.) {
                assert_eq!(b[..3], [0x10, 0x20, 0x30]);
            }
        }
        // Cached by content, and only the alpha of the text may change freely.
        let mut color = rgb(0x102030);
        color[3] = 90;
        assert!(same(
            &rich,
            &t.rich_label(text, &spans, 24., color, None).unwrap()
        ));
        assert!(!same(
            &rich,
            &t.rich_label(text, &spans, 24., rgb(9), None).unwrap()
        ));
        // The color of the whole text in a span is no different.
        let own = Span {
            color: Some(rgb(0x102030)),
            ..green
        };
        let own = t
            .rich_label(text, &[own], 24., rgb(0x102030), None)
            .unwrap();
        assert!(matches!(own.pixels.data, Data::Mask(_)));
        assert_eq!(own.rgba(), plain.rgba());
    }
    #[test]
    fn fonts_change_only_their_part() {
        let mut t = Text::default();
        let text = "normal WWiiWW normal";
        let bounds = |t: &mut Text, f: fn(&mut Span)| {
            let mut s = span(text, "WWiiWW");
            f(&mut s);
            let image = t.rich_label(text, &[s], 30., rgb(0), None).unwrap();
            (image.size().0, image.rgba())
        };
        let (plain, pixels) = bounds(&mut t, |_| ());
        let (bold, _) = bounds(&mut t, |s| s.bold = true);
        assert!(bold > plain);
        assert_ne!(bounds(&mut t, |s| s.italic = true).1, pixels);
        let mono = [Span {
            monospace: true,
            ..Span::new(0..99)
        }];
        let mut width = |s: &str| t.rich_label(s, &mono, 30., rgb(0), None).unwrap().size().0;
        assert_eq!(width("iiii"), width("WWWW"));
    }
    #[test]
    fn decorations_are_continuous_lines() {
        let mut t = Text::default();
        let text = "gap in the middle";
        let color = Some(rgb(0xff0000));
        let spans = [
            Span {
                underline: true,
                ..Span::new(0..text.len())
            },
            Span {
                strikethrough: true,
                bold: true,
                color,
                ..span(text, "the")
            },
        ];
        let image = t
            .rich_label(text, &spans, 28., rgb(0x0000ff), None)
            .unwrap();
        let (w, h) = image.size();
        let pixels = image.rgba();
        let rows: Vec<_> = pixels.chunks(w as usize).collect();
        // Two rows of pixels at this size, unbroken across fonts and colors.
        let full = |r: &&&[Rgba]| r[..w as usize - 1].iter().all(|p| p[3] == 255);
        assert_eq!(rows.iter().filter(full).count(), 2);
        let red = |r: &&[Rgba]| r.iter().filter(|p| **p == [255, 0, 0, 255]).count();
        let lines = rows.iter().filter(|r| red(r) > 40).count();
        assert_eq!(lines, 4, "underline and strikethrough of {h} rows");
    }
    #[test]
    fn rich_labels_are_elided() {
        let mut t = Text::default();
        let text = "A rather long title with a bold end";
        let spans = [Span {
            bold: true,
            underline: true,
            ..span(text, "bold end")
        }];
        for width in [30., 120., 250., 2000.] {
            let mut draw = || {
                t.rich_label(text, &spans, 18., rgb(0), Some(width))
                    .unwrap()
            };
            let image = draw();
            assert!(image.size().0 as f32 <= width);
            assert!(same(&image, &draw()));
        }
        assert!(t.rich_label(text, &spans, 18., rgb(0), Some(0.)).is_none());
    }
}
