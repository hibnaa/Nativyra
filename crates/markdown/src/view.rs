//! Blocks as controls, of which a new text replaces as few as possible.
use crate::{
    highlight::{Token, highlight},
    model::{Block, Item, Rich, parse},
};
use nativyra_ui::{
    Align, Display, Edges, Event, GridTrack, Id, Ink, Kind, Layout, Length, Look, Paint, Place,
    Rect, Span, Style as Button, Theme, Ui,
};
use std::sync::Arc;

/// Colors of code.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    pub keyword: Paint,
    /// String literals.
    pub text: Paint,
    pub number: Paint,
    pub comment: Paint,
    pub added: Paint,
    pub removed: Paint,
}
impl Palette {
    pub const DARK: Self = Self {
        keyword: Paint(Ink::Rgb(0xc3a6ff), 255),
        text: Paint(Ink::Rgb(0xa5d6a0), 255),
        number: Paint(Ink::Rgb(0xf5b57f), 255),
        comment: Paint::MUTED,
        added: Paint(Ink::Rgb(0x8fd694), 255),
        removed: Paint(Ink::Rgb(0xff9d9d), 255),
    };
    pub const LIGHT: Self = Self {
        keyword: Paint(Ink::Rgb(0x6f2dbd), 255),
        text: Paint(Ink::Rgb(0x1a6330), 255),
        number: Paint(Ink::Rgb(0x8f4100), 255),
        comment: Paint::MUTED,
        added: Paint(Ink::Rgb(0x1a6330), 255),
        removed: Paint(Ink::Rgb(0xa61b1b), 255),
    };
    /// The one that is readable on the background of a theme.
    pub fn of(theme: &Theme) -> Self {
        let part = |shift: u32, weight: u32| (theme.background >> shift & 255) * weight;
        let light = part(16, 299) + part(8, 587) + part(0, 114);
        if light > 128_000 {
            Self::LIGHT
        } else {
            Self::DARK
        }
    }
    fn paint(&self, token: Token) -> Paint {
        match token {
            Token::Keyword => self.keyword,
            Token::Text => self.text,
            Token::Number => self.number,
            Token::Comment => self.comment,
            Token::Added => self.added,
            Token::Removed => self.removed,
        }
    }
}

/// Look and words of a [`Markdown`].
#[derive(Clone, Debug, PartialEq)]
pub struct Style {
    /// Of paragraphs. Headings and code follow it.
    pub size: f32,
    /// Between blocks.
    pub gap: f32,
    pub palette: Palette,
    /// Button that copies code.
    pub copy: String,
}
impl Style {
    pub fn new(theme: &Theme) -> Self {
        Self {
            size: 14.,
            gap: 10.,
            palette: Palette::of(theme),
            copy: "Copy".into(),
        }
    }
}

/// What the user did in a [`Markdown`].
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum MarkdownEvent {
    /// A link was chosen. Its address comes from the text and can be anything,
    /// so check it before use. `Window::open_address` of the desktop does.
    Link(Arc<str>),
    /// Code was put on the clipboard.
    Copied,
}

/// Markdown in a group. Setting a longer text again and again, while it
/// arrives, changes only the last block.
///
/// ```
/// use nativyra_markdown::{Markdown, Style};
/// use nativyra_ui::*;
/// let mut ui = Ui::default();
/// let page = ui.group(Rect::default());
/// ui.set_layout(page, Some(Layout::column(0.)));
/// let style = Style::new(&ui.theme);
/// let mut answer = Markdown::new(&mut ui, page, style);
/// answer.set(&mut ui, "Some **bold");
/// answer.set(&mut ui, "Some **bold** text and `code`");
/// while let Some(event) = ui.next_event() {
///     if let Some(event) = answer.control(&mut ui, &event) {
///         println!("{event:?}");
///     }
/// }
/// ```
pub struct Markdown {
    group: Id,
    source: String,
    style: Style,
    views: Vec<View>,
}
struct View {
    block: Block,
    /// Everything of the block is in here.
    id: Id,
    parts: Parts,
}
enum Parts {
    Text,
    Code { name: Id, text: Id, copy: Id },
    Table { cells: Vec<Vec<Id>> },
    Quote { group: Id, inner: Vec<View> },
    List { items: Vec<Row> },
    Rule,
}
struct Row {
    group: Id,
    inner: Vec<View>,
}

