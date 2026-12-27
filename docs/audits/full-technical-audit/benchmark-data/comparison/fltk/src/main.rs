#![windows_subsystem = "windows"]
use fltk::{app, browser::Browser, button::Button, frame::Frame, input::Input, prelude::*, window::Window};
fn main() {
    let a = app::App::default();
    let mut w = Window::new(100, 100, 800, 600, "cmp");
    let _ = Frame::new(12, 8, 300, 32, "Comparison");
    let _ = Button::new(12, 48, 120, 32, "Run");
    let mut i = Input::new(144, 48, 644, 32, "");
    i.set_value("text");
    let mut b = Browser::new(12, 92, 776, 496, "");
    for n in 0..10_000 { b.add(&format!("Row {n}")); }
    w.resizable(&b);
    w.end();
    w.show();
    a.run().unwrap();
}
