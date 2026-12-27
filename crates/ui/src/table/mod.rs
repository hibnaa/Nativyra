//! Virtual table: sortable and resizable columns, any number of selected rows,
//! scroll bars in both directions and editing in place. The model stays with
//! the application, which fills visible rows on demand.
//!
//! Rows are known by a key instead of their position, see [`RowKeys`]. The
//! selection, the current row, an open editor and the controls of visible rows
//! belong to keys, so they stay with their row when the application sorts,
//! filters or changes its data.
use super::{
    semantics::{Area, Marks},
    *,
};
use nativyra_layout::{Axis, Stack, Track};
use std::{
    collections::VecDeque,
    ops::{Range, RangeInclusive},
    sync::Arc,
};

mod heights;
mod input;
mod keys;
mod select;
#[cfg(test)]
mod tests;
use heights::Heights;
use keys::KeySet;
pub use keys::RowKeys;
pub use select::SelectionMode;

#[derive(Clone, Debug)]
pub struct Column {
    pub title: String,
    pub track: Track,
    pub align: Align,
    /// A header that cannot be activated is a plain label.
    pub sortable: bool,
    /// Width that the user or application chose instead of the track's.
    width: Option<f32>,
    /// Widths the user can choose.
    limits: Option<(f32, f32)>,
    pinned: bool,
    editable: bool,
}
impl Column {
    pub fn new(title: impl Into<String>, track: Track) -> Self {
        Self {
            title: title.into(),
            track,
            align: Align::Start,
            sortable: true,
            width: None,
            limits: None,
            pinned: false,
            editable: false,
        }
    }
    pub fn aligned(mut self, align: Align) -> Self {
        self.align = align;
        self
    }
    pub fn fixed_order(mut self) -> Self {
        self.sortable = false;
        self
    }
    /// Let the user drag the end of the header to a width inside these limits.
    /// A double click there fits the visible content.
    pub fn resizable(mut self, widths: RangeInclusive<f32>) -> Self {
        let least = widths.start().max(8.);
        self.limits = Some((least, widths.end().max(least)));
        self
    }
    /// Keep the column in view while the others scroll. Pinned columns come
    /// before all others. Their rows need [`Table::show`].
    pub fn pinned(mut self) -> Self {
        self.pinned = true;
        self
    }
    /// Report [`TableChange::Edit`] when the user wants to edit a cell. Adds
    /// a current cell that the arrow keys move.
    pub fn editable(mut self) -> Self {
        self.editable = true;
        self
    }
    fn track(&self) -> Track {
        let fixed = self.width.and_then(|w| Track::new(w, w, 0.));
        fixed.unwrap_or(self.track)
    }
    fn fit(&self, width: f32) -> f32 {
        let (least, most) = self.limits.unwrap_or((0., f32::INFINITY));
        width.max(least).min(most)
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TableEvent {
    Row(usize),
    Header(usize),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Up,
    Down,
    PageUp,
    PageDown,
    First,
    Last,
}
/// What the user did to a table, see [`Table::next_change`].
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum TableChange {
    /// Other rows are selected, or another one is current.
    Selection,
    /// The header shows this order already. Sort the data and pass the new
    /// order to [`Table::set_rows`].
    Sort { column: usize, descending: bool },
    /// A column has another width now.
    Resized { column: usize, width: f32 },
    /// Double click or Enter on a row.
    Open { key: u64 },
    /// Answer with [`Table::edit`] and the text to change.
    Edit { key: u64, column: usize },
    /// Store the text and call [`Table::refresh`].
    Edited {
        key: u64,
        column: usize,
        text: String,
    },
    /// Ctrl+C. [`Table::copy_text`] helps with the answer.
    Copy,
}
/// Content of one row, filled by the application.
#[derive(Default)]
pub struct RowContent {
    /// Complete accessible description of the row.
    pub name: String,
    pub pieces: Vec<Piece>,
    /// Accessible text of each column. Missing or empty entries are read from
    /// the text pieces in that column.
    pub cells: Vec<String>,
}
/// The row that a cell is needed for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Row {
    /// Position among all rows of the table.
    pub index: usize,
    pub key: u64,
}
/// One cell to fill, see [`Table::show`]. Nothing is drawn outside of it.
pub struct Cell<'a> {
    area: Rect,
    align: Align,
    pieces: &'a mut Vec<Piece>,
    name: String,
}
impl Cell<'_> {
    /// Room for content, relative to the row like all pieces.
    pub fn area(&self) -> Rect {
        self.area
    }
    /// Text of the usual size, aligned like the column.
    pub fn text(&mut self, text: impl Into<String>) {
        self.styled(text, SIZE, Paint::TEXT);
    }
    pub fn styled(&mut self, text: impl Into<String>, size: f32, paint: Paint) {
        let piece = Piece::text(self.area, text, size, paint).aligned(self.align);
        self.pieces.push(piece);
    }
    pub fn piece(&mut self, piece: Piece) {
        self.pieces.push(piece);
    }
    /// Accessible text, if it is not the one that is drawn.
    pub fn describe(&mut self, name: impl Into<String>) {
        self.name = name.into();
    }
}

