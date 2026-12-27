//! Styles for parts of a text.
use crate::Rgba;
use std::ops::Range;

/// Style of a part of a text. Where spans overlap their styles add up, and the
/// last color counts.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Span {
    /// UTF-8 bytes. Parts outside of the text are ignored, and an end within a
    /// character moves to its start.
    pub range: Range<usize>,
    /// Replaces the color of the text. The alpha of the text still applies.
    pub color: Option<Rgba>,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strikethrough: bool,
    /// Use a monospaced font of the system.
    pub monospace: bool,
}
impl Span {
    /// A span without any style, to be used with struct update syntax.
    pub fn new(range: Range<usize>) -> Self {
        Self {
            range,
            ..Self::default()
        }
    }
    fn flags(&self) -> u8 {
        let flags = [
            (self.bold, BOLD),
            (self.italic, ITALIC),
            (self.monospace, MONOSPACE),
            (self.underline, UNDERLINE),
            (self.strikethrough, STRIKETHROUGH),
        ];
        flags.iter().filter(|f| f.0).map(|f| f.1).sum()
    }
}
pub(super) const BOLD: u8 = 1;
pub(super) const ITALIC: u8 = 2;
pub(super) const MONOSPACE: u8 = 4;
pub(super) const UNDERLINE: u8 = 8;
pub(super) const STRIKETHROUGH: u8 = 16;
pub(super) const DECORATION: u8 = UNDERLINE | STRIKETHROUGH;
/// What changes the shape of a text.
const FONT: u8 = BOLD | ITALIC | MONOSPACE;

/// Normalized: sorted, separate, never empty and always with some style. Texts
/// that look the same have the same styles.
#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub(super) struct Style {
    pub start: u32,
    pub end: u32,
    pub flags: u8,
    pub color: Option<Rgba>,
}

fn append(out: &mut Vec<Style>, style: Style) {
    if style.start >= style.end || (style.flags, style.color) == (0, None) {
        return;
    }
    if let Some(last) = out.last_mut()
        && last.end == style.start
        && (last.flags, last.color) == (style.flags, style.color)
    {
        last.end = style.end;
    } else {
        out.push(style);
    }
}
pub(super) fn normalize(text: &str, spans: &[Span]) -> Box<[Style]> {
    let floor = |index: usize| {
        let mut index = index.min(text.len());
        while !text.is_char_boundary(index) {
            index -= 1;
        }
        index as u32
    };
    let mut edges = Vec::with_capacity(spans.len() * 2);
    for (n, span) in spans.iter().enumerate() {
        let (start, end) = (floor(span.range.start), floor(span.range.end));
        if start < end {
            edges.extend([(start, true, n), (end, false, n)]);
        }
    }
    edges.sort_unstable();
    let mut out = Vec::with_capacity(spans.len());
    let mut active: Vec<usize> = Vec::new();
    let mut start = 0;
    for (end, opens, n) in edges {
        let flags = active.iter().fold(0, |f, &n| f | spans[n].flags());
        let last = active.iter().filter(|&&n| spans[n].color.is_some()).max();
        let color = last.and_then(|&n| spans[n].color);
        append(
            &mut out,
            Style {
                start,
                end,
                flags,
                color,
            },
        );
        start = end;
        if opens {
            active.push(n);
        } else {
            active.retain(|&a| a != n);
        }
    }
    out.into()
}
/// Only what matters for shaping.
pub(super) fn fonts(styles: &[Style]) -> Box<[Style]> {
    let mut out = Vec::new();
    for &style in styles {
        let flags = style.flags & FONT;
        append(
            &mut out,
            Style {
                flags,
                color: None,
                ..style
            },
        );
    }
    out.into()
}
/// Styles within a range, relative to `origin`.
pub(super) fn cut(
    styles: &[Style],
    range: Range<usize>,
    origin: usize,
) -> impl Iterator<Item = Style> {
    let (start, end, origin) = (range.start as u32, range.end as u32, origin as u32);
    let first = styles.partition_point(|s| s.end <= start);
    let inside = styles[first..].iter().take_while(move |s| s.start < end);
    inside.map(move |s| Style {
        start: s.start.max(start) - origin,
        end: s.end.min(end) - origin,
        ..*s
    })
}
pub(super) fn at(styles: &[Style], index: usize) -> Option<&Style> {
    let i = styles.partition_point(|s| s.end as usize <= index);
    styles.get(i).filter(|s| s.start as usize <= index)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overlapping_spans_are_merged() {
        let bold = |range| Span {
            bold: true,
            ..Span::new(range)
        };
        let color = |range, c| Span {
            color: Some([c; 4]),
            ..Span::new(range)
        };
        let style = |start, end, flags, color: Option<u8>| Style {
            start,
            end,
            flags,
            color: color.map(|c| [c; 4]),
        };
        let text = "0123456789é";
        let spans = [
            color(4..99, 1),
            bold(2..6),
            color(5..8, 2),
            Span::new(0..9),
            bold(7..7),
        ];
        let styles = normalize(text, &spans);
        assert_eq!(
            *styles,
            [
                style(2, 4, BOLD, None),
                style(4, 5, BOLD, Some(1)),
                style(5, 6, BOLD, Some(2)),
                style(6, 8, 0, Some(2)),
                style(8, 12, 0, Some(1)),
            ]
        );
        assert_eq!(*fonts(&styles), [style(2, 6, BOLD, None)]);
        let part: Vec<_> = cut(&styles, 5..9, 3).collect();
        assert_eq!(
            part,
            [
                style(2, 3, BOLD, Some(2)),
                style(3, 5, 0, Some(2)),
                style(5, 6, 0, Some(1))
            ]
        );
        assert_eq!(at(&styles, 1), None);
        assert_eq!(at(&styles, 7), Some(&styles[3]));
        // Order and splitting make no difference, ends inside a character are
        // moved and reversed ranges are ignored.
        #[allow(clippy::reversed_empty_ranges)]
        let same = [bold(4..11), bold(2..4), bold(9..3)];
        assert_eq!(normalize(text, &same), normalize(text, &[bold(2..10)]));
    }
}
