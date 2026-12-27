//! The least a window needs: a button that counts.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
use nativyra::*;

struct App {
    button: Id,
    label: Id,
    count: u32,
}
impl Application for App {
    fn activate(&mut self, ui: &mut Ui, id: Id) {
        if id == self.button {
            self.count += 1;
            ui.set_text(self.label, &format!("Pressed {} times", self.count));
        }
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut ui = Ui::default();
    let page = ui.group(Rect::default());
    let app = ui.build(page, |b| App {
        label: b.label("Not pressed yet").id(),
        button: b.button("Press").accent().id(),
        count: 0,
    });
    let options = WindowOptions {
        title: "Minimal".into(),
        size: (360, 160),
        ..Default::default()
    };
    run(options, ui, app)
}