/// A cell being edited.
struct Editing {
    key: u64,
    column: usize,
    field: Id,
    /// Its cell is scrolled out of view.
    away: bool,
    /// The field gets the focus when it is placed.
    enter: bool,
}

/// See the [module](self) for how rows are identified. A table for data that
/// the user can work with:
///
/// ```
/// # use nativyra_ui::*;
/// # use nativyra_layout::Track;
/// # let mut ui = Ui::default();
/// let files = ["b.txt", "a.txt", "c.txt"];
/// let mut table = Table::new(&mut ui, None, 24.).unwrap();
/// table.set_mode(&mut ui, SelectionMode::Multiple);
/// table.set_columns(&mut ui, vec![Column::new("Name", Track::FLEX).resizable(60. ..=900.)]);
/// table.layout(&mut ui, Rect::new(0., 0., 300., 200.));
/// // Sorted by name. The keys are indices into `files`.
/// table.set_rows(vec![1u32, 0, 2]);
/// table.show(&mut ui, |row, _column, cell| cell.text(files[row.key as usize]));
/// table.select_key(1);
/// assert_eq!((table.selected(), table.is_selected(1)), (Some(0), true));
/// ```
///
/// Forward input of the window to [`control`](Self::control),
/// [`key`](Self::key), [`scroll`](Self::scroll),
/// [`scroll_sideways`](Self::scroll_sideways), [`drag_to`](Self::drag_to) and
/// [`release`](Self::release), handle [`next_change`](Self::next_change), and
/// call [`show`](Self::show) afterwards.
pub struct Table {
    group: Id,
    /// Clips the headers of columns that scroll.
    strip: Id,
    columns: Vec<Column>,
    /// Headers and their handles exist only for visible columns.
    heads: Vec<Option<Head>>,
    list: VirtualList,
    bar: Scrollbar,
    side: Scrollbar,
    /// Check box that selects all rows.
    all: Option<Id>,
    /// Place of the whole table in the window.
    bounds: Rect,
    /// Places of all columns in reading direction, before scrolling.
    places: Vec<Rect>,
    /// Columns that scroll, from start to end.
    flow: Vec<usize>,
    /// Width of the check boxes and pinned columns, and of everything.
    fixed: f32,
    width: f32,
    /// Places of all columns in the rows on screen.
    cells: Vec<Rect>,
    rows: Rect,
    height: f32,
    keys: RowKeys,
    heights: Heights,
    offset: f64,
    across: f64,
    mode: SelectionMode,
    selection: KeySet,
    /// Selected rows on display, None until counted again.
    chosen: Option<usize>,
    /// The row that keys move from, with its position.
    current: Option<(u64, usize)>,
    /// Where a range begins that Shift extends.
    anchor: Option<(u64, usize)>,
    /// Column of the current cell.
    column: usize,
    sort: Option<(usize, bool)>,
    /// Column being resized, and the distance from the pointer to its end.
    grab: Option<(usize, f32)>,
    /// Column to fit once its texts are measured.
    fitting: Option<usize>,
    editing: Option<Editing>,
    changes: VecDeque<TableChange>,
    /// Counts what makes the content of all rows out of date.
    version: u64,
    /// Rows with content from `show`, and its version.
    filled: tree::IdMap<u64>,
    /// Columns in rows filled by `show`, and all of them for `draw`.
    shown: Arc<[Area]>,
    areas: Arc<[Area]>,
}
#[derive(Clone, Copy)]
struct Head {
    id: Id,
    /// Handle for the width.
    grip: Option<Id>,
}
const HEADER: f32 = 28.;
const BAR: f32 = 14.;
/// Space between a column edge and its text.
const PAD: f32 = 8.;
/// Width of the check boxes.
pub(super) const CHECK: f32 = 32.;
/// Text size of headers and cells.
const TITLE: f32 = 12.;
const SIZE: f32 = 13.;
/// Reach of the handle on both sides of a column's end.
const GRIP: f32 = 4.;
/// More columns would not fit into the identities of cells.
const COLUMNS: usize = 60_000;
/// A row needs some height to be clicked, and not more than any screen.
const HEIGHTS: (f32, f32) = (4., 4096.);

