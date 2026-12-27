//! A table with sorting, selection, editing and columns of any width.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
use nativyra::*;

struct Item {
    name: String,
    price: u32,
    stock: u32,
}
impl Item {
    fn text(&self, column: usize) -> String {
        match column {
            0 => self.name.clone(),
            1 => format!("{}.{:02}", self.price / 100, self.price % 100),
            _ => self.stock.to_string(),
        }
    }
}

struct App {
    /// Position is the key of a row, so sorting only changes the order.
    items: Vec<Item>,
    table: Table,
}
impl App {
    fn new(ui: &mut Ui) -> Self {
        let items: Vec<_> = (0..500u32)
            .map(|i| Item {
                name: format!("Item {}", i * 7919 % 500),
                price: i * 131 % 9000 + 100,
                stock: i * 37 % 90,
            })
            .collect();
        let mut table = Table::new(ui, None, 28.).unwrap();
        ui.set_name(table.id(), "Items");
        let column = |title, width| {
            Column::new(title, Track::new(width, width, 0.).unwrap()).resizable(60. ..=600.)
        };
        table.set_columns(
            ui,
            vec![
                Column::new("Name", Track::new(160., f32::INFINITY, 1.).unwrap())
                    .resizable(60. ..=600.)
                    .editable(),
                column("Price", 90.).aligned(Align::End),
                column("Stock", 90.).aligned(Align::End),
            ],
        );
        table.set_mode(ui, SelectionMode::Multiple);
        table.set_rows(items.len());
        Self { items, table }
    }
    fn sort(&mut self) {
        let mut rows: Vec<u32> = (0..self.items.len() as u32).collect();
        if let Some((column, descending)) = self.table.sort() {
            let item = |row: &u32| &self.items[*row as usize];
            match column {
                0 => rows.sort_by(|a, b| item(a).name.cmp(&item(b).name)),
                1 => rows.sort_by_key(|r| item(r).price),
                _ => rows.sort_by_key(|r| item(r).stock),
            }
            if descending {
                rows.reverse();
            }
        }
        self.table.set_rows(rows);
    }
    /// After everything that may have changed the table.
    fn update(&mut self, ui: &mut Ui) {
        while let Some(change) = self.table.next_change() {
            match change {
                TableChange::Sort { .. } => self.sort(),
                TableChange::Edit { key, column } => {
                    let text = self.items[key as usize].text(column);
                    self.table.edit(ui, key, column, &text);
                }
                TableChange::Edited { key, text, .. } => {
                    self.items[key as usize].name = text;
                    self.table.refresh_row(key);
                }
                TableChange::Copy => {
                    let text = |row: Row, column| self.items[row.key as usize].text(column);
                    ui.copy(self.table.copy_text(text));
                }
                _ => {}
            }
        }
        let items = &self.items;
        self.table.show(ui, |row, column, cell| {
            cell.text(items[row.key as usize].text(column))
        });
    }
}
impl Application for App {
    fn layout(&mut self, ui: &mut Ui, bounds: Rect) {
        self.table.layout(ui, bounds.inset(12.));
        self.update(ui);
    }
    fn control(&mut self, ui: &mut Ui, event: ControlEvent) {
        self.table.control(ui, &event);
        self.update(ui);
    }
    fn key(&mut self, ui: &mut Ui, key: &Key, modifiers: Modifiers) -> bool {
        let used = press(key).is_some_and(|key| self.table.key(ui, key, modifiers));
        self.update(ui);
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
        self.update(ui);
        moved
    }
    fn drag_end(&mut self, _: &mut Ui) {
        self.table.release();
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut ui = Ui::default();
    let app = App::new(&mut ui);
    let options = WindowOptions {
        title: "Items".into(),
        size: (560, 480),
        minimum: (300, 200),
        ..Default::default()
    };
    run(options, ui, app)
}
