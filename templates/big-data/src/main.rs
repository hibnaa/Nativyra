//! Ten million lines. Only the visible ones have controls, and their text is
//! made when they appear, so memory and speed do not depend on the number.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
use nativyra::*;
use std::fmt::Write;

const LINES: usize = 10_000_000;
const HEIGHT: f32 = 24.;

/// Stands for a file, database or anything else that finds a line quickly.
fn line(index: usize, out: &mut String) {
    let level = ["info", "info", "info", "warning", "error"][index * 31 % 5];
    write!(
        out,
        "{index:>8}  {level}  request took {} ms",
        index * 17 % 900
    )
    .unwrap();
}

struct App {
    list: VirtualList,
    bar: Scrollbar,
    bounds: Rect,
}
impl App {
    fn show(&mut self, ui: &mut Ui, offset: f64) -> bool {
        let old = self.list.offset();
        self.list.show(ui, self.bounds, LINES, offset, line);
        for (_, id) in self.list.rows() {
            ui.set_align(id, Align::Start);
        }
        let total = LINES as f64 * f64::from(HEIGHT);
        let track = Rect::new(
            self.bounds.x + self.bounds.w,
            self.bounds.y,
            12.,
            self.bounds.h,
        );
        self.bar.layout(ui, track, total, self.list.offset());
        old != self.list.offset()
    }
}
impl Application for App {
    fn layout(&mut self, ui: &mut Ui, bounds: Rect) {
        self.bounds = Rect::new(bounds.x, bounds.y, bounds.w - 12., bounds.h);
        self.show(ui, self.list.offset());
    }
    fn scroll(&mut self, ui: &mut Ui, pixels: f64) -> bool {
        self.show(ui, self.list.offset() + pixels)
    }
    fn drag(&mut self, ui: &mut Ui, id: Id, _: f32, y: f32) -> bool {
        match Some(id)
            .filter(|&id| id == self.bar.id())
            .and_then(|_| self.bar.drag(ui, y))
        {
            Some(offset) => self.show(ui, offset),
            None => false,
        }
    }
    fn drag_end(&mut self, _: &mut Ui) {
        self.bar.release();
    }
    fn shortcut(&mut self, ui: &mut Ui, key: &Key) -> bool {
        let page = f64::from(self.bounds.h - HEIGHT);
        let offset = match key {
            Key::Named(NamedKey::ArrowDown) => self.list.offset() + f64::from(HEIGHT),
            Key::Named(NamedKey::ArrowUp) => self.list.offset() - f64::from(HEIGHT),
            Key::Named(NamedKey::PageDown) => self.list.offset() + page,
            Key::Named(NamedKey::PageUp) => self.list.offset() - page,
            Key::Named(NamedKey::Home) => 0.,
            Key::Named(NamedKey::End) => f64::MAX,
            _ => return false,
        };
        self.show(ui, offset)
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut ui = Ui::default();
    let list = VirtualList::new(&mut ui, HEIGHT, 2)
        .unwrap()
        .with_style(Style::Flat);
    ui.set_name(list.group(), "Log");
    let bar = Scrollbar::new(&mut ui);
    let app = App {
        list,
        bar,
        bounds: Rect::default(),
    };
    let options = WindowOptions {
        title: "Log".into(),
        size: (640, 480),
        ..Default::default()
    };
    run(options, ui, app)
}