/// Text area of a cell.
fn padded(c: Rect) -> Rect {
    Rect::new(c.x + PAD, c.y, (c.w - 2. * PAD).max(0.), c.h)
}

impl Table {
    pub fn new(ui: &mut Ui, parent: Option<Id>, height: f32) -> Option<Self> {
        let group = ui.group(Rect::default());
        ui.set_parent(group, parent);
        let Some(list) = VirtualList::new(ui, height, 1) else {
            ui.remove(group);
            return None;
        };
        let list = list.with_style(Style::Flat);
        ui.set_parent(list.group(), Some(group));
        ui.set_kind(list.group(), Kind::TableRows);
        let strip = ui.group(Rect::default());
        ui.set_parent(strip, Some(group));
        ui.set_kind(strip, Kind::Plain);
        let bar = Scrollbar::new(ui);
        ui.set_parent(bar.id(), Some(group));
        let side = Scrollbar::along(ui, Axis::Horizontal);
        ui.set_parent(side.id(), Some(group));
        Some(Self {
            group,
            strip,
            columns: Vec::new(),
            heads: Vec::new(),
            list,
            bar,
            side,
            all: None,
            bounds: Rect::default(),
            places: Vec::new(),
            flow: Vec::new(),
            fixed: 0.,
            width: 0.,
            cells: Vec::new(),
            rows: Rect::default(),
            height,
            keys: RowKeys::from(0),
            heights: Heights::new(height),
            offset: 0.,
            across: 0.,
            mode: SelectionMode::Single,
            selection: KeySet::default(),
            chosen: Some(0),
            current: None,
            anchor: None,
            column: 0,
            sort: None,
            grab: None,
            fitting: None,
            editing: None,
            changes: VecDeque::new(),
            version: 0,
            filled: Default::default(),
            shown: [].into(),
            areas: [].into(),
        })
    }
    /// Group of the whole table, for example to name it.
    pub fn id(&self) -> Id {
        self.group
    }
    /// Control that has the focus for all rows, see [`set_mode`](Self::set_mode).
    pub fn body(&self) -> Id {
        self.list.group()
    }

    // Columns

