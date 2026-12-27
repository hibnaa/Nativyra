//! A shaped line of text, possibly wrapped to several rows.
use super::{characters::Cluster, style::Style};
use cosmic_text::{
    AttrsList, BufferLine, Cursor, Ellipsize, FontSystem, Hinting, LayoutGlyph, LayoutRun,
    LineEnding, Shaping, Wrap,
};
use std::{
    ops::Range,
    sync::atomic::{AtomicU64, Ordering},
};

/// Only what differs between neighbors. The rest is shared in a style, which
/// makes long texts three times smaller than with `LayoutGlyph`.
struct Glyph {
    start: u32,
    end: u32,
    x: f32,
    y: f32,
    w: f32,
    x_offset: f32,
    y_offset: f32,
    id: u16,
    style: u16,
}
pub(super) struct Row {
    /// First and last byte. Rows cover the text without gaps.
    pub start: usize,
    pub end: usize,
    pub width: f32,
    /// Baseline below the top of the row.
    pub baseline: f32,
    glyphs: Range<usize>,
}
pub(super) struct Block {
    /// Never repeats, unlike an address.
    pub id: u64,
    pub text: Box<str>,
    /// Font styles it was shaped with.
    pub fonts: Box<[Style]>,
    pub rows: Vec<Row>,
    glyphs: Vec<Glyph>,
    styles: Vec<LayoutGlyph>,
    /// Direction of the text as a whole.
    pub rtl: bool,
}
/// Characters that end a paragraph for the bidirectional algorithm. Shaping
/// does not accept them within a line.
pub(super) fn separator(c: char) -> bool {
    matches!(c, '\n' | '\r' | '\u{1c}'..='\u{1e}' | '\u{85}' | '\u{2029}')
}
pub(super) fn line_height(size: f32) -> f32 {
    (size * 1.4).ceil()
}

