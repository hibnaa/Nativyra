//! Wrapped text with several lines, for editors and long labels.
use super::{Fit, Key, MIB, Parts, Text, block};
use crate::{Data, Image, Rgba};
use block::Block;
use nativyra_core::Rect;
use std::{
    ops::Range,
    sync::{Arc, Weak},
};

/// A part of the text between two line breaks, which wraps on its own.
struct Placed {
    /// First byte in the text.
    start: usize,
    /// First visual line.
    line: usize,
    block: Arc<Block>,
}
/// Text wrapped to a width. All positions are physical pixels relative to the
/// top left corner, and all indices are UTF-8 bytes of the text.
///
/// Get one from [`Text::paragraph`]. It stays valid when caches are cleared.
pub struct ParagraphLayout {
    blocks: Vec<Placed>,
    params: (u32, u32),
    /// Identifies the font family it was made with.
    generation: u64,
    size: f32,
    len: usize,
    lines: usize,
    width: f32,
    bytes: usize,
}
/// One visual line.
#[derive(Clone, Debug, PartialEq)]
pub struct ParagraphLine {
    /// Bytes of the line, without a line break at its end.
    pub range: Range<usize>,
    /// Top of the line.
    pub y: f32,
    pub width: f32,
}

impl ParagraphLayout {
    /// Visual lines. Empty text has one, and so does the end of text after a
    /// final line break.
    pub fn line_count(&self) -> usize {
        self.lines
    }
    pub fn line_height(&self) -> f32 {
        block::line_height(self.size)
    }
    pub fn height(&self) -> f32 {
        self.lines as f32 * self.line_height()
    }
    /// Width of the widest line.
    pub fn width(&self) -> f32 {
        self.width
    }
    pub fn line(&self, line: usize) -> Option<ParagraphLine> {
        let (p, row) = self.row(line)?;
        let r = &p.block.rows[row];
        Some(ParagraphLine {
            range: p.start + r.start..p.start + r.end,
            y: self.top(line),
            width: r.width,
        })
    }
    /// Lines that overlap a vertical range, for example the visible part.
    pub fn lines_between(&self, top: f32, bottom: f32) -> Range<usize> {
        let height = self.line_height();
        let first = ((top / height).max(0.) as usize).min(self.lines);
        let last = ((bottom / height).ceil().max(0.) as usize).min(self.lines);
        first..last.max(first)
    }
    /// The line that shows the caret at a byte index. Where a line wraps, this
    /// is the start of the next one.
    pub fn line_at(&self, index: usize) -> usize {
        let (p, inner) = self.locate(index);
        p.line + Self::row_at(&p.block, inner)
    }
    /// Left edge and top of the caret. An index inside a character means the
    /// start of it, one beyond the text means its end.
    pub fn caret(&self, index: usize) -> (f32, f32) {
        let (p, inner) = self.locate(index);
        let row = Self::row_at(&p.block, inner);
        (p.block.caret(row, inner), self.top(p.line + row))
    }
    /// The byte index closest to a point. Points outside of the text belong to
    /// the nearest line.
    pub fn index_at(&self, x: f32, y: f32) -> usize {
        // Converting saturates, also for values that are not finite.
        let line = ((y / self.line_height()) as usize).min(self.lines - 1);
        let Some((p, row)) = self.row(line) else {
            return self.len;
        };
        let r = &p.block.rows[row];
        let x = if x.is_nan() { 0. } else { x };
        let mut index = p.block.hit(row, x).clamp(r.start, r.end);
        // The end of a wrapped line is the start of the next one, where the
        // caret would appear. Stay on the line that was hit.
        if index == r.end && row + 1 < p.block.rows.len() {
            let clusters = p.block.clusters(row);
            index = clusters.last().map_or(r.start, |c| c.0.max(r.start));
        }
        p.start + index
    }
    /// Rectangles of the selected text on the given lines. Selected line
    /// breaks are shown as a narrow space.
    pub fn selection(&self, range: Range<usize>, lines: Range<usize>) -> Vec<Rect> {
        let mut out = Vec::new();
        let height = self.line_height();
        for line in lines.start..lines.end.min(self.lines) {
            let Some((p, row)) = self.row(line) else {
                break;
            };
            let r = &p.block.rows[row];
            if p.start + r.start >= range.end {
                break;
            }
            let inner = |i: usize| i.saturating_sub(p.start).clamp(r.start, r.end);
            let y = self.top(line);
            for (x, w) in p
                .block
                .highlights(row, inner(range.start)..inner(range.end))
            {
                out.push(Rect::new(x, y, w, height));
            }
            let end = p.start + r.end;
            if row + 1 == p.block.rows.len() && range.start <= end && end < range.end {
                let x = p.block.caret(row, r.end);
                out.push(Rect::new(x, y, self.size * 0.3, height));
            }
        }
        out
    }
    fn top(&self, line: usize) -> f32 {
        line as f32 * self.line_height()
    }
    fn row(&self, line: usize) -> Option<(&Placed, usize)> {
        if line >= self.lines {
            return None;
        }
        let p = &self.blocks[self.blocks.partition_point(|p| p.line <= line) - 1];
        Some((p, line - p.line))
    }
    /// The block of a line and the row within it.
    pub(super) fn block(&self, line: usize) -> Option<(&Block, usize)> {
        self.row(line).map(|(p, row)| (&*p.block, row))
    }
    /// The block of a byte and the index within its text.
    fn locate(&self, index: usize) -> (&Placed, usize) {
        let p = &self.blocks[self.blocks.partition_point(|p| p.start <= index).max(1) - 1];
        // Within a line break, the caret is at the end of the text before it.
        let mut inner = (index - p.start).min(p.block.text.len());
        while !p.block.text.is_char_boundary(inner) {
            inner -= 1;
        }
        (p, inner)
    }
    fn row_at(block: &Block, index: usize) -> usize {
        block.rows.partition_point(|r| r.start <= index).max(1) - 1
    }
}