    /// Replace all columns, for example after a language change. Follow with
    /// `layout` and `draw` or `show`. At most 60,000 are used.
    pub fn set_columns(&mut self, ui: &mut Ui, mut columns: Vec<Column>) {
        for head in std::mem::take(&mut self.heads).into_iter().flatten() {
            Self::drop_head(ui, head);
        }
        self.cancel_edit(ui);
        columns.truncate(COLUMNS);
        self.heads.resize(columns.len(), None);
        self.columns = columns;
        self.column = 0;
        self.grab = None;
        self.fitting = None;
        self.places.clear();
        self.cells.clear();
        self.flow.clear();
        self.version += 1;
    }
    pub fn columns(&self) -> &[Column] {
        &self.columns
    }
    fn drop_head(ui: &mut Ui, head: Head) {
        ui.remove(head.id);
        if let Some(grip) = head.grip {
            ui.remove(grip);
        }
    }
    /// Give a column a width inside its limits, or its own track with None.
    /// Follow with `draw` or `show`. Returns false when nothing changed.
    pub fn set_width(&mut self, ui: &mut Ui, column: usize, width: Option<f32>) -> bool {
        let Some(c) = self.columns.get_mut(column) else {
            return false;
        };
        let width = width.filter(|w| w.is_finite()).map(|w| c.fit(w.max(0.)));
        if std::mem::replace(&mut c.width, width) == width {
            return false;
        }
        self.arrange(ui);
        true
    }
    /// Current width of a column.
    pub fn width(&self, column: usize) -> Option<f32> {
        self.places.get(column).map(|c| c.w)
    }
    /// Give a column the width of its header and visible cells, as far as its
    /// limits allow. Takes effect with an event for [`control`](Self::control)
    /// after the next frame.
    pub fn fit_column(&mut self, ui: &mut Ui, column: usize) -> bool {
        let Some(c) = self.columns.get(column) else {
            return false;
        };
        // Room for the arrow of a sorted column.
        let mut texts = vec![(format!("{} ▾", c.title), TITLE)];
        let area = self.cells[column];
        for (_, id) in self.list.rows() {
            for piece in ui.pieces(id) {
                if let Piece::Text {
                    rect, text, size, ..
                } = piece
                    && (area.x..area.x + area.w).contains(&(rect.x + rect.w * 0.5))
                {
                    texts.push((text.clone(), *size));
                }
            }
        }
        self.fitting = Some(column);
        ui.measure_texts(self.group, texts);
        true
    }
    /// Column and direction shown in the header, true for descending.
    pub fn set_sort(&mut self, ui: &mut Ui, sort: Option<(usize, bool)>) {
        self.sort = sort;
        self.draw_header(ui);
    }
    pub fn sort(&self) -> Option<(usize, bool)> {
        self.sort
    }

    // Geometry