impl Markdown {
    /// An empty one in a group with a layout, which gets a column as its last
    /// child.
    pub fn new(ui: &mut Ui, parent: Id, style: Style) -> Self {
        let group = column(ui, parent, style.gap);
        Self {
            group,
            source: String::new(),
            style,
            views: Vec::new(),
        }
    }
    /// Removing it disposes of everything.
    pub fn group(&self) -> Id {
        self.group
    }
    pub fn source(&self) -> &str {
        &self.source
    }
    /// Show this text. A selection survives in blocks that stay the same.
    /// Returns whether anything changed.
    pub fn set(&mut self, ui: &mut Ui, source: &str) -> bool {
        if self.source == source {
            return false;
        }
        source.clone_into(&mut self.source);
        let blocks = parse(source);
        sync(ui, self.group, &mut self.views, blocks, &self.style);
        true
    }
    /// For example with other colors after the theme changed.
    pub fn set_style(&mut self, ui: &mut Ui, style: Style) {
        if self.style == style {
            return;
        }
        self.style = style;
        for view in self.views.drain(..) {
            ui.remove(view.id);
        }
        ui.adjust(self.group, |l| l.gap = (self.style.gap, self.style.gap));
        let blocks = parse(&self.source);
        sync(ui, self.group, &mut self.views, blocks, &self.style);
    }
    /// Pass every event of the Ui here. Those of other controls give None.
    pub fn control(&self, ui: &mut Ui, event: &Event) -> Option<MarkdownEvent> {
        match event {
            Event::Followed { id, link } => {
                let mine = ui.path(*id).any(|id| id == self.group);
                mine.then(|| MarkdownEvent::Link(link.clone()))
            }
            Event::Activated(id) => {
                let code = code_of(&self.views, *id)?;
                ui.copy(code);
                Some(MarkdownEvent::Copied)
            }
            _ => None,
        }
    }
}

fn code_of(views: &[View], button: Id) -> Option<&str> {
    views
        .iter()
        .find_map(|view| match (&view.parts, &view.block) {
            (Parts::Code { copy, .. }, Block::Code { text, .. }) if *copy == button => {
                Some(text.as_str())
            }
            (Parts::Quote { inner, .. }, _) => code_of(inner, button),
            (Parts::List { items }, _) => items.iter().find_map(|i| code_of(&i.inner, button)),
            _ => None,
        })
}

