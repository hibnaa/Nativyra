//! A table for a million rows with sorting, filtering, several selected rows,
//! editing in place and copying.
//!
//! `cargo run --release --example datagrid -- [rows] [--cpu]`
use nativyra::*;
use std::{
    collections::HashMap,
    sync::{Arc, RwLock},
};

const COLUMNS: [&str; 12] = [
    "Name", "Type", "Size", "Changed", "Owner", "Group", "Reads", "Writes", "Share", "Rank",
    "Region", "Comment",
];
const KINDS: [&str; 6] = ["Document", "Image", "Archive", "Video", "Log", "Source"];
const REGIONS: [&str; 4] = ["North", "East", "South", "West"];

/// Values come from the row number, so a million rows need no memory. Only
/// edited cells are stored.
#[derive(Default)]
struct Data {
    count: u32,
    edited: HashMap<(u32, usize), String>,
}
impl Data {
    /// Spreads row numbers over all values.
    fn mix(row: u32, column: usize) -> u32 {
        let x = (row ^ (column as u32) << 24).wrapping_mul(0x9E37_79B1);
        (x ^ x >> 15).wrapping_mul(0x85EB_CA77) >> 4
    }
    fn number(row: u32, column: usize) -> u32 {
        let x = Self::mix(row, column);
        match column {
            1 => x % KINDS.len() as u32,
            10 => x % REGIONS.len() as u32,
            2 => x % 90_000,
            3 => x % 365,
            8 => x % 101,
            _ => x % 10_000,
        }
    }
    fn text(&self, row: u32, column: usize) -> String {
        if let Some(text) = self.edited.get(&(row, column)) {
            return text.clone();
        }
        let n = Self::number(row, column);
        match column {
            0 => format!("file-{:07}", Self::mix(row, 0) % 10_000_000),
            1 => KINDS[n as usize].into(),
            2 => format!("{n} KB"),
            3 => format!("{n} days ago"),
            4 => format!("user{}", n % 50),
            5 => format!("group{}", n % 9),
            8 => format!("{n} %"),
            10 => REGIONS[n as usize].into(),
            11 if !n.is_multiple_of(7) => String::new(),
            11 => format!("note {n}"),
            _ => n.to_string(),
        }
    }
    /// Rows in display order.
    fn order(&self, ask: &Ask, cancel: &Cancellation) -> Vec<u32> {
        let mut rows = Vec::new();
        for row in 0..self.count {
            if row % 4096 == 0 && cancel.cancelled() {
                return rows;
            }
            let hit = |column| self.text(row, column).contains(&ask.filter);
            if ask.filter.is_empty() || hit(0) || hit(1) || hit(11) {
                rows.push(row);
            }
        }
        let Some((column, descending)) = ask.sort else {
            return rows;
        };
        match column {
            0 | 1 | 4 | 5 | 10 | 11 => rows.sort_by_cached_key(|&r| self.text(r, column)),
            _ => rows.sort_by_cached_key(|&r| Self::number(r, column)),
        }
        if descending {
            rows.reverse();
        }
        rows
    }
}
#[derive(Default)]
struct Ask {
    filter: String,
    sort: Option<(usize, bool)>,
}

