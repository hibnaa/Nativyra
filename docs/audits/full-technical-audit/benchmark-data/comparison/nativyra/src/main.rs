#![windows_subsystem = "windows"]
use nativyra::*;
use std::fmt::Write;
struct App { head: Id, button: Id, field: Id, list: VirtualList, area: Rect }
impl App {
    fn show(&mut self, ui: &mut Ui, offset: f64) -> bool {
        let old = self.list.offset();
        self.list.show(ui, self.area, 10_000, offset, |i, s| write!(s, "Row {i}").unwrap());
        old != self.list.offset()
    }
}
impl Application for App {
    fn layout(&mut self, ui: &mut Ui, b: Rect) {
        ui.set_bounds(self.head, Rect::new(12., 8., b.w - 24., 32.));
        ui.set_bounds(self.button, Rect::new(12., 48., 120., 32.));
        ui.set_bounds(self.field, Rect::new(144., 48., b.w - 156., 32.));
        self.area = Rect::new(12., 92., b.w - 24., b.h - 104.);
        let o = self.list.offset();
        self.show(ui, o);
    }
    fn activate(&mut self, _: &mut Ui, _: Id) {}
    fn scroll(&mut self, ui: &mut Ui, px: f64) -> bool { let o = self.list.offset() + px; self.show(ui, o) }
    fn shortcut(&mut self, _: &mut Ui, _: &Key) -> bool { false }
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut ui = Ui::default();
    let head = ui.label("Comparison", 22., Align::Start);
    let button = ui.button("Run", Style::Accent);
    let field = ui.text_input("text").unwrap();
    let list = VirtualList::new(&mut ui, 24., 2).unwrap().with_style(Style::Flat);
    let app = App { head, button, field, list, area: Rect::default() };
    let software = std::env::args().any(|a| a == "--cpu");
    run(WindowOptions { title: "cmp".into(), size: (800, 600), software, ..Default::default() }, ui, app)
}
