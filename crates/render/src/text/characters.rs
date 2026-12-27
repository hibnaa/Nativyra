//! Geometry of single characters for accessibility tools.
use super::{Block, ParagraphLayout, Text};
use std::{ops::Range, sync::Arc};

/// Neighboring characters of a line that are read in the same direction, with
/// the data that accessibility interfaces expect for a run of text.
#[derive(Clone, Debug, PartialEq)]
pub struct CharacterRun {
    /// Bytes of the line.
    pub range: Range<usize>,
    /// The first character is the rightmost one.
    pub rtl: bool,
    /// Left edge and width within the line.
    pub x: f32,
    pub width: f32,
    /// Bytes of each character, 255 characters at most.
    pub lengths: Box<[u8]>,
    /// Distance of each character from the left edge of the run, or from the
    /// right edge if the run is read from there.
    pub positions: Box<[f32]>,
    pub widths: Box<[f32]>,
}

/// A piece of text with a common extent, which may be drawn by several glyphs.
pub(super) struct Cluster {
    pub start: usize,
    pub end: usize,
    pub left: f32,
    pub right: f32,
    pub rtl: bool,
}
struct Open {
    start: usize,
    rtl: bool,
    /// Where the first character starts and the last one ends.
    from: f32,
    to: f32,
    lengths: Vec<u8>,
    positions: Vec<f32>,
    widths: Vec<f32>,
}
impl Open {
    fn new(start: usize, at: f32, rtl: bool) -> Self {
        Self {
            start,
            rtl,
            from: at,
            to: at,
            lengths: Vec::new(),
            positions: Vec::new(),
            widths: Vec::new(),
        }
    }
    fn end(&self) -> usize {
        self.start + self.lengths.iter().map(|&l| usize::from(l)).sum::<usize>()
    }
    fn close(self) -> CharacterRun {
        CharacterRun {
            range: self.start..self.end(),
            rtl: self.rtl,
            x: self.from.min(self.to),
            width: (self.to - self.from).abs(),
            lengths: self.lengths.into(),
            positions: self.positions.into(),
            widths: self.widths.into(),
        }
    }
}

/// `None` if the lengths do not describe the text of the row.
fn runs(block: &Block, row: usize, lengths: &[u8]) -> Option<Vec<CharacterRun>> {
    let r = &block.rows[row];
    let mut starts = Vec::with_capacity(lengths.len() + 1);
    let mut at = r.start;
    starts.push(at);
    for &length in lengths {
        at += usize::from(length);
        if length == 0 || at > r.end || !block.text.is_char_boundary(at) {
            return None;
        }
        starts.push(at);
    }
    if at != r.end {
        return None;
    }
    let mut out = Vec::new();
    let mut run = Open::new(r.start, block.caret(row, r.start), block.rtl);
    let mut push = |i: usize, extent: Option<(f32, f32, bool)>| {
        // Characters without glyphs take no space after the one before them.
        let (left, right, rtl) = extent.unwrap_or((run.to, run.to, run.rtl));
        let (from, to) = if rtl { (right, left) } else { (left, right) };
        let apart = rtl != run.rtl || (from - run.to).abs() > 0.5;
        if run.lengths.len() == 255 || apart && !run.lengths.is_empty() {
            out.push(std::mem::replace(&mut run, Open::new(starts[i], from, rtl)).close());
        } else if run.lengths.is_empty() {
            run = Open::new(starts[i], from, rtl);
        }
        run.lengths.push(lengths[i]);
        run.positions.push((from - run.from).abs());
        run.widths.push(right - left);
        run.to = to;
    };
    let clusters = block.extents(row);
    let (mut i, mut c) = (0, 0);
    while i < lengths.len() {
        let (start, end) = (starts[i], starts[i + 1]);
        while clusters.get(c).is_some_and(|k| k.end <= start) {
            c += 1;
        }
        let Some(k) = clusters.get(c).filter(|k| k.start < end) else {
            push(i, None);
            i += 1;
            continue;
        };
        if k.end > end {
            // A ligature. Like the caret, split it into equal parts.
            let n = starts[i..lengths.len()].partition_point(|&s| s < k.end);
            let part = (k.right - k.left) / n as f32;
            for j in 0..n {
                let j = if k.rtl { n - 1 - j } else { j } as f32;
                let left = k.left + j * part;
                push(i, Some((left, left + part, k.rtl)));
                i += 1;
            }
            continue;
        }
        let (mut left, mut right) = (k.left, k.right);
        while let Some(k) = clusters.get(c + 1).filter(|k| k.start < end) {
            (left, right) = (left.min(k.left), right.max(k.right));
            c += 1;
        }
        push(i, Some((left, right, k.rtl)));
        i += 1;
    }
    out.push(run.close());
    Some(out)
}

