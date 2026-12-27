//! A usual application window: menu, pages, unsaved changes and the theme of
//! the system.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
use nativyra::*;

struct App {
    window: Option<Window>,
    menu: Id,
    name: Id,
    updates: Id,
    save: Id,
    status: Id,
    changed: bool,
    /// The message that asks about unsaved changes.
    question: Option<Dialog>,
}
impl App {
    fn new(ui: &mut Ui) -> Self {
        let page = ui.group(Rect::default());
        ui.build(page, |b| {
            let menu = b.row(|b| {
                b.heading("Settings").grow();
                b.button("Menu").id()
            });
            let (name, updates) = b.scroll(|b| {
                let name = b.form(|b| {
                    let name = b.text_field("Name", "").placeholder("Your name").id();
                    b.combo_box("Language", ["English", "Türkçe", "Deutsch"], Some(0));
                    name
                });
                (name, b.switch("Look for updates", true).id())
            });
            let (status, save) = b.row(|b| {
                let status = b.label("Nothing changed").grow().id();
                b.ui().set_live(status, true);
                (status, b.button("Save").accent().id())
            });
            Self {
                window: None,
                menu,
                name,
                updates,
                save,
                status,
                changed: false,
                question: None,
            }
        })
    }
    fn save(&mut self, ui: &mut Ui) {
        // Write the values to a file here.
        self.changed = false;
        let name = ui.text(self.name).unwrap_or_default();
        let text = format!(
            "Saved for {}",
            if name.is_empty() { "nobody" } else { name }
        );
        ui.set_text(self.status, &text);
    }
}
impl Application for App {
    fn attached(&mut self, _: &mut Ui, window: Window) {
        self.window = Some(window);
    }
    fn control(&mut self, ui: &mut Ui, event: ControlEvent) {
        match event {
            ControlEvent::Activated(id) if id == self.save => self.save(ui),
            ControlEvent::Activated(id) if id == self.menu => {
                let items = vec![
                    MenuItem::new("Save").hint("Ctrl+S"),
                    MenuItem::separator(),
                    MenuItem::new("Quit"),
                ];
                ui.open_menu(self.menu, None, 180., items);
            }
            ControlEvent::Chosen { id, path } if id == self.menu => match path[..] {
                [0] => self.save(ui),
                _ => {
                    if self.close_requested(ui) {
                        self.window.as_ref().unwrap().close();
                    }
                }
            },
            ControlEvent::Edited(id) | ControlEvent::Toggled { id, .. }
                if id == self.name || id == self.updates =>
            {
                self.changed = true;
                ui.set_text(self.status, "Not saved yet");
            }
            _ => {}
        }
    }
    fn key(&mut self, ui: &mut Ui, key: &Key, modifiers: Modifiers) -> bool {
        let save = matches!(key, Key::Character(c) if c.eq_ignore_ascii_case("s"));
        if save && modifiers.command {
            self.save(ui);
        }
        save && modifiers.command
    }
    fn close_requested(&mut self, _: &mut Ui) -> bool {
        if !self.changed {
            return true;
        }
        let question = MessageBox {
            title: "Settings".into(),
            text: "Close without saving?".into(),
            buttons: Buttons::YesNo,
            ..Default::default()
        };
        if self.question.is_none() {
            self.question = self.window.as_ref().and_then(|w| w.message(question).ok());
        }
        // Without a dialog there would be no way out.
        self.question.is_none()
    }
    fn event(&mut self, _: &mut Ui, event: Event) -> bool {
        if let Event::Answered { answer, .. } = event {
            self.question = None;
            if matches!(answer, Ok(Answer::Yes)) {
                self.window.as_ref().unwrap().close();
            }
        }
        false
    }
    fn system_theme(&mut self, ui: &mut Ui, dark: bool) -> bool {
        ui.theme = if dark { Theme::DARK } else { Theme::LIGHT };
        true
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut ui = Ui::default();
    let app = App::new(&mut ui);
    let options = WindowOptions {
        title: "Settings".into(),
        size: (520, 400),
        minimum: (360, 240),
        ..Default::default()
    };
    run(options, ui, app)
}
