//! Several windows that share state. All of them run on one thread, so an
//! `Rc` is enough.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
use nativyra::*;
use std::{cell::RefCell, rc::Rc};

/// What every window sees.
#[derive(Default)]
struct Shared {
    notes: Vec<String>,
    /// Wakes the main window by a control in it.
    main: Option<(Dispatcher, Id)>,
}
type State = Rc<RefCell<Shared>>;

struct Main {
    state: State,
    window: Option<Window>,
    add: Id,
    list: Id,
}
impl Main {
    fn new(ui: &mut Ui) -> Self {
        let page = ui.group(Rect::default());
        ui.build(page, |b| Self {
            state: State::default(),
            window: None,
            add: b.button("New note").accent().id(),
            list: b.label("No notes yet").id(),
        })
    }
}
impl Application for Main {
    fn connected(&mut self, dispatcher: Dispatcher) -> std::io::Result<()> {
        self.state.borrow_mut().main = Some((dispatcher, self.list));
        Ok(())
    }
    fn attached(&mut self, _: &mut Ui, window: Window) {
        self.window = Some(window);
    }
    fn wake(&mut self, ui: &mut Ui, id: Id) -> bool {
        let notes = &self.state.borrow().notes;
        let last = notes.last().map_or("", |n| n);
        ui.set_text(id, &format!("{} notes, the last is: {last}", notes.len()))
    }
    fn activate(&mut self, _: &mut Ui, id: Id) {
        if id == self.add {
            let mut ui = Ui::default();
            let note = Note::new(&mut ui, self.state.clone());
            let options = WindowOptions {
                title: "Note".into(),
                size: (320, 170),
                ..Default::default()
            };
            self.window.as_ref().unwrap().open(options, ui, note);
        }
    }
}

struct Note {
    state: State,
    window: Option<Window>,
    text: Id,
    done: Id,
}
impl Note {
    fn new(ui: &mut Ui, state: State) -> Self {
        let page = ui.group(Rect::default());
        ui.build(page, |b| Self {
            state,
            window: None,
            text: b.text_field("Note", "").id(),
            done: b.button("Done").accent().id(),
        })
    }
}
impl Application for Note {
    fn attached(&mut self, _: &mut Ui, window: Window) {
        self.window = Some(window);
    }
    fn activate(&mut self, ui: &mut Ui, id: Id) {
        if id == self.done {
            let mut shared = self.state.borrow_mut();
            let text = ui.text(self.text).unwrap_or_default().to_owned();
            shared.notes.push(text);
            if let Some((dispatcher, id)) = &shared.main {
                dispatcher.wake(*id);
            }
            self.window.as_ref().unwrap().close();
        }
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut ui = Ui::default();
    let app = Main::new(&mut ui);
    let options = WindowOptions {
        title: "Notes".into(),
        size: (420, 160),
        ..Default::default()
    };
    run(options, ui, app)
}