impl Text {
    /// Positions of the characters of a line in reading order, for example for
    /// the text runs of an accessibility tree. There is always at least one
    /// run, and more if the direction changes.
    ///
    /// `lengths` are the bytes of each character as the caller counts them,
    /// usually grapheme clusters. `None` if they do not add up to the line or
    /// if the line has no geometry, see [`Text::line_geometry`]. Results are
    /// cached.
    pub fn character_runs(
        &mut self,
        line: &str,
        size: f32,
        lengths: &[u8],
    ) -> Option<Arc<[CharacterRun]>> {
        let block = self.shape_cached(line, size, &[])?;
        self.runs_of(&block, 0, lengths)
    }
    /// The same for a line of a paragraph, relative to its top left corner.
    /// Byte ranges start at the beginning of the line, and `lengths` must
    /// cover its text without a line break.
    pub fn paragraph_character_runs(
        &mut self,
        layout: &ParagraphLayout,
        line: usize,
        lengths: &[u8],
    ) -> Option<Arc<[CharacterRun]>> {
        let (block, row) = layout.block(line)?;
        self.runs_of(block, row, lengths)
    }
    fn runs_of(
        &mut self,
        block: &Block,
        row: usize,
        lengths: &[u8],
    ) -> Option<Arc<[CharacterRun]>> {
        let key = (block.id, row as u32);
        if let Some(found) = self.characters.get(&key)
            && found.iter().flat_map(|r| &r.lengths).eq(lengths)
        {
            return Some(found.clone());
        }
        let mut runs = runs(block, row, lengths)?;
        let start = block.rows[row].start;
        for run in &mut runs {
            run.range = run.range.start - start..run.range.end - start;
        }
        let runs: Arc<[_]> = runs.into();
        let bytes = size_of_val(&*runs) + lengths.len() * (1 + 2 * size_of::<f32>());
        self.characters.insert(key, runs.clone(), bytes);
        Some(runs)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chars(s: &str) -> Vec<u8> {
        s.chars().map(|c| c.len_utf8() as u8).collect()
    }
    #[test]
    fn positions_match_carets() {
        let mut t = Text::default();
        for (line, count) in [
            ("Plain office text, fi ffi", 1),
            ("Tab\tand  spaces ", 1),
            ("مرحبا بالعالم", 1),
            ("abc שלום def", 3),
        ] {
            let lengths = chars(line);
            let runs = t.character_runs(line, 17., &lengths).unwrap();
            assert_eq!(runs.len(), count, "{line}");
            let mut at = 0;
            for run in &*runs {
                assert_eq!(run.range.start, at);
                assert_eq!(run.lengths.len(), run.positions.len());
                for i in 0..run.lengths.len() {
                    let (p, w) = (run.positions[i], run.widths[i]);
                    assert!(p >= 0. && w >= 0. && p + w <= run.width + 0.01);
                    let x = if run.rtl {
                        run.x + run.width - p
                    } else {
                        run.x + p
                    };
                    let g = t.line_geometry(line, 17., at, 0..0, None).unwrap();
                    // Kerning may put the caret between two extents.
                    assert!((g.caret - x).abs() < 0.6, "{line} {at}: {} {x}", g.caret);
                    at += usize::from(run.lengths[i]);
                }
                assert_eq!(run.range.end, at);
            }
            assert_eq!(at, line.len());
        }
    }
    #[test]
    fn characters_may_have_several_glyphs_or_none() {
        let mut t = Text::default();
        // Whole graphemes, and a family that is a single glyph or several.
        let line = "e\u{301}x\u{1F468}\u{200D}\u{1F469}y";
        let runs = t.character_runs(line, 20., &[3, 1, 11, 1]).unwrap();
        let widths: Vec<_> = runs.iter().flat_map(|r| r.widths.iter().copied()).collect();
        assert_eq!(widths.len(), 4);
        assert!(widths.iter().all(|&w| w > 5.) && widths[2] > widths[1]);
        for wrong in [
            &[3, 1, 11][..],
            &[3, 1, 11, 2],
            &[2, 2, 11, 1],
            &[0, 3, 1, 11, 1],
        ] {
            assert!(t.character_runs(line, 20., wrong).is_none());
        }
        let empty = t.character_runs("", 20., &[]).unwrap();
        assert_eq!((empty.len(), empty[0].width), (1, 0.));
    }
    #[test]
    fn long_lines_are_split_and_cached() {
        let mut t = Text::default();
        let line = "word ".repeat(120);
        let lengths = [1; 600];
        let runs = t.character_runs(&line, 14., &lengths).unwrap();
        assert_eq!(runs.len(), 3);
        assert_eq!(runs[1].range, 255..510);
        assert!((runs[0].x + runs[0].width - runs[1].x).abs() < 0.01);
        assert_eq!(runs[1].positions[0], 0.);
        let again = t.character_runs(&line, 14., &lengths).unwrap();
        assert!(Arc::ptr_eq(&runs, &again));
        // Another way of counting is not served from the cache.
        let pairs = t.character_runs(&line, 14., &[2; 300]).unwrap();
        assert_eq!(pairs.len(), 2);
    }
    #[test]
    fn paragraph_lines_have_their_own_origin() {
        let mut t = Text::default();
        let text = "Several words that wrap\nאבג דהו";
        let p = t.paragraph(text, 16., 90.);
        for n in 0..p.line_count() {
            let line = p.line(n).unwrap();
            let shown = &text[line.range.clone()];
            let runs = t.paragraph_character_runs(&p, n, &chars(shown)).unwrap();
            assert_eq!(runs.len(), 1);
            assert_eq!(runs[0].range, 0..shown.len());
            let first = if runs[0].rtl {
                runs[0].x + runs[0].width
            } else {
                runs[0].x
            };
            assert!((p.caret(line.range.start).0 - first).abs() < 0.6);
        }
        assert!(t.paragraph_character_runs(&p, 99, &[]).is_none());
    }
}