/// Make the views show these blocks.
fn sync(ui: &mut Ui, parent: Id, views: &mut Vec<View>, blocks: Vec<Block>, style: &Style) {
    let count = blocks.len();
    for (i, block) in blocks.into_iter().enumerate() {
        if let Some(view) = views.get_mut(i) {
            if view.block == block || update(ui, view, &block, style) {
                view.block = block;
                continue;
            }
            // Later controls cannot be put in front of others.
            for view in views.drain(i..) {
                ui.remove(view.id);
            }
        }
        views.push(create(ui, parent, block, style));
    }
    for view in views.drain(count..) {
        ui.remove(view.id);
    }
}
/// Change controls to a similar block. Returns false when it is another kind.
fn update(ui: &mut Ui, view: &mut View, new: &Block, style: &Style) -> bool {
    match (&mut view.parts, &view.block, new) {
        (Parts::Text, Block::Text { level: old, .. }, Block::Text { level, rich }) => {
            if old != level {
                return false;
            }
            fill(ui, view.id, rich);
            if *level > 0 {
                ui.set_name(view.id, rich.text.as_str());
            }
            true
        }
        (
            Parts::Code { name, text: id, .. },
            Block::Code { .. },
            Block::Code { language, text },
        ) => {
            ui.set_text(*name, language);
            ui.set_text(*id, text);
            ui.set_spans(*id, colors(language, text, style));
            true
        }
        (Parts::Table { cells }, Block::Table { align: old, .. }, Block::Table { align, rows }) => {
            if old != align || rows.len() < cells.len() {
                return false;
            }
            for (ids, row) in cells.iter().zip(rows) {
                for (&id, rich) in ids.iter().zip(row) {
                    fill(ui, id, rich);
                }
            }
            for row in &rows[cells.len()..] {
                cells.push(table_row(ui, view.id, cells.len(), align, row, style));
            }
            ui.adjust(view.id, |l| l.columns = tracks(rows));
            true
        }
        (Parts::Quote { group, inner }, _, Block::Quote(blocks)) => {
            sync(ui, *group, inner, blocks.clone(), style);
            true
        }
        (
            Parts::List { items: rows },
            Block::List {
                first: old,
                items: before,
            },
            Block::List { first, items },
        ) => {
            let same = before.iter().zip(items).all(|(a, b)| a.done == b.done);
            if old != first || !same || items.len() < rows.len() {
                return false;
            }
            for (row, item) in rows.iter_mut().zip(items) {
                sync(ui, row.group, &mut row.inner, item.blocks.clone(), style);
            }
            for (i, item) in items.iter().enumerate().skip(rows.len()) {
                rows.push(list_row(ui, view.id, *first, i, item, style));
            }
            true
        }
        _ => false,
    }
}
fn create(ui: &mut Ui, parent: Id, block: Block, style: &Style) -> View {
    let (id, parts) = match &block {
        Block::Text { level, rich } => {
            let bigger = [1., 1.55, 1.3, 1.15, 1.05, 1., 1.][usize::from(*level).min(6)];
            let id = text(ui, parent, rich, style.size * bigger);
            if *level > 0 {
                ui.set_kind(id, Kind::Heading);
                ui.set_name(id, rich.text.as_str());
            }
            (id, Parts::Text)
        }
        Block::Code {
            language,
            text: code,
        } => {
            let id = panel(ui, parent, Paint(Ink::Foreground, 14), 8.);
            let edges = Edges {
                start: 12.,
                top: 4.,
                end: 6.,
                bottom: 10.,
            };
            ui.set_layout(
                id,
                Some(Layout {
                    padding: edges,
                    ..Layout::column(2.)
                }),
            );
            let head = ui.group(Rect::default());
            put(ui, head, id, Layout::row(8.));
            let name = ui.label(language.as_str(), style.size * 0.85, Align::Start);
            put(ui, name, head, Layout::grow());
            let copy = ui.button(style.copy.as_str(), Button::Flat);
            ui.set_font(copy, style.size * 0.85, Align::Center, true);
            put(ui, copy, head, Layout::default());
            let rich = Rich {
                text: code.clone(),
                spans: colors(language, code, style),
            };
            let text = text(ui, id, &rich, style.size * 0.93);
            (id, Parts::Code { name, text, copy })
        }
        Block::Table { align, rows } => {
            let id = panel(ui, parent, Paint(Ink::Foreground, 0), 6.);
            let border = Some((1., Paint(Ink::Foreground, 50)));
            ui.set_look(
                id,
                Look {
                    border,
                    ..Default::default()
                },
            );
            let layout = Layout {
                display: Display::Grid,
                columns: tracks(rows),
                padding: Edges::all(1.),
                ..Default::default()
            };
            ui.set_layout(id, Some(layout));
            let rows = rows.iter().enumerate();
            let cells = rows.map(|(i, row)| table_row(ui, id, i, align, row, style));
            let cells = cells.collect();
            (id, Parts::Table { cells })
        }
        Block::Quote(blocks) => {
            let id = ui.group(Rect::default());
            put(
                ui,
                id,
                parent,
                Layout {
                    gap: (12., 0.),
                    ..Default::default()
                },
            );
            let bar = panel(ui, id, Paint(Ink::Accent, 160), 1.5);
            ui.set_layout(
                bar,
                Some(Layout {
                    width: Length::Px(3.),
                    shrink: 0.,
                    ..Default::default()
                }),
            );
            let group = beside(ui, id, style);
            let mut inner = Vec::new();
            sync(ui, group, &mut inner, blocks.clone(), style);
            (id, Parts::Quote { group, inner })
        }
        Block::List { first, items } => {
            let id = column(ui, parent, style.gap * 0.5);
            ui.set_kind(id, Kind::List);
            let rows = items.iter().enumerate();
            let items = rows.map(|(i, item)| list_row(ui, id, *first, i, item, style));
            let items = items.collect();
            (id, Parts::List { items })
        }
        Block::Rule => {
            let id = panel(ui, parent, Paint(Ink::Foreground, 50), 0.);
            ui.set_kind(id, Kind::Separator);
            ui.set_layout(
                id,
                Some(Layout {
                    height: Length::Px(1.),
                    shrink: 0.,
                    ..Default::default()
                }),
            );
            (id, Parts::Rule)
        }
    };
    View { block, id, parts }
}