    pub fn layout(&mut self, ui: &mut Ui, bounds: Rect) {
        self.bounds = bounds;
        ui.set_bounds(self.group, bounds);
        self.arrange(ui);
    }
    fn header(&self) -> f32 {
        if self.columns.iter().all(|c| c.title.is_empty()) {
            0.
        } else {
            HEADER
        }
    }
    /// Place all columns and find out how much there is to scroll.
    fn arrange(&mut self, ui: &mut Ui) {
        let (bounds, header) = (self.bounds, self.header());
        let checks = if self.all.is_some() { CHECK } else { 0. };
        let w = (bounds.w - BAR).max(0.);
        // Pinned columns first.
        let mut order: Vec<usize> = (0..self.columns.len()).collect();
        order.sort_by_key(|&i| !self.columns[i].pinned);
        let tracks: Vec<Track> = order.iter().map(|&i| self.columns[i].track()).collect();
        let line = Rect::new(checks, 0., (w - checks).max(0.), self.height);
        let mut stack = Stack::default();
        let placed = stack.arrange(line, Axis::Horizontal, 0., &tracks);
        let mut places = vec![Rect::default(); self.columns.len()];
        (self.fixed, self.width) = (checks, checks);
        self.flow.clear();
        for (&i, &r) in order.iter().zip(placed) {
            places[i] = r;
            self.width = r.x + r.w;
            if self.columns[i].pinned {
                self.fixed = self.width;
            } else {
                self.flow.push(i);
            }
        }
        // Rounding of flexible tracks must not bring up a scroll bar.
        if self.width <= w + 0.5 {
            self.width = self.width.min(w);
        }
        let below = if self.width > w { BAR } else { 0. };
        let rows = Rect::new(0., header, w, (bounds.h - header - below).max(0.));
        self.rows = ui.inside(bounds, rows);
        if places != self.places {
            self.places = places;
            self.version += 1;
        }
        self.scroll_to(self.offset);
        self.across = self.across.clamp(0., self.reach());
        self.place_columns(ui);
    }
    /// Put columns where they are after scrolling sideways.
    fn place_columns(&mut self, ui: &mut Ui) {
        let shift = self.across as f32;
        let columns = self.columns.iter().zip(&self.places);
        self.cells = columns
            .map(|(c, r)| Rect::new(if c.pinned { r.x } else { r.x - shift }, r.y, r.w, r.h))
            .collect();
        let area = |column: usize| Area {
            column,
            rect: padded(self.cells[column]),
        };
        self.areas = (0..self.cells.len()).map(area).collect();
        // Pinned ones last, as they are drawn over the others.
        let shown = self.visible_columns();
        let pinned = (0..self.columns.len()).filter(|&i| self.columns[i].pinned);
        let shown: Vec<usize> = shown.chain(pinned).collect();
        let areas: Arc<[Area]> = shown.iter().map(|&i| area(i)).collect();
        if areas != self.shown {
            self.shown = areas;
            self.version += 1;
        }
        self.place_heads(ui, &shown);
    }
    /// Columns that scroll and are at least partly on screen.
    fn visible_columns(&self) -> impl Iterator<Item = usize> + use<> {
        let (from, to) = (self.fixed, self.rows.w);
        let first = self
            .flow
            .partition_point(|&i| self.cells[i].x + self.cells[i].w <= from);
        let last = self.flow.partition_point(|&i| self.cells[i].x < to);
        let shown = self.flow[first.min(last)..last].to_vec();
        shown.into_iter()
    }
    fn place_heads(&mut self, ui: &mut Ui, shown: &[usize]) {
        let (bounds, header) = (self.bounds, self.header());
        // Moving a control releases it, but this one follows the pointer.
        let dragged = self
            .grab
            .and_then(|(i, _)| self.heads.get(i).copied()??.grip)
            .filter(|&grip| ui.pressed == Some(grip));
        let window = Rect::new(self.fixed, 0., (self.rows.w - self.fixed).max(0.), header);
        ui.set_bounds(self.strip, ui.inside(bounds, window));
        let mut wanted = vec![false; self.columns.len()];
        for &i in shown {
            wanted[i] = true;
        }
        if let Some((i, _)) = self.grab {
            wanted[i] = true;
        }
        for (head, wanted) in self.heads.iter_mut().zip(&wanted) {
            if !wanted && let Some(head) = head.take() {
                Self::drop_head(ui, head);
            }
        }
        let mut added = false;
        for (i, _) in wanted.iter().enumerate().filter(|w| *w.1) {
            let head = match self.heads[i] {
                Some(head) => head,
                None => {
                    added = true;
                    self.add_head(ui, i)
                }
            };
            let cell = self.cells[i];
            let r = Rect::new(cell.x, 0., cell.w, header);
            ui.set_bounds(head.id, ui.inside(bounds, r));
            if let Some(grip) = head.grip {
                let r = Rect::new(cell.x + cell.w - GRIP - 1., 0., 2. * GRIP + 1., header);
                ui.set_bounds(grip, ui.inside(bounds, r));
            }
        }
        if added {
            // The next header would cover half of the handle.
            let grips: Vec<Id> = self.heads.iter().flatten().filter_map(|h| h.grip).collect();
            for grip in grips {
                ui.bring_to_front(grip);
            }
        }
        if let Some(all) = self.all {
            let r = Rect::new((CHECK - 28.) * 0.5, 0., 28., header);
            ui.set_bounds(all, ui.inside(bounds, r));
        }
        if let Some(grip) = dragged
            && ui.interactive(grip)
        {
            ui.pressed = Some(grip);
        }
        self.draw_header(ui);
    }
    fn add_head(&mut self, ui: &mut Ui, i: usize) -> Head {
        let c = &self.columns[i];
        let parent = if c.pinned { self.group } else { self.strip };
        let id = if c.sortable {
            ui.button(c.title.as_str(), Style::Flat)
        } else {
            ui.label(c.title.as_str(), TITLE, c.align)
        };
        ui.set_parent(id, Some(parent));
        let grip = c.limits.map(|_| {
            let grip = ui.button("", Style::Flat);
            ui.set_name(grip, c.title.as_str());
            ui.set_kind(grip, Kind::Separator);
            ui.set_tab_stop(grip, false);
            ui.set_parent(grip, Some(parent));
            grip
        });
        let head = Head { id, grip };
        self.heads[i] = Some(head);
        head
    }
    fn draw_header(&self, ui: &mut Ui) {
        for (i, head) in self.heads.iter().enumerate() {
            let (Some(head), Some(cell)) = (head, self.cells.get(i)) else {
                continue;
            };
            let c = &self.columns[i];
            let sorted = self.sort.filter(|s| s.0 == i);
            let paint = if sorted.is_some() {
                Paint::TEXT
            } else {
                Paint::MUTED
            };
            let r = Rect::new(PAD, 0., (cell.w - 2. * PAD).max(0.), HEADER);
            let title = match sorted {
                Some((_, true)) => format!("{} ▾", c.title),
                Some((_, false)) => format!("{} ▴", c.title),
                None => c.title.clone(),
            };
            let sorted = sorted.map(|s| s.1);
            ui.set_kind(head.id, Kind::ColumnHeader { sorted });
            let line = Rect::new(0., HEADER - 1., cell.w, 1.);
            let mut pieces = vec![
                Piece::text(r, title, TITLE, paint).aligned(c.align),
                Piece::fill(line, 0., Paint(Ink::Foreground, 40)),
            ];
            if c.limits.is_some() {
                let end = Rect::new(cell.w - 1., 6., 1., HEADER - 13.);
                pieces.push(Piece::fill(end, 0., Paint(Ink::Foreground, 40)));
            }
            ui.set_pieces(head.id, pieces);
        }
    }

