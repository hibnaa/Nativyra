//! A form made of widgets, without a single position or size of a control.
//! `--cpu` or `--gpu` choose the renderer and `--light`, `--dark` or
//! `--contrast` a theme, which otherwise follows the system.
use nativyra::*;

const THEMES: [(&str, Theme); 3] = [
    ("Light", Theme::LIGHT),
    ("Dark", Theme::DARK),
    ("High contrast", Theme::CONTRAST),
];
const GROUPS: [(usize, &str); 6] = [
    (0, "Everyone"),
    (1, "Work"),
    (2, "Office"),
    (2, "Warehouse"),
    (1, "Family"),
    (1, "Friends"),
];

struct Question {
    dialog: Id,
    save: Id,
    cancel: Id,
}

pub struct Forms {
    pub page: Id,
    window: Option<Window>,
    /// None follows the system.
    theme: Option<usize>,
    menu: Id,
    pub groups: Id,
    name: Id,
    priority: Id,
    complete: Id,
    agree: Id,
    clear: Id,
    save: Id,
    status: Id,
    question: Option<Question>,
}

impl Forms {
    pub fn new(ui: &mut Ui, theme: Option<usize>) -> Self {
        if let Some(theme) = theme {
            ui.theme = THEMES[theme].1;
        }
        let page = ui.group(Rect::default());
        ui.build(page, |b| {
            let menu = b.row(|b| {
                b.heading("New contact").grow();
                b.button("Menu").tooltip("Theme and more").id()
            });
            let content = Layout {
                grow: 1.,
                align: Place::Stretch,
                ..Layout::row(8.)
            };
            let (groups, fields) = b.group(content, |b| {
                let items = GROUPS.iter().zip(0..);
                let items = items.map(|(&(depth, label), key)| TreeItem::new(key, depth, label));
                let groups = b.tree_view("Groups", items.collect());
                let groups = groups.layout(|l| (l.grow, l.width) = (0., Length::Px(150.)));
                let groups = groups.id();
                b.splitter(groups, Axis::Horizontal, 100. ..=300.);
                (groups, b.scroll(Self::fields))
            });
            let (name, priority, complete, agree) = fields;
            let (status, clear, save) = b.row(|b| {
                let status = b.label("Ready").grow().id();
                b.ui().set_live(status, true);
                let clear = b.button("Clear").tooltip("Empty the name").id();
                (status, clear, b.button("Save").accent().id())
            });
            Self {
                page,
                window: None,
                theme,
                menu,
                groups,
                name,
                priority,
                complete,
                agree,
                clear,
                save,
                status,
                question: None,
            }
        })
    }
    fn fields(b: &mut Builder) -> (Id, Id, Id, Id) {
        let text = "Fields marked with * are needed.";
        let star = Span {
            bold: true,
            paint: Some(Paint::ACCENT),
            ..Span::new(19..20)
        };
        b.rich_text(text, vec![star]).name("About this form");
        let fields = b.form(|b| {
            let name = b.text_field("Name", "").placeholder("First and last").id();
            b.text_area("Notes", "").height(80.);
            b.password("PIN").tooltip("Four digits");
            b.number_field("Age", 0. ..=150., 1., 30.);
            b.combo_box("Country", ["France", "Germany", "Japan", "Türkiye"], None);
            b.radio_group("Call", ["Morning", "Afternoon", "Evening"], Some(0));
            let priority = b.slider("Priority", 0. ..=10., 1., 5.).id();
            let complete = b.progress("Complete", Some(0.5)).id();
            (name, priority, complete)
        });
        b.switch("Favorite", true);
        b.checkbox("Send news", Check::Mixed);
        let agree = b.checkbox("I agree to the terms", false).id();
        b.checkbox("Not available", false).disabled();
        (fields.0, fields.1, fields.2, agree)
    }
    fn open_menu(&self, ui: &mut Ui) {
        let themes = THEMES.iter().enumerate();
        let themes = themes.map(|(i, t)| MenuItem::new(t.0).checked(self.theme == Some(i)));
        let items = vec![
            MenuItem::new("Theme").submenu(themes.collect()),
            MenuItem::new("Print").hint("Ctrl+P").enabled(false),
            MenuItem::separator(),
            MenuItem::new("Quit"),
        ];
        ui.open_menu(self.menu, None, 200., items);
    }
    fn ask(&mut self, ui: &mut Ui) {
        let dialog = ui.open_dialog("Save contact?", Layout::column(12.));
        let end = Layout {
            justify: Justify::End,
            ..Layout::row(8.)
        };
        self.question = Some(ui.build(dialog, |b| {
            b.heading("Save contact?");
            b.label("It will be visible to everyone in the group.");
            b.group(end, |b| Question {
                dialog,
                cancel: b.button("Cancel").id(),
                save: b.button("Save now").accent().id(),
            })
        }));
        let question = self.question.as_ref().unwrap();
        // Otherwise the first button gets the focus and with it Enter.
        ui.focus(question.save);
    }
    fn activated(&mut self, ui: &mut Ui, id: Id) -> Option<String> {
        if id == self.menu {
            self.open_menu(ui);
        } else if id == self.clear {
            ui.set_text(self.name, "");
            return Some("Cleared".into());
        } else if id == self.save {
            if ui.check(self.agree) != Some(Check::On) {
                ui.focus(self.agree);
                return Some("Agree to the terms first".into());
            }
            self.ask(ui);
        } else if let Some(q) = self.question.take_if(|q| [q.save, q.cancel].contains(&id)) {
            ui.close_dialog(q.dialog);
            let saved = id == q.save;
            return Some(if saved { "Saved" } else { "Not saved" }.into());
        }
        None
    }
}
impl Application for Forms {
    fn attached(&mut self, _: &mut Ui, window: Window) {
        self.window = Some(window);
    }
    fn control(&mut self, ui: &mut Ui, event: ControlEvent) {
        let status = match event {
            ControlEvent::Activated(id) => self.activated(ui, id),
            ControlEvent::Edited(id) if id == self.name => {
                Some(format!("Hello {}", ui.text(id).unwrap_or_default()))
            }
            ControlEvent::Changed { id, value } if id == self.priority => {
                ui.set_progress(self.complete, Some(value / 10.));
                Some(format!("Priority {value}"))
            }
            ControlEvent::Selected { id, index } if id == self.groups => {
                Some(format!("Group {}", GROUPS[index].1))
            }
            ControlEvent::Chosen { path, .. } => match path[..] {
                [0, theme] => {
                    self.theme = Some(theme);
                    ui.theme = THEMES[theme].1;
                    Some(format!("Theme {}", THEMES[theme].0))
                }
                _ => {
                    self.window.as_ref().unwrap().close();
                    None
                }
            },
            ControlEvent::Dismissed(dialog) => {
                self.question = None;
                ui.close_dialog(dialog);
                Some("Not saved".into())
            }
            _ => None,
        };
        if let Some(status) = status {
            ui.set_text(self.status, &status);
        }
    }
    fn event(&mut self, ui: &mut Ui, event: Event) -> bool {
        let Event::Preferences(p) = event else {
            return false;
        };
        if self.theme.is_none() {
            ui.theme = match (p.high_contrast, p.dark) {
                (true, _) => Theme::CONTRAST,
                (_, true) => Theme::DARK,
                _ => Theme::LIGHT,
            };
        }
        true
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut renderer = Renderer::Auto;
    let mut theme = None;
    for argument in std::env::args().skip(1) {
        match argument.as_str() {
            "--cpu" => renderer = Renderer::Cpu,
            "--gpu" => renderer = Renderer::Gpu,
            "--light" => theme = Some(0),
            "--dark" => theme = Some(1),
            "--contrast" => theme = Some(2),
            _ => return Err(format!("unknown argument {argument}").into()),
        }
    }
    let mut ui = Ui::default();
    let app = Forms::new(&mut ui, theme);
    run(
        WindowOptions {
            title: "Nativyra Forms".into(),
            size: (620, 680),
            minimum: (420, 300),
            renderer,
            ..Default::default()
        },
        ui,
        app,
    )
}
