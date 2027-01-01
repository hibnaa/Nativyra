//! Markdown text to blocks that can be compared.
use nativyra_ui::{Align, Ink, Paint, Span};
use pulldown_cmark::{Alignment, CodeBlockKind, Event, Options, Parser, Tag, TagEnd};

/// Text with styles.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Rich {
    pub text: String,
    pub spans: Vec<Span>,
}
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Block {
    /// Headings have a level from 1 to 6, paragraphs zero.
    Text {
        level: u8,
        rich: Rich,
    },
    Code {
        language: String,
        text: String,
    },
    /// The first row is the head.
    Table {
        align: Vec<Align>,
        rows: Vec<Vec<Rich>>,
    },
    Quote(Vec<Block>),
    List {
        first: Option<u64>,
        items: Vec<Item>,
    },
    Rule,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Item {
    pub done: Option<bool>,
    pub blocks: Vec<Block>,
}

/// Lists and quotes inside each other. Deeper ones are shown at this level,
/// because every level needs room and stack.
const DEPTH: usize = 12;
/// Largest text of one control.
const LONGEST: usize = 1 << 20;

enum Frame {
    Top,
    Quote,
    List(Option<u64>, Vec<Item>),
    Item(Option<bool>),
    /// Too deep. Its blocks go to the frame around it.
    Flat,
}
struct Builder {
    frames: Vec<(Frame, Vec<Block>)>,
    /// Text that is being collected.
    line: Option<Rich>,
    level: u8,
    /// Styles that began, with their start.
    open: Vec<(usize, Span)>,
    code: Option<(String, String)>,
    table: Option<(Vec<Align>, Vec<Vec<Rich>>)>,
}
impl Builder {
    fn push(&mut self, block: Block) {
        self.flush();
        if let Some(frame) = self.frames.last_mut() {
            frame.1.push(block);
        }
    }
    /// End a paragraph. Items of short lists have none of their own.
    fn flush(&mut self) {
        let Some(mut rich) = self.line.take() else {
            return;
        };
        self.open.clear();
        let end = rich.text.trim_end().len();
        rich.text.truncate(end);
        if rich.text.is_empty() {
            return;
        }
        let level = std::mem::take(&mut self.level);
        if level > 0 {
            let bold = Span {
                bold: true,
                ..Span::new(0..rich.text.len())
            };
            rich.spans.push(bold);
        }
        if let Some(frame) = self.frames.last_mut() {
            frame.1.push(Block::Text { level, rich });
        }
    }
    fn text(&mut self, text: &str, style: Option<Span>) {
        if let Some((_, code)) = &mut self.code {
            code.push_str(text);
            return;
        }
        let line = self.line.get_or_insert_default();
        let start = line.text.len();
        line.text.push_str(text);
        if let Some(style) = style {
            line.spans.push(Span {
                range: start..line.text.len(),
                ..style
            });
        }
    }
    fn begin(&mut self, style: Span) {
        let start = self.line.get_or_insert_default().text.len();
        self.open.push((start, style));
    }
    fn end(&mut self) {
        let (Some((start, style)), Some(line)) = (self.open.pop(), &mut self.line) else {
            return;
        };
        if start < line.text.len() {
            line.spans.push(Span {
                range: start..line.text.len(),
                ..style
            });
        }
    }
    fn enter(&mut self, frame: Frame) {
        self.flush();
        // Items belong to their list, which was let in with them.
        let inner = matches!(frame, Frame::Item(_));
        let flat = match self.frames.last() {
            Some((Frame::Flat, _)) => true,
            _ => !inner && self.frames.len() > DEPTH,
        };
        let frame = if flat { Frame::Flat } else { frame };
        self.frames.push((frame, Vec::new()));
    }
    fn leave(&mut self) {
        self.flush();
        if self.frames.len() < 2 {
            return;
        }
        let Some((frame, blocks)) = self.frames.pop() else {
            return;
        };
        let Some((outer, around)) = self.frames.last_mut() else {
            return;
        };
        match frame {
            Frame::Quote => around.push(Block::Quote(blocks)),
            Frame::List(first, items) => around.push(Block::List { first, items }),
            Frame::Item(done) => match outer {
                Frame::List(_, items) => items.push(Item { done, blocks }),
                _ => around.extend(blocks),
            },
            Frame::Flat | Frame::Top => around.extend(blocks),
        }
    }
    fn start(&mut self, tag: Tag<'_>) {
        let new = || Span::new(0..0);
        match tag {
            Tag::Paragraph => self.flush(),
            Tag::Heading { level, .. } => {
                self.flush();
                self.level = level as u8;
                self.line = Some(Rich::default());
            }
            Tag::BlockQuote(_) => self.enter(Frame::Quote),
            Tag::CodeBlock(kind) => {
                self.flush();
                let language = match &kind {
                    CodeBlockKind::Fenced(info) => info.split([' ', ',', '{']).next(),
                    CodeBlockKind::Indented => None,
                };
                self.code = Some((language.unwrap_or_default().to_owned(), String::new()));
            }
            Tag::List(first) => self.enter(Frame::List(first, Vec::new())),
            Tag::Item => self.enter(Frame::Item(None)),
            Tag::Table(align) => {
                self.flush();
                let align = align.iter().map(|a| match a {
                    Alignment::None | Alignment::Left => Align::Start,
                    Alignment::Center => Align::Center,
                    Alignment::Right => Align::End,
                });
                self.table = Some((align.collect(), Vec::new()));
            }
            Tag::TableHead | Tag::TableRow => {
                if let Some((_, rows)) = &mut self.table {
                    rows.push(Vec::new());
                }
            }
            Tag::TableCell => self.line = Some(Rich::default()),
            Tag::Emphasis => self.begin(Span {
                italic: true,
                ..new()
            }),
            Tag::Strong => self.begin(Span {
                bold: true,
                ..new()
            }),
            Tag::Strikethrough => self.begin(Span {
                strikethrough: true,
                ..new()
            }),
            Tag::Link { dest_url, .. } | Tag::Image { dest_url, .. } => self.begin(Span {
                paint: Some(Paint::ACCENT),
                underline: true,
                link: Some((*dest_url).into()),
                ..new()
            }),
            _ => {}
        }
    }
    fn finish(&mut self, tag: TagEnd) {
        match tag {
            TagEnd::Paragraph | TagEnd::Heading(_) | TagEnd::HtmlBlock => self.flush(),
            TagEnd::BlockQuote(_) | TagEnd::List(_) | TagEnd::Item => self.leave(),
            TagEnd::CodeBlock => {
                if let Some((language, mut text)) = self.code.take() {
                    if text.ends_with('\n') {
                        text.pop();
                    }
                    let mut end = text.len().min(LONGEST);
                    while !text.is_char_boundary(end) {
                        end -= 1;
                    }
                    text.truncate(end);
                    self.push(Block::Code { language, text });
                }
            }
            TagEnd::TableCell => {
                self.open.clear();
                let mut cell = self.line.take().unwrap_or_default();
                let Some((_, rows)) = &mut self.table else {
                    return;
                };
                if rows.len() == 1 && !cell.text.is_empty() {
                    cell.spans.push(Span {
                        bold: true,
                        ..Span::new(0..cell.text.len())
                    });
                }
                if let Some(row) = rows.last_mut() {
                    row.push(cell);
                }
            }
            TagEnd::Table => {
                if let Some((align, rows)) = self.table.take() {
                    self.push(Block::Table { align, rows });
                }
            }
            TagEnd::Emphasis
            | TagEnd::Strong
            | TagEnd::Strikethrough
            | TagEnd::Link
            | TagEnd::Image => self.end(),
            _ => {}
        }
    }
}

pub(crate) fn parse(source: &str) -> Vec<Block> {
    // Controls refuse control characters, which mean nothing here.
    let bad = |c: char| c.is_control() && !matches!(c, '\n' | '\t');
    let clean;
    let source = if source.contains(bad) {
        clean = source
            .replace("\r\n", "\n")
            .replace('\r', "\n")
            .replace(bad, "");
        &clean
    } else {
        source
    };
    let options = Options::ENABLE_TABLES
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_MATH;
    let mut b = Builder {
        frames: vec![(Frame::Top, Vec::new())],
        line: None,
        level: 0,
        open: Vec::new(),
        code: None,
        table: None,
    };
    for event in Parser::new_ext(source, options) {
        match event {
            Event::Start(tag) => b.start(tag),
            Event::End(tag) => b.finish(tag),
            Event::Text(text) | Event::Html(text) | Event::InlineHtml(text) => b.text(&text, None),
            Event::Code(text) => {
                let style = Span {
                    monospace: true,
                    background: Some(Paint(Ink::Foreground, 26)),
                    ..Span::new(0..0)
                };
                b.text(&text, Some(style));
            }
            Event::InlineMath(text) => {
                let style = Span {
                    monospace: true,
                    italic: true,
                    ..Span::new(0..0)
                };
                b.text(&text, Some(style));
            }
            Event::DisplayMath(text) if b.table.is_none() => b.push(Block::Code {
                language: "latex".into(),
                text: text.trim().into(),
            }),
            Event::DisplayMath(text) => b.text(&text, None),
            Event::SoftBreak => b.text(" ", None),
            Event::HardBreak => b.text("\n", None),
            Event::Rule => b.push(Block::Rule),
            Event::TaskListMarker(on) => {
                if let Some((Frame::Item(done), _)) = b.frames.last_mut() {
                    *done = Some(on);
                }
            }
            Event::FootnoteReference(name) => b.text(&format!("[^{name}]"), None),
        }
    }
    while b.frames.len() > 1 {
        b.leave();
    }
    b.flush();
    b.frames.pop().map(|f| f.1).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn only(source: &str) -> Block {
        let mut blocks = parse(source);
        assert_eq!(blocks.len(), 1, "{blocks:?}");
        blocks.remove(0)
    }
    fn rich(source: &str) -> Rich {
        match only(source) {
            Block::Text { rich, .. } => rich,
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn styles_cover_their_words() {
        let r = rich("a **b *c*** ~~d~~ `e` [f](https://x.y) ![g](https://p.q)");
        assert_eq!(r.text, "a b c d e f g");
        let style = |word: &str| {
            let at = r.text.find(word).unwrap();
            let covers = |s: &&Span| s.range.contains(&at);
            let found: Vec<_> = r.spans.iter().filter(covers).collect();
            (
                found.iter().any(|s| s.bold),
                found.iter().any(|s| s.italic),
                found.iter().any(|s| s.strikethrough),
                found.iter().any(|s| s.monospace && s.background.is_some()),
                found.iter().find_map(|s| s.link.as_deref()),
            )
        };
        assert_eq!(style("a"), (false, false, false, false, None));
        assert_eq!(style("b"), (true, false, false, false, None));
        assert_eq!(style("c"), (true, true, false, false, None));
        assert_eq!(style("d"), (false, false, true, false, None));
        assert_eq!(style("e"), (false, false, false, true, None));
        assert_eq!(style("f").4, Some("https://x.y"));
        assert_eq!(style("g").4, Some("https://p.q"));
    }
    #[test]
    fn blocks_keep_their_structure() {
        let source = "# Title\n\ntext\nmore  \nline\n\n- [x] done\n- [ ] open\n\n  second\n\n3. three\n   > quoted\n\n---\n\n```rust ignore\nfn a() {}\n\n```\n";
        let blocks = parse(source);
        let text = |b: &Block| match b {
            Block::Text { level, rich } => (*level, rich.text.clone()),
            other => panic!("{other:?}"),
        };
        assert_eq!(text(&blocks[0]), (1, "Title".into()));
        assert_eq!(text(&blocks[1]), (0, "text more\nline".into()));
        let Block::List { first: None, items } = &blocks[2] else {
            panic!("{blocks:?}")
        };
        assert_eq!((items[0].done, items[1].done), (Some(true), Some(false)));
        assert_eq!(text(&items[1].blocks[1]).1, "second");
        let Block::List {
            first: Some(3),
            items,
        } = &blocks[3]
        else {
            panic!("{blocks:?}")
        };
        assert_eq!(text(&items[0].blocks[0]).1, "three");
        assert!(matches!(&items[0].blocks[1], Block::Quote(q) if text(&q[0]).1 == "quoted"));
        assert_eq!(blocks[4], Block::Rule);
        let code = Block::Code {
            language: "rust".into(),
            text: "fn a() {}\n".into(),
        };
        assert_eq!(blocks[5..], [code]);
    }
    #[test]
    fn tables_formulas_and_html() {
        let Block::Table { align, rows } = only("|a|b|\n|-|-:|\n|1|**2**|\n|3|\n") else {
            panic!()
        };
        assert_eq!(align, [Align::Start, Align::End]);
        let cells: Vec<Vec<&str>> = (rows.iter())
            .map(|r| r.iter().map(|c| c.text.as_str()).collect())
            .collect();
        assert_eq!(cells, [["a", "b"], ["1", "2"], ["3", ""]]);
        assert!(rows[1][1].spans[0].bold);
        assert_eq!(rich("so $a_b$ is").text, "so a_b is");
        assert_eq!(rich("costs $5 and $6").text, "costs $5 and $6");
        let math = Block::Code {
            language: "latex".into(),
            text: "x^2".into(),
        };
        assert_eq!(parse("sum\n$$\nx^2\n$$")[1], math);
        assert_eq!(rich("<b onclick=x>hi</b>").text, "<b onclick=x>hi</b>");
    }
    #[test]
    fn unfinished_and_hostile_text_is_fine() {
        let source =
            "# A\n\n1. **b** `c`\n\n|x|y|\n|-|-|\n|1|2|\n\n> - q\n\n```py\nprint('ş')\n```\n[l](u)";
        for (end, _) in source.char_indices() {
            parse(&source[..end]);
        }
        fn depth(blocks: &[Block]) -> usize {
            let inner = blocks.iter().map(|b| match b {
                Block::Quote(q) => 1 + depth(q),
                Block::List { items, .. } => {
                    1 + items.iter().map(|i| depth(&i.blocks)).max().unwrap_or(0)
                }
                _ => 0,
            });
            inner.max().unwrap_or(0)
        }
        let deep = parse(&format!("{} end", "> ".repeat(20_000)));
        assert!((6..=DEPTH + 1).contains(&depth(&deep)));
        let nested: String = (0..60)
            .map(|i| format!("{}- {i}\n", "  ".repeat(i)))
            .collect();
        let nested = parse(&nested);
        assert!(depth(&nested) <= DEPTH + 1 && format!("{nested:?}").contains("\"59\""));
        assert_eq!(rich("a\u{7}b\u{1b}[0m\r\nc").text, "ab[0m c");
    }
}