fn put(ui: &mut Ui, id: Id, parent: Id, layout: Layout) {
    ui.set_parent(id, Some(parent));
    ui.set_layout(id, Some(layout));
}
fn panel(ui: &mut Ui, parent: Id, paint: Paint, radius: f32) -> Id {
    let id = ui.panel(Rect::default(), paint, radius);
    ui.set_parent(id, Some(parent));
    id
}
fn column(ui: &mut Ui, parent: Id, gap: f32) -> Id {
    let id = ui.group(Rect::default());
    put(
        ui,
        id,
        parent,
        Layout {
            shrink: 0.,
            ..Layout::column(gap)
        },
    );
    id
}
/// Column that takes what a marker leaves of a row.
fn beside(ui: &mut Ui, row: Id, style: &Style) -> Id {
    let id = column(ui, row, style.gap);
    ui.adjust(id, |l| {
        (l.grow, l.shrink) = (1., 1.);
        (l.basis, l.min_width) = (Length::Px(0.), Some(0.));
    });
    id
}
fn text(ui: &mut Ui, parent: Id, rich: &Rich, size: f32) -> Id {
    // The model leaves nothing that a text refuses but its length.
    let id = match ui.rich_text(&rich.text, rich.spans.clone()) {
        Some(id) => id,
        None => ui.label("…", size, Align::Start),
    };
    ui.set_font(id, size, Align::Start, true);
    put(
        ui,
        id,
        parent,
        Layout {
            shrink: 0.,
            ..Default::default()
        },
    );
    id
}
fn fill(ui: &mut Ui, id: Id, rich: &Rich) {
    ui.set_text(id, &rich.text);
    ui.set_spans(id, rich.spans.clone());
}
fn colors(language: &str, text: &str, style: &Style) -> Vec<Span> {
    let whole = Span {
        monospace: true,
        ..Span::new(0..text.len())
    };
    let parts = highlight(language, text).into_iter();
    let parts = parts.map(|(range, token)| Span {
        paint: Some(style.palette.paint(token)),
        ..Span::new(range)
    });
    std::iter::once(whole).chain(parts).collect()
}
/// Columns share the width by the length of their texts.
fn tracks(rows: &[Vec<Rich>]) -> Vec<GridTrack> {
    let count = rows.first().map_or(0, Vec::len);
    let longest = |i: usize| {
        let cells = rows.iter().filter_map(|row| row.get(i));
        cells
            .map(|c| c.text.chars().take(40).count())
            .max()
            .unwrap_or(0)
    };
    let share = |i| GridTrack::Fraction(longest(i).max(5) as f32);
    (0..count).map(share).collect()
}
fn table_row(
    ui: &mut Ui,
    table: Id,
    index: usize,
    align: &[Align],
    row: &[Rich],
    style: &Style,
) -> Vec<Id> {
    let tint = match index {
        0 => 28,
        i if i % 2 == 0 => 10,
        _ => 0,
    };
    let mut cells = Vec::with_capacity(row.len());
    for (i, rich) in row.iter().enumerate() {
        let cell = panel(ui, table, Paint(Ink::Foreground, tint), 0.);
        ui.set_layout(
            cell,
            Some(Layout {
                padding: Edges::xy(10., 5.),
                ..Layout::stack()
            }),
        );
        let id = text(ui, cell, rich, style.size);
        let place = match align.get(i) {
            Some(Align::Center) => Place::Center,
            Some(Align::End) => Place::End,
            _ => Place::Start,
        };
        ui.adjust(id, |l| {
            (l.justify_self, l.align_self) = (place, Some(Place::Start))
        });
        cells.push(id);
    }
    cells
}
fn list_row(
    ui: &mut Ui,
    list: Id,
    first: Option<u64>,
    index: usize,
    item: &Item,
    style: &Style,
) -> Row {
    let id = ui.group(Rect::default());
    ui.set_kind(id, Kind::Row { selected: false });
    put(
        ui,
        id,
        list,
        Layout {
            gap: (8., 0.),
            align: Place::Start,
            ..Default::default()
        },
    );
    let marker = match (item.done, first) {
        (Some(true), _) => "✓".to_owned(),
        (Some(false), _) => "○".to_owned(),
        (None, Some(first)) => format!("{}.", first.saturating_add(index as u64)),
        (None, None) => "•".to_owned(),
    };
    let marker = ui.label(marker, style.size, Align::End);
    let width = Some(style.size * 1.2);
    put(
        ui,
        marker,
        id,
        Layout {
            min_width: width,
            shrink: 0.,
            ..Default::default()
        },
    );
    let group = beside(ui, id, style);
    let mut inner = Vec::new();
    sync(ui, group, &mut inner, item.blocks.clone(), style);
    Row { group, inner }
}
