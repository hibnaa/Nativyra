//! Virtual table with sortable headers, one selected row and a scroll bar.
//! The model stays with the application, which draws visible rows on demand.
use super::*;
use nativyra_layout::{Axis, Stack, Track};
use std::sync::Arc;

#[derive(Clone, Debug)]
pub struct Column {
    pub title: String,
    pub track: Track,
    pub align: Align,
    /// A header that cannot be activated is a plain label.
    pub sortable: bool,
}
impl Column {
    pub fn new(title: impl Into<String>, track: Track) -> Self {
        Self {
            title: title.into(),
            track,
            align: Align::Start,
            sortable: true,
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

pub struct Table {
    group: Id,
    columns: Vec<Column>,
    heads: Vec<Id>,
    list: VirtualList,
    bar: Scrollbar,
    cells: Vec<Rect>,
    /// Text areas of `cells`, shared with every row.
    areas: Arc<[Rect]>,
    rows: Rect,
    height: f32,
    count: usize,
    offset: f64,
    selected: Option<usize>,
    sort: Option<(usize, bool)>,
}
const HEADER: f32 = 28.;
const BAR: f32 = 14.;
/// Space between a column edge and its text.
const PAD: f32 = 8.;
impl Table {
    pub fn new(ui: &mut Ui, parent: Option<Id>, height: f32) -> Option<Self> {
        let group = ui.group(Rect::default());
        ui.set_parent(group, parent);
        let list = VirtualList::new(ui, height, 1)?.with_style(Style::Flat);
        ui.set_parent(list.group(), Some(group));
        ui.set_kind(list.group(), Kind::TableRows);
        let bar = Scrollbar::new(ui);
        ui.set_parent(bar.id(), Some(group));
        Some(Self {
            group,
            columns: Vec::new(),
            heads: Vec::new(),
            list,
            bar,
            cells: Vec::new(),
            areas: [].into(),
            rows: Rect::default(),
            height,
            count: 0,
            offset: 0.,
            selected: None,
            sort: None,
        })
    }
    /// Replace all columns, for example after a language change. Follow with
    /// `layout` and `draw`.
    pub fn set_columns(&mut self, ui: &mut Ui, columns: Vec<Column>) {
        for id in self.heads.drain(..) {
            ui.remove(id);
        }
        for c in &columns {
            let id = if c.sortable {
                ui.button(c.title.as_str(), Style::Flat)
            } else {
                ui.label(c.title.as_str(), 12., c.align)
            };
            ui.set_parent(id, Some(self.group));
            self.heads.push(id);
        }
        self.columns = columns;
    }
    /// Column and direction shown in the header, true for descending.
    pub fn set_sort(&mut self, ui: &mut Ui, sort: Option<(usize, bool)>) {
        self.sort = sort;
        self.draw_header(ui);
    }
    pub fn sort(&self) -> Option<(usize, bool)> {
        self.sort
    }
    pub fn layout(&mut self, ui: &mut Ui, bounds: Rect) {
        ui.set_bounds(self.group, bounds);
        let header = if self.columns.iter().all(|c| c.title.is_empty()) {
            0.
        } else {
            HEADER
        };
        let rows = Rect::new(
            0.,
            header,
            (bounds.w - BAR).max(0.),
            (bounds.h - header).max(0.),
        );
        self.rows = ui.inside(bounds, rows);
        let tracks: Vec<Track> = self.columns.iter().map(|c| c.track).collect();
        let line = Rect::new(0., 0., self.rows.w, self.height);
        let mut stack = Stack::default();
        self.cells = stack.arrange(line, Axis::Horizontal, 0., &tracks).to_vec();
        self.areas = self.cells().collect();
        for (id, cell) in self.heads.iter().zip(&self.cells) {
            let r = Rect::new(cell.x, 0., cell.w, header);
            ui.set_bounds(*id, ui.inside(bounds, r));
        }
        self.draw_header(ui);
        self.scroll_to(self.offset);
    }
    fn draw_header(&self, ui: &mut Ui) {
        for (i, id) in self.heads.iter().enumerate() {
            let (Some(cell), c) = (self.cells.get(i), &self.columns[i]) else {
                return;
            };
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
            ui.set_kind(*id, Kind::ColumnHeader { sorted });
            let line = Rect::new(0., HEADER - 1., cell.w, 1.);
            ui.set_pieces(
                *id,
                vec![
                    Piece::text(r, title, 12., paint).aligned(c.align),
                    Piece::fill(line, 0., Paint(Ink::Foreground, 40)),
                ],
            );
        }
    }
    fn limit(&self) -> f64 {
        (self.count as f64 * f64::from(self.height) - f64::from(self.rows.h)).max(0.)
    }
    fn scroll_to(&mut self, offset: f64) -> bool {
        let offset = offset.clamp(0., self.limit());
        let changed = offset != self.offset;
        self.offset = offset;
        changed
    }
    pub fn count(&self) -> usize {
        self.count
    }
    /// Keeps the scroll position and selection where they are still valid.
    pub fn set_count(&mut self, count: usize) {
        self.count = count;
        self.selected = self.selected.filter(|&s| s < count);
        self.scroll_to(self.offset);
    }
    pub fn top(&mut self) {
        self.offset = 0.;
        self.selected = None;
    }
    /// Text area of each column, relative to a row.
    pub fn cells(&self) -> impl Iterator<Item = Rect> + '_ {
        self.cells
            .iter()
            .map(|c| Rect::new(c.x + PAD, c.y, (c.w - 2. * PAD).max(0.), c.h))
    }
    /// Bring all visible rows up to date.
    pub fn draw(&mut self, ui: &mut Ui, mut row: impl FnMut(usize, &[Rect], &mut RowContent)) {
        let shown = self
            .list
            .show(ui, self.rows, self.count, self.offset, |_, _| {});
        if shown.is_none() {
            return;
        }
        let table = Kind::Table {
            rows: self.count,
            columns: self.columns.len(),
        };
        ui.set_kind(self.group, table);
        for (i, id) in self.list.rows().collect::<Vec<_>>() {
            let mut content = RowContent::default();
            row(i, &self.areas, &mut content);
            ui.set_text(id, &content.name);
            ui.set_pieces(id, content.pieces);
            ui.set_cells(id, &self.areas, content.cells);
            let selected = self.selected == Some(i);
            ui.set_kind(id, Kind::Row { selected });
        }
        let r = self.rows;
        let bar = ui.inside(r, Rect::new(r.w, 0., BAR, r.h));
        let height = self.count as f64 * f64::from(self.height);
        self.bar.layout(ui, bar, height, self.offset);
    }
    /// Meaning of an activated or right-clicked control.
    pub fn event(&self, id: Id) -> Option<TableEvent> {
        if let Some(row) = self.list.index(id) {
            return Some(TableEvent::Row(row));
        }
        let i = self.heads.iter().position(|&h| h == id)?;
        Some(TableEvent::Header(i))
    }
    pub fn selected(&self) -> Option<usize> {
        self.selected
    }
    pub fn select(&mut self, row: Option<usize>) {
        self.selected = row.filter(|&r| r < self.count);
    }
    /// Scroll as little as needed to show a row.
    pub fn reveal(&mut self, row: usize) {
        let height = f64::from(self.height);
        let top = row as f64 * height;
        let bottom = top + height - f64::from(self.rows.h);
        self.scroll_to(self.offset.min(top).max(bottom));
    }
    /// Move the selection. Returns false for an empty table.
    pub fn step(&mut self, step: Step) -> bool {
        let Some(last) = self.count.checked_sub(1) else {
            return false;
        };
        let page = ((self.rows.h / self.height) as usize)
            .saturating_sub(1)
            .max(1);
        let next = match (step, self.selected) {
            (Step::First, _) | (Step::Down | Step::PageDown, None) => 0,
            (Step::Last, _) | (Step::Up | Step::PageUp, None) => last,
            (Step::Up, Some(s)) => s.saturating_sub(1),
            (Step::Down, Some(s)) => s + 1,
            (Step::PageUp, Some(s)) => s.saturating_sub(page),
            (Step::PageDown, Some(s)) => s + page,
        };
        self.selected = Some(next.min(last));
        self.reveal(next.min(last));
        true
    }
    /// Wheel movement in logical pixels. Returns true when rows moved.
    pub fn scroll(&mut self, pixels: f64) -> bool {
        self.scroll_to(self.offset + pixels)
    }
    pub fn contains(&self, x: f32, y: f32) -> bool {
        self.rows.contains(x, y)
    }
    /// Forward `Application::drag`. Returns true when rows moved.
    pub fn drag(&mut self, ui: &Ui, id: Id, y: f32) -> bool {
        id == self.bar.id()
            && self
                .bar
                .drag(ui, y)
                .is_some_and(|offset| self.scroll_to(offset))
    }
    /// Forward `Application::drag_end`.
    pub fn release(&mut self) {
        self.bar.release();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn draw(t: &mut Table, ui: &mut Ui) {
        t.draw(ui, |i, cells, row| {
            row.name = format!("Row {i}");
            row.pieces = vec![Piece::text(cells[0], row.name.as_str(), 13., Paint::TEXT)];
        });
    }

    #[test]
    fn cells_and_sorting_are_announced() {
        use accesskit::{Role, SortDirection};
        let mut ui = Ui::default();
        let v = Viewport::new(214, 88, 2.).unwrap();
        let mut t = Table::new(&mut ui, None, 20.).unwrap();
        let track = Track::new(50., 50., 0.).unwrap();
        let columns = ["Name", "Size", "Type"].map(|c| Column::new(c, track));
        t.set_columns(&mut ui, columns.to_vec());
        t.layout(&mut ui, Rect::new(0., 0., 164., 88.));
        t.set_count(500);
        t.set_sort(&mut ui, Some((1, true)));
        assert!(t.scroll(200.));
        let fill = |t: &mut Table, ui: &mut Ui, size: &str| {
            t.draw(ui, |i, cells, row| {
                row.name = format!("File {i}");
                row.pieces = vec![
                    Piece::text(cells[0], format!("File {i}"), 13., Paint::TEXT),
                    Piece::text(cells[1], size, 13., Paint::TEXT).aligned(Align::End),
                    Piece::fill(cells[2], 0., Paint::ACCENT),
                ];
                row.cells = vec![String::new(), String::new(), "Folder".into()];
            });
        };
        fill(&mut t, &mut ui, "1 KB");
        let tree = ui.semantics_update(v, "").unwrap();
        let nodes: HashMap<_, _> = tree.nodes.into_iter().collect();
        let table = &nodes[&t.group.node()];
        assert_eq!(table.role(), Role::Table);
        assert_eq!(
            (table.row_count(), table.column_count()),
            (Some(500), Some(3))
        );
        let heads: Vec<_> = t.heads.iter().map(|h| &nodes[&h.node()]).collect();
        assert!(heads.iter().all(|h| h.role() == Role::ColumnHeader));
        assert_eq!(heads[1].sort_direction(), Some(SortDirection::Descending));
        assert_eq!(
            (heads[0].sort_direction(), heads[0].label()),
            (None, Some("Name"))
        );

        let id = t.list.row(12).unwrap();
        let row = &nodes[&id.node()];
        assert_eq!((row.role(), row.row_index()), (Role::Row, Some(12)));
        let cells: Vec<_> = row.children().iter().map(|c| &nodes[c]).collect();
        let labels: Vec<_> = cells.iter().map(|c| c.label().unwrap()).collect();
        assert_eq!(labels, ["File 12", "1 KB", "Folder"]);
        assert_eq!(
            (cells[1].role(), cells[1].column_index()),
            (Role::Cell, Some(1))
        );
        let (r, bounds) = (ui.bounds(id).unwrap(), cells[1].bounds().unwrap());
        assert_eq!((bounds.x0, bounds.y0), (116., f64::from(r.y) * 2.));
        // Requests for a cell reach its row.
        let click = ui.access(row.children()[1], accesskit::Action::Click);
        assert_eq!(click.activated, Some(id));

        fill(&mut t, &mut ui, "1 KB");
        let update = ui.semantics_update(v, "").unwrap();
        assert!(update.nodes.is_empty(), "only the focus moved");
        fill(&mut t, &mut ui, "2 KB");
        let rows = t.list.rows().count();
        let update = ui.semantics_update(v, "").unwrap();
        assert_eq!(update.nodes.len(), rows * 4);
    }
    #[test]
    fn selection_scrolling_and_header() {
        let mut ui = Ui::default();
        let mut t = Table::new(&mut ui, None, 20.).unwrap();
        let track = |w| Track::new(w, w, 0.).unwrap();
        let flexible = Track::new(50., f32::INFINITY, 1.).unwrap();
        t.set_columns(
            &mut ui,
            vec![
                Column::new("Name", flexible),
                Column::new("Size", track(80.)).aligned(Align::End),
                Column::new("Share", track(40.)).fixed_order(),
            ],
        );
        t.layout(&mut ui, Rect::new(0., 0., 334., 128.));
        t.set_count(5_000_000);
        t.set_sort(&mut ui, Some((1, true)));
        draw(&mut t, &mut ui);
        assert_eq!(
            t.cells().map(|c| c.w as i32).collect::<Vec<_>>(),
            [184, 64, 24]
        );

        // Header, first row, then the row under the pointer after scrolling.
        ui.input(Input::Move(250., 10.));
        ui.input(Input::Down);
        let id = ui.input(Input::Up).activated.unwrap();
        assert_eq!(t.event(id), Some(TableEvent::Header(1)));
        assert!(t.scroll(1000.));
        draw(&mut t, &mut ui);
        ui.input(Input::Move(20., 30.));
        ui.input(Input::Down);
        let id = ui.input(Input::Up).activated.unwrap();
        assert_eq!(t.event(id), Some(TableEvent::Row(50)));
        assert_eq!(ui.text(id), Some("Row 50"));
        assert_eq!(ui.focused(), None, "rows do not take keyboard focus");

        assert!(t.step(Step::Last));
        draw(&mut t, &mut ui);
        assert_eq!(t.selected(), Some(4_999_999));
        let id = t.list.row(4_999_999).unwrap();
        let r = ui.bounds(id).unwrap();
        assert_eq!((r.y, r.h), (108., 20.));
        t.step(Step::PageUp);
        assert_eq!(t.selected(), Some(4_999_995));
        t.step(Step::First);
        t.step(Step::Up);
        assert_eq!((t.selected(), t.offset), (Some(0), 0.));

        // Shrinking and emptying keeps everything in range.
        t.step(Step::Last);
        t.set_count(3);
        draw(&mut t, &mut ui);
        assert_eq!((t.selected(), t.offset), (None, 0.));
        t.set_count(0);
        draw(&mut t, &mut ui);
        assert!(!t.step(Step::Down));
        assert_eq!(t.list.rows().count(), 0);
    }
}