struct Grid {
    data: Arc<RwLock<Data>>,
    worker: Option<Worker<Ask, Vec<u32>>>,
    table: Table,
    status: Id,
    filter: Id,
}
impl Grid {
    fn new(ui: &mut Ui, count: u32) -> Self {
        let filter = ui.text_input("").unwrap();
        ui.set_name(filter, "Filter");
        let status = ui.label("", 13., Align::Start);
        ui.set_live(status, true);
        let mut table = Table::new(ui, None, 26.).unwrap();
        ui.set_name(table.id(), "Files");
        let columns = COLUMNS.iter().enumerate().map(|(i, &title)| {
            let width = if i == 0 { 170. } else { 110. };
            let column = Column::new(title, Track::new(width, width, 0.).unwrap());
            let column = column.resizable(50. ..=600.);
            match i {
                0 => column.pinned().editable(),
                2 | 6..=9 => column.aligned(Align::End),
                11 => column.editable(),
                _ => column,
            }
        });
        table.set_columns(ui, columns.collect());
        table.set_mode(ui, SelectionMode::Multiple);
        table.set_checks(ui, true);
        table.set_rows(count as usize);
        let data = Data {
            count,
            ..Default::default()
        };
        Self {
            data: Arc::new(RwLock::new(data)),
            worker: None,
            table,
            status,
            filter,
        }
    }
    /// Sort and filter in the background. The selection stays with its rows.
    fn order(&mut self, ui: &mut Ui) {
        let ask = Ask {
            filter: ui.text(self.filter).unwrap_or_default().into(),
            sort: self.table.sort(),
        };
        if let Some(worker) = &mut self.worker {
            worker.request(ask);
            ui.set_text(self.status, "Working…");
        }
    }
    fn update(&mut self, ui: &mut Ui) {
        while let Some(change) = self.table.next_change() {
            match change {
                TableChange::Sort { .. } => self.order(ui),
                TableChange::Edit { key, column } => {
                    let text = self.data.read().unwrap().text(key as u32, column);
                    self.table.edit(ui, key, column, &text);
                }
                TableChange::Edited { key, column, text } => {
                    let cell = (key as u32, column);
                    self.data.write().unwrap().edited.insert(cell, text);
                    self.table.refresh_row(key);
                }
                TableChange::Copy => self.copy(ui),
                TableChange::Selection => self.report(ui),
                _ => {}
            }
        }
        let data = self.data.read().unwrap();
        self.table.show(ui, |row, column, cell| {
            cell.text(data.text(row.key as u32, column))
        });
    }
    fn copy(&mut self, ui: &mut Ui) {
        // More would not be pasted anywhere.
        if self.table.selected_count() > 100_000 {
            ui.set_text(self.status, "Too many rows to copy");
            return;
        }
        let data = self.data.read().unwrap();
        ui.copy((self.table).copy_text(|row, column| data.text(row.key as u32, column)));
    }
    fn report(&self, ui: &mut Ui) {
        let (count, chosen) = (self.table.count(), self.table.selected_count());
        ui.set_text(self.status, &format!("{count} rows, {chosen} selected"));
    }
}
impl Application for Grid {
    fn connected(&mut self, dispatcher: Dispatcher) -> std::io::Result<()> {
        let data = self.data.clone();
        let order = move |ask: Ask, cancel: &Cancellation| data.read().unwrap().order(&ask, cancel);
        self.worker = Some(dispatcher.worker(self.status, order)?);
        Ok(())
    }
    fn attached(&mut self, ui: &mut Ui, _: Window) {
        self.report(ui);
    }
    fn wake(&mut self, ui: &mut Ui, _: Id) -> bool {
        let Some(Ok(rows)) = self.worker.as_mut().and_then(Worker::take) else {
            return false;
        };
        self.table.set_rows(rows);
        self.report(ui);
        self.update(ui);
        true
    }
    fn layout(&mut self, ui: &mut Ui, bounds: Rect) {
        let r = bounds.inset(12.);
        ui.set_bounds(self.filter, Rect::new(r.x, r.y, 220., 32.));
        let rest = Rect::new(r.x + 232., r.y, (r.w - 232.).max(0.), 32.);
        ui.set_bounds(self.status, rest);
        let table = Rect::new(r.x, r.y + 44., r.w, (r.h - 44.).max(0.));
        self.table.layout(ui, table);
        self.update(ui);
    }
    fn control(&mut self, ui: &mut Ui, event: ControlEvent) {
        match event {
            ControlEvent::Edited(id) if id == self.filter => self.order(ui),
            _ => {
                self.table.control(ui, &event);
            }
        }
        if let ControlEvent::Chosen { id, path } = event
            && id == self.table.id()
            && let Some(row) = self.table.current()
        {
            if path == [0] {
                self.copy(ui);
            } else {
                let text = self.data.read().unwrap().text(row.key as u32, 0);
                self.table.edit(ui, row.key, 0, &text);
            }
        }
        self.update(ui);
    }
    fn context(&mut self, ui: &mut Ui, id: Id) -> bool {
        if self.table.context(id).is_none() {
            return false;
        }
        self.update(ui);
        let items = vec![
            MenuItem::new("Copy").hint("Ctrl+C"),
            MenuItem::new("Rename").hint("F2"),
        ];
        ui.open_menu(self.table.id(), ui.pointer(), 180., items)
    }
    fn key(&mut self, ui: &mut Ui, key: &Key, modifiers: Modifiers) -> bool {
        let used = press(key).is_some_and(|key| self.table.key(ui, key, modifiers));
        if used {
            self.update(ui);
        }
        used
    }
    fn scroll(&mut self, ui: &mut Ui, pixels: f64) -> bool {
        let moved = self.table.scroll(pixels);
        self.update(ui);
        moved
    }
    fn scroll_horizontal(&mut self, ui: &mut Ui, pixels: f64) -> bool {
        let moved = self.table.scroll_sideways(ui, pixels);
        self.update(ui);
        moved
    }
    fn drag(&mut self, ui: &mut Ui, id: Id, x: f32, y: f32) -> bool {
        let moved = self.table.drag_to(ui, id, x, y);
        if moved {
            self.update(ui);
        }
        moved
    }
    fn drag_end(&mut self, _: &mut Ui) {
        self.table.release();
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let software = args.iter().any(|a| a == "--cpu");
    args.retain(|a| a != "--cpu");
    let count = args.first().map_or(Ok(1_000_000), |a| a.parse())?;
    let mut ui = Ui::default();
    let app = Grid::new(&mut ui, count);
    let options = WindowOptions {
        title: "Nativyra DataGrid".into(),
        size: (1000, 640),
        minimum: (360, 240),
        software,
        ..Default::default()
    };
    run(options, ui, app)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn orders_and_filters() {
        let mut data = Data {
            count: 5000,
            ..Default::default()
        };
        data.edited.insert((7, 11), "wanted".into());
        let cancel = Cancellation::default();
        let ask = |filter: &str, sort| Ask {
            filter: filter.into(),
            sort,
        };
        assert_eq!(data.order(&ask("wanted", None), &cancel), [7]);
        let sorted = data.order(&ask("", Some((2, true))), &cancel);
        assert_eq!(sorted.len(), 5000);
        assert!(sorted.is_sorted_by_key(|&r| std::cmp::Reverse(Data::number(r, 2))));
    }
}