/// Lines with the byte where they start. A break at the end starts another.
fn split(text: &str) -> impl Iterator<Item = (usize, &str)> {
    let mut next = Some(0);
    std::iter::from_fn(move || {
        let start = next?;
        let rest = &text[start..];
        let end = rest.find(block::separator);
        next = end.map(|end| {
            let after = &rest[end..];
            let long = after.starts_with("\r\n");
            let first = after.chars().next().map_or(0, char::len_utf8);
            start + end + if long { 2 } else { first }
        });
        Some((start, &rest[..end.unwrap_or(rest.len())]))
    })
}

impl Text {
    /// Wrap text at words, or within words that are wider than `width`.
    ///
    /// The size is limited to 1..=512 and the width to 1..=16384 pixels.
    /// Results are cached. After an edit only the changed lines are shaped
    /// again, as long as the previous layout is still in use. The first layout
    /// of a long text takes about as long as shaping all of it.
    pub fn paragraph(&mut self, text: &str, size: f32, width: f32) -> Arc<ParagraphLayout> {
        let size = if size.is_nan() {
            1.
        } else {
            size.clamp(1., 512.)
        };
        let width = if width.is_nan() { 16384. } else { width };
        let width = width.clamp(1., 16384.);
        let params = (size.to_bits(), Fit::Wrapped(width.to_bits()), None);
        if let Some(found) = self.paragraphs.get(&(text, params) as &dyn Parts) {
            return found.clone();
        }
        let lines: Vec<_> = split(text).collect();
        let params = (size.to_bits(), width.to_bits());
        let (head, tail) = self.unchanged(&lines, params);
        let mut out = ParagraphLayout {
            blocks: Vec::with_capacity(lines.len()),
            params,
            generation: self.generation,
            size,
            len: text.len(),
            lines: 0,
            width: 0.,
            bytes: lines.len() * size_of::<Placed>(),
        };
        let middle = lines.len() - tail.len();
        for (i, &(start, line)) in lines.iter().enumerate() {
            let block = if let Some(block) = head.get(i) {
                block.clone()
            } else if i >= middle {
                tail[i - middle].clone()
            } else {
                self.wrap(line, size, width)
            };
            out.bytes += block.bytes();
            let widest = block.rows.iter().map(|r| r.width).fold(0., f32::max);
            out.width = out.width.max(widest);
            let rows = block.rows.len();
            out.blocks.push(Placed {
                start,
                line: out.lines,
                block,
            });
            out.lines += rows;
        }
        let out = Arc::new(out);
        self.recent.retain(|p| p.strong_count() > 0);
        self.recent.truncate(7);
        self.recent.insert(0, Arc::downgrade(&out));
        let key = Key(text.into(), (params.0, Fit::Wrapped(params.1), None));
        self.paragraphs
            .insert(key, out.clone(), text.len() + out.bytes);
        out
    }
    /// Blocks at the start and end that a recent layout already has. Comparing
    /// is much cheaper than looking up every line of a long text.
    #[allow(clippy::type_complexity)]
    fn unchanged(
        &self,
        lines: &[(usize, &str)],
        params: (u32, u32),
    ) -> (Vec<Arc<Block>>, Vec<Arc<Block>>) {
        let recent = self.recent.iter().filter_map(Weak::upgrade);
        let same = |(line, p): &(&(usize, &str), &Placed)| *line.1 == *p.block.text;
        let mut best = (Vec::new(), Vec::new());
        for old in recent.filter(|p| p.params == params && p.generation == self.generation) {
            let old = &old.blocks;
            let head = lines.iter().zip(old).take_while(same).count();
            let (rest, old_rest) = (&lines[head..], &old[head..]);
            let pairs = rest.iter().rev().zip(old_rest.iter().rev());
            let tail = pairs.take_while(same).count();
            if head + tail > best.0.len() + best.1.len() {
                let copy = |p: &[Placed]| p.iter().map(|p| p.block.clone()).collect();
                best = (copy(&old[..head]), copy(&old[old.len() - tail..]));
            }
        }
        best
    }
    fn wrap(&mut self, line: &str, size: f32, width: f32) -> Arc<Block> {
        let params = (size.to_bits(), Fit::Wrapped(width.to_bits()), None);
        if let Some(found) = self.blocks.get(&(line, params) as &dyn Parts) {
            return found.clone();
        }
        let attrs = self.attrs();
        let block = Block::new(&mut self.fonts, line, attrs, size, Some(width));
        let block = Arc::new(block);
        let bytes = line.len() + block.bytes();
        self.blocks
            .insert(Key(line.into(), params), block.clone(), bytes);
        block
    }
    /// Images of a range of lines with the positions of their top left corners
    /// relative to the paragraph. Lines without visible content are left out.
    pub fn paragraph_lines(
        &mut self,
        layout: &ParagraphLayout,
        lines: Range<usize>,
        color: Rgba,
    ) -> Vec<(f32, f32, Arc<Image>)> {
        let mut out = Vec::new();
        for line in lines.start..lines.end.min(layout.lines) {
            let Some((p, row)) = layout.row(line) else {
                break;
            };
            let block = &p.block;
            let r = &block.rows[row];
            if block.text[r.start..r.end].trim().is_empty() {
                continue;
            }
            let (left, width) = block.extent(row);
            // Whole pixels keep glyphs where the caret expects them.
            let (left, width) = (left.floor(), width + left.fract().abs());
            let mut key = (block.id, row as u32, None);
            let mut found = self.rows.get(&key).cloned();
            if let Some(None) = found {
                key.2 = Some([color[0], color[1], color[2]]);
                found = self.rows.get(&key).cloned();
            }
            let pixels = if let Some(Some(pixels)) = found {
                pixels
            } else {
                let extent = (left, width.min(16384.));
                let Some(pixels) = self.rasterize(block, row, layout.size, extent, color) else {
                    continue;
                };
                if let (Data::Color(_), None) = (&pixels.data, key.2) {
                    self.rows.insert(key, None, 0);
                    key.2 = Some([color[0], color[1], color[2]]);
                }
                let bytes = pixels.bytes();
                self.rows.insert(key, Some(pixels.clone()), bytes);
                pixels
            };
            let image = Image {
                pixels,
                tint: color,
            };
            out.push((left, layout.top(line), Arc::new(image)));
        }
        out
    }
}
/// Budgets of paragraphs and their images: idle and per estimated frame.
pub(super) const PARAGRAPHS: (usize, usize) = (8 * MIB, 64 * MIB);

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Scene, rgb};

    const TEXT: &str = "The first line is long enough to wrap several times.\n\nShort\r\nمرحبا بالعالم, mixed with English words\u{2029}\u{1F468}\u{200D}\u{1F469} emoji\n";

    #[test]
    fn lines_cover_the_text() {
        let mut t = Text::default();
        let p = t.paragraph(TEXT, 16., 120.);
        let lines: Vec<_> = (0..p.line_count()).map(|i| p.line(i).unwrap()).collect();
        assert!(lines.len() > 9 && p.line(lines.len()).is_none());
        assert_eq!(p.height(), lines.len() as f32 * p.line_height());
        assert!(p.width() <= 120.);
        for (i, line) in lines.iter().enumerate() {
            assert_eq!(line.y, i as f32 * p.line_height());
            assert!(line.width <= p.width());
            let end = lines.get(i + 1).map_or(TEXT.len(), |next| next.range.start);
            // Only line breaks are between two lines.
            assert!(TEXT[line.range.end..end].chars().all(block::separator));
        }
        assert_eq!(lines.last().unwrap().range, TEXT.len()..TEXT.len());
        assert_eq!(p.lines_between(-9., 1.), 0..1);
        assert_eq!(p.lines_between(p.line_height(), 1e9), 1..lines.len());
        assert_eq!(p.lines_between(1e9, f32::NAN), lines.len()..lines.len());
        // Text without breaks equals a label.
        let single = t.paragraph("One line", 16., 500.);
        assert_eq!(single.width(), t.measure("One line", 16.).unwrap().0);
        assert_eq!(t.paragraph("", 16., 100.).line_count(), 1);
    }
    #[test]
    fn carets_and_points_agree() {
        let mut t = Text::default();
        for width in [1., 60., 120., 900.] {
            let p = t.paragraph(TEXT, 16., width);
            // Less than a glyph wide, even the parts of an emoji are wrapped.
            let whole = width > 1.;
            let mut last = 0;
            for i in 0..=TEXT.len() + 3 {
                let (x, y) = p.caret(i);
                // Glyphs wider than the paragraph overhang on either side.
                assert!((-40. ..=width + 40.).contains(&x), "{width} {i} {x}");
                let line = p.line_at(i);
                assert_eq!(y, p.line(line).unwrap().y);
                assert!(line >= last, "{width} {i}");
                assert!(!whole || line <= last + 1, "{width} {i}");
                last = line;
            }
            for y in 0..p.line_count() {
                for x in -5..40 {
                    let y = (y as f32 + 0.5) * p.line_height();
                    let i = p.index_at(x as f32 * width / 30., y);
                    assert!(TEXT.is_char_boundary(i));
                    // The caret appears on the line that was clicked.
                    let line = p.lines_between(y, y).start;
                    assert!(!whole || p.line_at(i) == line, "{width} {i}");
                }
            }
            assert_eq!(p.index_at(0., -50.), 0);
            assert_eq!(p.index_at(f32::NAN, f32::INFINITY), TEXT.len());
        }
        // In left-to-right text every caret position leads back to its index.
        let text = "Simple words that wrap\nand a second line";
        let p = t.paragraph(text, 16., 90.);
        for i in 0..=text.len() {
            let (x, y) = p.caret(i);
            assert_eq!(p.index_at(x, y + 1.), i, "{i}");
        }
    }
    #[test]
    fn selections_are_limited_to_lines() {
        let mut t = Text::default();
        let text = "ab\n\ncd ef";
        let p = t.paragraph(text, 20., 400.);
        let all = p.selection(0..text.len(), 0..9);
        let h = p.line_height();
        // Two lines with a break each, and one without.
        assert_eq!(all.len(), 4);
        assert_eq!(
            all.iter().map(|r| r.y / h).collect::<Vec<_>>(),
            [0., 0., 1., 2.]
        );
        assert_eq!(all[0].w, all[1].x);
        assert_eq!(p.selection(0..text.len(), 2..3), all[3..]);
        let part = p.selection(5..7, 0..3);
        assert_eq!(
            (part[0].x, part[0].x + part[0].w),
            (p.caret(5).0, p.caret(7).0)
        );
        assert!(p.selection(4..4, 0..3).is_empty());
    }
    #[test]
    fn edits_shape_only_changed_lines() {
        let mut t = Text::default();
        let text: String = (0..500)
            .map(|i| format!("Line {i} of a document\n"))
            .collect();
        let first = t.paragraph(&text, 14., 300.);
        let edited = text.replace("Line 250 ", "Line 250, now longer, ");
        let second = t.paragraph(&edited, 14., 300.);
        let shared = |a: &Placed, b: &Placed| Arc::ptr_eq(&a.block, &b.block);
        let kept = first.blocks.iter().zip(&second.blocks);
        assert_eq!(kept.filter(|(a, b)| !shared(a, b)).count(), 1);
        // Removing lines moves the ones after them without shaping them.
        let shorter = text.replace("Line 7 of a document\nLine 8 of a document\n", "");
        let third = t.paragraph(&shorter, 14., 300.);
        assert!(shared(&third.blocks[7], &first.blocks[9]));
        assert_eq!(third.line(7).unwrap().y, 7. * third.line_height());
        assert!(Arc::ptr_eq(&third, &t.paragraph(&shorter, 14., 300.)));
        // Another font must not reuse anything.
        t.set_family("No such font family");
        assert!(!shared(
            &t.paragraph(&text, 14., 300.).blocks[0],
            &first.blocks[0]
        ));
    }
    #[test]
    fn images_match_labels_and_are_cached() {
        let mut t = Text::default();
        let p = t.paragraph("Hello world\n \nnext", 18., 300.);
        let lines = t.paragraph_lines(&p, 0..99, rgb(0x123456));
        // The blank line needs no image.
        assert_eq!(lines.len(), 2);
        assert_eq!((lines[0].0, lines[0].1), (0., 0.));
        assert_eq!(lines[1].1, 2. * p.line_height());
        let label = t.label("Hello world", 18., rgb(0x123456)).unwrap();
        assert_eq!(lines[0].2.rgba(), label.rgba());
        let again = t.paragraph_lines(&p, 0..1, rgb(0xffffff));
        assert!(Arc::ptr_eq(&again[0].2.pixels, &lines[0].2.pixels));
        // Right-to-left lines end at the right edge.
        let p = t.paragraph("مرحبا", 18., 300.);
        let lines = t.paragraph_lines(&p, 0..1, rgb(0));
        let (x, _, image) = &lines[0];
        assert!(*x > 150. && (x + image.size().0 as f32 - 300.).abs() <= 1.);
        let mut scene = Scene::new(300, 30, 0xffffff);
        scene.blit(*x, 0., image.clone(), scene.bounds());
    }
    #[test]
    fn a_mebibyte_is_fine() {
        let mut t = Text::default();
        let line = "Some words, numbers like 1234 and a little punctuation; again.\n";
        let documents = [
            line.repeat(MIB / line.len() / 8),
            // One line, with and without places to wrap.
            line.replace('\n', " ").repeat(MIB / line.len() / 8),
            "x".repeat(MIB / 8),
            "\n".repeat(MIB),
        ];
        for text in documents {
            t.begin_frame();
            let p = t.paragraph(&text, 14., 600.);
            let end = p.line_count() - 1;
            assert_eq!(p.line_at(text.len()), end);
            assert_eq!(p.index_at(1e9, 1e9), text.len());
            assert!(p.selection(0..text.len(), end - 20..end).len() >= 20);
            t.paragraph_lines(&p, end - 40..end + 1, rgb(0));
        }
    }
}