    // Scrolling

    fn limit(&self) -> f64 {
        (self.heights.total(self.keys.len()) - f64::from(self.rows.h)).max(0.)
    }
    /// How far the columns can scroll.
    fn reach(&self) -> f64 {
        f64::from((self.width - self.rows.w).max(0.))
    }
    fn scroll_to(&mut self, offset: f64) -> bool {
        let offset = offset.clamp(0., self.limit());
        let changed = offset != self.offset;
        self.offset = offset;
        changed
    }
    fn scroll_across(&mut self, ui: &mut Ui, across: f64) -> bool {
        let across = across.clamp(0., self.reach());
        if across == self.across {
            return false;
        }
        self.across = across;
        self.place_columns(ui);
        true
    }
    /// Wheel movement in logical pixels. Returns true when rows moved.
    pub fn scroll(&mut self, pixels: f64) -> bool {
        self.scroll_to(self.offset + pixels)
    }
    /// Move the columns, positive towards later ones, as
    /// `Application::scroll_horizontal` reports it. Returns true when they
    /// moved.
    pub fn scroll_sideways(&mut self, ui: &mut Ui, pixels: f64) -> bool {
        let way = if ui.mirrored() { -pixels } else { pixels };
        self.scroll_across(ui, self.across + way)
    }
    /// Distance from the top and from the first column.
    pub fn offset(&self) -> (f64, f64) {
        (self.offset, self.across)
    }
    /// Scroll as little as needed to show a row.
    pub fn reveal(&mut self, row: usize) {
        let (top, height) = self.heights.row(row);
        let bottom = top + height - f64::from(self.rows.h);
        self.scroll_to(self.offset.min(top).max(bottom));
    }
    /// Scroll as little as needed to show a column.
    pub fn reveal_column(&mut self, ui: &mut Ui, column: usize) -> bool {
        let Some(c) = self.columns.get(column).filter(|c| !c.pinned) else {
            return false;
        };
        debug_assert!(!c.pinned);
        let Some(r) = self.places.get(column) else {
            return false;
        };
        let (start, end) = (
            f64::from(r.x - self.fixed),
            f64::from(r.x + r.w - self.rows.w),
        );
        self.scroll_across(ui, self.across.max(end).min(start))
    }
    /// Whether a window position lies on the rows.
    pub fn contains(&self, x: f32, y: f32) -> bool {
        self.rows.contains(x, y)
    }
    /// Rows on screen, for example to load them. Current after `show`.
    pub fn visible(&self) -> Range<usize> {
        let count = self.keys.len();
        let first = self.heights.at(self.offset).min(count);
        let end = self.offset + f64::from(self.rows.h);
        let last = self.heights.at(end);
        let part = last < count && self.heights.row(last).0 < end;
        first..(last + usize::from(part)).min(count).max(first)
    }