impl Block {
    /// `text` must not contain a [`separator`]. `fonts_used` are the styles
    /// behind `attrs`.
    pub fn new(
        fonts: &mut FontSystem,
        text: &str,
        attrs: AttrsList,
        size: f32,
        width: Option<f32>,
        fonts_used: &[Style],
    ) -> Self {
        let mut line = BufferLine::new(text, LineEnding::None, attrs, Shaping::Advanced);
        let wrap = match width {
            Some(_) => Wrap::WordOrGlyph,
            None => Wrap::None,
        };
        let (cut, hint) = (Ellipsize::None, Hinting::default());
        let layout = line.layout(fonts, size, width, wrap, cut, None, 8, hint);
        let mut glyphs = Vec::with_capacity(layout.iter().map(|l| l.glyphs.len()).sum());
        let mut styles: Vec<LayoutGlyph> = Vec::new();
        let mut rows: Vec<Row> = Vec::with_capacity(layout.len());
        for (i, l) in layout.iter().enumerate() {
            // Space that does not fit a very narrow row leaves an empty one.
            let only = rows.is_empty() && i + 1 == layout.len();
            if l.glyphs.is_empty() && !only {
                continue;
            }
            let first = glyphs.len();
            let start = l.glyphs.iter().map(|g| g.start).min().unwrap_or(0);
            // Text that produced no glyphs belongs to the row before it.
            let start = rows.last().map_or(0, |r| start.max(r.start));
            if let Some(last) = rows.last_mut() {
                last.end = start;
            }
            for g in &l.glyphs {
                let same = |s: &LayoutGlyph| {
                    s.font_id == g.font_id
                        && s.font_weight == g.font_weight
                        && s.font_size == g.font_size
                        && s.level == g.level
                        && s.cache_key_flags == g.cache_key_flags
                };
                let style = styles.iter().position(same).unwrap_or_else(|| {
                    styles.push(g.clone());
                    styles.len() - 1
                });
                glyphs.push(Glyph {
                    start: g.start as u32,
                    end: g.end as u32,
                    x: g.x,
                    y: g.y,
                    w: g.w,
                    x_offset: g.x_offset,
                    y_offset: g.y_offset,
                    id: g.glyph_id,
                    style: style as u16,
                });
            }
            let gap = line_height(size) - (l.max_ascent + l.max_descent);
            rows.push(Row {
                start,
                end: text.len(),
                width: l.w,
                baseline: gap / 2. + l.max_ascent,
                glyphs: first..glyphs.len(),
            });
        }
        static NEXT: AtomicU64 = AtomicU64::new(0);
        Self {
            id: NEXT.fetch_add(1, Ordering::Relaxed),
            text: text.into(),
            fonts: fonts_used.into(),
            rows,
            glyphs,
            styles,
            rtl: line.shape_opt().is_some_and(|s| s.rtl),
        }
    }
    pub fn bytes(&self) -> usize {
        size_of::<Self>()
            + self.text.len()
            + size_of_val(&*self.fonts)
            + self.rows.len() * size_of::<Row>()
            + self.glyphs.len() * size_of::<Glyph>()
            + self.styles.len() * size_of::<LayoutGlyph>()
    }
    /// Glyphs of a row in visual order.
    pub fn glyphs(&self, row: usize) -> impl Iterator<Item = LayoutGlyph> {
        let glyphs = &self.glyphs[self.rows[row].glyphs.clone()];
        glyphs.iter().map(|g| LayoutGlyph {
            start: g.start as usize,
            end: g.end as usize,
            x: g.x,
            y: g.y,
            w: g.w,
            x_offset: g.x_offset,
            y_offset: g.y_offset,
            glyph_id: g.id,
            ..self.styles[g.style as usize].clone()
        })
    }
    /// Bytes and advance of the clusters of a row, in logical order.
    pub fn clusters(&self, row: usize) -> Vec<(usize, usize, f32)> {
        let glyphs = &self.glyphs[self.rows[row].glyphs.clone()];
        let mut out: Vec<_> = glyphs
            .iter()
            .map(|g| (g.start as usize, g.end as usize, g.w))
            .collect();
        out.sort_by_key(|g| g.0);
        out
    }
    /// Extents of the clusters of a row, in logical order.
    pub fn extents(&self, row: usize) -> Vec<Cluster> {
        let glyphs = &self.glyphs[self.rows[row].glyphs.clone()];
        let mut out: Vec<Cluster> = Vec::with_capacity(glyphs.len());
        for g in glyphs {
            let (start, end) = (g.start as usize, g.end as usize);
            let (left, right) = (g.x, g.x + g.w);
            // Glyphs of the same cluster are neighbors.
            if let Some(c) = out.last_mut().filter(|c| c.start == start) {
                (c.left, c.right) = (c.left.min(left), c.right.max(right));
                continue;
            }
            out.push(Cluster {
                start,
                end,
                left,
                right,
                rtl: self.styles[g.style as usize].level.is_rtl(),
            });
        }
        out.sort_by_key(|c| c.start);
        out
    }
    /// Left edge and width of the part of a row that contains glyphs.
    pub fn extent(&self, row: usize) -> (f32, f32) {
        let glyphs = &self.glyphs[self.rows[row].glyphs.clone()];
        let left = glyphs.iter().map(|g| g.x).fold(f32::MAX, f32::min);
        let right = glyphs.iter().map(|g| g.x + g.w).fold(0., f32::max);
        if glyphs.is_empty() {
            (0., 0.)
        } else {
            (left, right - left)
        }
    }
    fn run<'a>(&'a self, row: usize, glyphs: &'a [LayoutGlyph]) -> LayoutRun<'a> {
        LayoutRun {
            line_i: 0,
            text: &self.text,
            rtl: self.rtl,
            glyphs,
            decorations: &[],
            line_y: self.rows[row].baseline,
            line_top: 0.,
            line_height: 0.,
            line_w: self.rows[row].width,
        }
    }
    /// Horizontal position of a byte index within a row.
    pub fn caret(&self, row: usize, index: usize) -> f32 {
        let glyphs: Vec<_> = self.glyphs(row).collect();
        self.run(row, &glyphs)
            .cursor_position(&Cursor::new(0, index))
            // White space at the end of a wrapped row may have no glyphs.
            .unwrap_or_else(|| if self.rtl { 0. } else { self.rows[row].width })
    }
    /// Left edges and widths of the selected parts of a row.
    pub fn highlights(&self, row: usize, range: Range<usize>) -> Vec<(f32, f32)> {
        if range.is_empty() {
            return Vec::new();
        }
        let glyphs: Vec<_> = self.glyphs(row).collect();
        self.run(row, &glyphs)
            .highlight(Cursor::new(0, range.start), Cursor::new(0, range.end))
            .collect()
    }
    /// The byte index closest to a horizontal position.
    pub fn hit(&self, row: usize, x: f32) -> usize {
        let r = &self.rows[row];
        let glyphs = &self.glyphs[r.glyphs.clone()];
        let Some(first) = glyphs.first() else {
            return r.start;
        };
        let Some(i) = glyphs.iter().position(|g| x >= g.x && x <= g.x + g.w) else {
            let before = if self.rtl { x > first.x } else { x < 0. };
            let end = glyphs.iter().map(|g| g.end).max().unwrap_or(0);
            return if before { first.start } else { end } as usize;
        };
        let g = &glyphs[i];
        let (start, end) = (g.start as usize, g.end as usize);
        if self.text[start..end].chars().nth(1).is_none() {
            let rtl = self.styles[g.style as usize].level.is_rtl();
            let right = x >= g.x + g.w / 2.;
            return if right != rtl { end } else { start };
        }
        // Several characters share this glyph. Positions inside a grapheme
        // equal that of its end, so the last of equals is a boundary.
        let glyph: Vec<_> = self.glyphs(row).skip(i).take(1).collect();
        let run = self.run(row, &glyph);
        let mut best = (f32::MAX, 0., start);
        for i in (start..=end).filter(|&i| self.text.is_char_boundary(i)) {
            let at = run.cursor_position(&Cursor::new(0, i)).unwrap_or(g.x);
            let distance = (x - at).abs();
            if distance < best.0 || distance == best.0 && at >= best.1 {
                best = (distance, at, i);
            }
        }
        best.2
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cosmic_text::{Attrs, Buffer, Metrics};

    /// Geometry has to agree with the text library for every position.
    #[test]
    fn rows_agree_with_the_shaping_library() {
        let mut fonts = FontSystem::new();
        let attrs = Attrs::new();
        for text in [
            "",
            "Plain office text, fi ffi",
            "Tab\tand  spaces ",
            "e\u{301}a\u{308}\u{323} नमस्ते क्षि",
            "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467} x \u{1F1F9}\u{1F1F7}",
            "مرحبا بالعالم 123 abc",
            "abc שלום def",
        ] {
            let mut buffer = Buffer::new(&mut fonts, Metrics::new(17., 24.));
            buffer.set_wrap(Wrap::None);
            buffer.set_text(text, &attrs, Shaping::Advanced, None);
            buffer.shape_until_scroll(&mut fonts, false);
            let block = Block::new(&mut fonts, text, AttrsList::new(&attrs), 17., None, &[]);
            let run = buffer.layout_runs().next().unwrap();
            let row = &block.rows[0];
            assert_eq!(
                (row.width, row.baseline),
                (run.line_w, run.line_y),
                "{text}"
            );
            for i in (0..=text.len()).filter(|&i| text.is_char_boundary(i)) {
                let cursor = Cursor::new(0, i);
                let caret = run.cursor_position(&cursor).unwrap_or(0.);
                assert_eq!(block.caret(0, i), caret, "{text} {i}");
                let marks: Vec<_> = run.highlight(Cursor::new(0, 0), cursor).collect();
                if i > 0 {
                    assert_eq!(block.highlights(0, 0..i), marks, "{text} {i}");
                }
            }
            // Off the exact edges, where rounding may pick either side.
            for x in -20..(run.line_w as i32 + 20) * 4 {
                let x = x as f32 / 4. + 0.0371;
                let expected = buffer.hit(x, 12.).unwrap().index;
                assert_eq!(block.hit(0, x), expected, "{text} {x}");
            }
        }
    }
}