    // Rows

    pub fn count(&self) -> usize {
        self.keys.len()
    }
    /// Rows that are known by their position only. Keeps the scroll position
    /// and the selection where they are still valid.
    pub fn set_count(&mut self, count: usize) {
        self.set_rows(count);
        self.prune();
    }
    /// Show other rows, or the same ones in another order. All state stays
    /// with the keys. Rows that are missing stay selected, because they may
    /// only be filtered out. Call [`prune`](Self::prune) after deleting some.
    /// Follow with `draw` or `show`.
    pub fn set_rows(&mut self, rows: impl Into<RowKeys>) {
        self.keys = rows.into();
        self.version += 1;
        self.heights.update(&self.keys);
        let mut find: HashMap<u64, ()> = HashMap::new();
        for (key, _) in [self.current, self.anchor].into_iter().flatten() {
            find.insert(key, ());
        }
        if !find.is_empty() {
            let found = self.keys.locate(&find);
            let place = |old: Option<(u64, usize)>| {
                let key = old?.0;
                let same = |f: &&(usize, ())| self.keys.get(f.0) == Some(key);
                Some((key, found.iter().find(same)?.0))
            };
            (self.current, self.anchor) = (place(self.current), place(self.anchor));
        }
        self.chosen = (self.selection.len() == 0).then_some(0);
        self.scroll_to(self.offset);
    }
    pub fn rows(&self) -> &RowKeys {
        &self.keys
    }
    /// Give one row its own height in logical pixels, or the usual one with
    /// None. Changing many rows is cheaper with
    /// [`set_heights`](Self::set_heights).
    pub fn set_height(&mut self, key: u64, height: Option<f32>) -> bool {
        self.set_heights([(key, height)])
    }
    pub fn set_heights(&mut self, heights: impl IntoIterator<Item = (u64, Option<f32>)>) -> bool {
        let mut changed = false;
        for (key, height) in heights {
            let height = height.filter(|h| h.is_finite());
            changed |= (self.heights).set(key, height.map(|h| h.clamp(HEIGHTS.0, HEIGHTS.1)));
        }
        if changed {
            self.heights.update(&self.keys);
            self.version += 1;
            self.scroll_to(self.offset);
        }
        changed
    }
    /// Fill all visible rows again with the next [`show`](Self::show), because
    /// their data changed.
    pub fn refresh(&mut self) {
        self.version += 1;
    }
    /// Fill one row again.
    pub fn refresh_row(&mut self, key: u64) {
        let row = self.list.rows().find(|r| self.list.key(r.1) == Some(key));
        if let Some((_, id)) = row {
            self.filled.remove(&id);
        }
    }
    /// Text area of each column, relative to a row.
    pub fn cells(&self) -> impl Iterator<Item = Rect> + '_ {
        self.cells.iter().map(|&c| padded(c))
    }
    /// Controls for the rows on screen.
    fn realize(&mut self, ui: &mut Ui) -> bool {
        let count = self.keys.len();
        self.scroll_to(self.offset);
        let on_screen = self.visible();
        // One more on both sides, so that slow scrolling has it ready.
        let range = on_screen.start.saturating_sub(1)..(on_screen.end + 1).min(count);
        let range = if self.rows.valid() { range } else { 0..0 };
        let Self {
            list,
            heights,
            keys,
            offset,
            ..
        } = self;
        let place = |i: usize| {
            let (top, height) = heights.row(i);
            ((top - *offset) as f32, height as f32)
        };
        let key = |i: usize| keys.get(i).unwrap_or(u64::MAX);
        if list
            .realize(ui, self.rows, count, range, place, key)
            .is_none()
        {
            return false;
        }
        ui.set_kind(
            self.group,
            Kind::Table {
                rows: count,
                columns: self.columns.len(),
            },
        );
        true
    }
    fn finish(&mut self, ui: &mut Ui) {
        self.place_editor(ui);
        self.mark_rows(ui);
        let (r, bounds) = (self.rows, self.bounds);
        let header = self.header();
        let bar = ui.inside(bounds, Rect::new(r.w, header, BAR, r.h));
        let height = self.heights.total(self.keys.len());
        self.bar.layout(ui, bar, height, self.offset);
        let start = self.fixed.min(r.w);
        let side = Rect::new(start, header + r.h, r.w - start, BAR);
        let side = if self.reach() > 0. {
            ui.inside(bounds, side)
        } else {
            Rect::default()
        };
        self.side
            .layout(ui, side, f64::from(self.width - start), self.across);
    }
    /// Fill all visible rows. [`show`](Self::show) fills only new ones, knows
    /// pinned columns and leaves out columns that are not on screen.
    pub fn draw(&mut self, ui: &mut Ui, mut row: impl FnMut(usize, &[Rect], &mut RowContent)) {
        if !self.realize(ui) {
            return;
        }
        self.filled.clear();
        let areas: Vec<Rect> = self.cells().collect();
        for (i, id) in self.list.rows().collect::<Vec<_>>() {
            let mut content = RowContent::default();
            row(i, &areas, &mut content);
            ui.set_text(id, &content.name);
            ui.set_cells(id, &self.areas, content.cells, Vec::new());
            ui.set_pieces(id, content.pieces);
        }
        self.finish(ui);
    }
    /// Bring the rows on screen up to date. The function gets each visible
    /// column of rows that were not on screen before, or of all visible rows
    /// after the order, the columns or the [data](Self::refresh) changed.
    /// Scrolling by one row therefore fills one row.
    pub fn show(&mut self, ui: &mut Ui, mut fill: impl FnMut(Row, usize, &mut Cell)) {
        if !self.realize(ui) {
            return;
        }
        let mut filled = std::mem::take(&mut self.filled);
        let before = filled.len();
        for (index, id) in self.list.rows().collect::<Vec<_>>() {
            if filled.get(&id) == Some(&self.version) {
                continue;
            }
            filled.insert(id, self.version);
            let key = self.keys.get(index).unwrap_or(u64::MAX);
            let (_, height) = self.heights.row(index);
            let mut pieces = Vec::with_capacity(self.shown.len());
            let mut names = Vec::with_capacity(self.shown.len());
            let mut clips = Vec::with_capacity(self.shown.len());
            for area in self.shown.iter() {
                let whole = self.cells[area.column];
                let c = &self.columns[area.column];
                let start = if c.pinned {
                    0.
                } else {
                    self.fixed.max(whole.x)
                };
                let end = whole.x + whole.w;
                let mut cell = Cell {
                    area: Rect {
                        h: height as f32,
                        ..area.rect
                    },
                    align: c.align,
                    pieces: &mut pieces,
                    name: String::new(),
                };
                fill(Row { index, key }, area.column, &mut cell);
                names.push(cell.name);
                let start = start.max(whole.x);
                let clip = Rect::new(start, 0., (end - start).max(0.), height as f32);
                clips.push((pieces.len() as u32, clip));
            }
            ui.set_cells(id, &self.shown, names, clips);
            ui.set_pieces(id, pieces);
            ui.name_row(id);
        }
        if filled.len() > before {
            filled.retain(|&id, _| ui.slot(id).is_some());
        }
        self.filled = filled;
        self.finish(ui);
    }
}
