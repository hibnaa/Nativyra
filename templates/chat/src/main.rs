//! A conversation: rows of any height, Markdown that arrives bit by bit, a
//! field that grows, and pictures or files that are pasted into it. Answers
//! are made up here. A real program would receive them on another thread and
//! call `Dispatcher::wake`.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
use nativyra::*;
use nativyra_markdown::{Markdown, MarkdownEvent, Style as TextStyle};
use std::{collections::HashMap, time::Duration};

const ANSWER: &str = include_str!("answer.md");
/// Characters that arrive at once.
const PART: usize = 6;

struct Message {
    mine: bool,
    text: String,
}
struct App {
    messages: Vec<Message>,
    feed: Feed,
    /// Answers that are on screen or near it.
    shown: HashMap<u64, Markdown>,
    field: Id,
    send: Id,
    end: Id,
    status: Id,
    window: Option<Window>,
    timer: Option<Timer>,
}
impl App {
    fn new(ui: &mut Ui) -> Option<Self> {
        let page = ui.group(Rect::default());
        ui.set_layout(page, Some(Layout::column(0.)));
        // The button lies above the rows.
        let body = ui.group(Rect::default());
        ui.set_parent(body, Some(page));
        let fill = Layout {
            grow: 1.,
            basis: 0f32.into(),
            ..Layout::stack()
        };
        ui.set_layout(body, Some(fill));
        let rows = Layout {
            padding: Edges::xy(16., 16.),
            ..Layout::column(18.)
        };
        let mut feed = Feed::new(ui, Some(body), rows)?;
        feed.set_follow(ui, true);
        ui.set_name(feed.area(), "Messages");
        let end = ui.build(body, |b| b.button("↓ Newest").id());
        let corner = Insets {
            bottom: Some(12.),
            end: Some(28.),
            ..Default::default()
        };
        ui.adjust(end, |l| l.absolute = Some(corner));
        ui.set_hidden(end, true);
        let (field, send, status) = ui.build(page, |b| {
            let bar = Layout {
                padding: Edges::all(12.),
                align: Place::End,
                ..Layout::row(8.)
            };
            let status = b.label("").id();
            b.group(bar, |b| {
                let field = b.text_area("Message", "").grow().id();
                let send = b.button("Send").accent().id();
                (field, send, status)
            })
        });
        ui.adjust(status, |l| l.padding = Edges::xy(12., 0.));
        ui.set_hidden(status, true);
        ui.set_live(status, true);
        ui.set_placeholder(field, "Write a message. Shift and Enter begin a new line.");
        ui.set_lines(field, 1..=8);
        ui.set_submits(field, true);
        ui.focus(field);
        Some(Self {
            messages: Vec::new(),
            feed,
            shown: HashMap::new(),
            field,
            send,
            end,
            status,
            window: None,
            timer: None,
        })
    }
    fn add(&mut self, ui: &mut Ui, mine: bool, text: &str) {
        let text = text.to_owned();
        self.messages.push(Message { mine, text });
        self.feed.set_rows(ui, 0..self.messages.len() as u64);
        self.update(ui);
    }
    /// Fill rows that came into view.
    fn update(&mut self, ui: &mut Ui) {
        let (messages, shown) = (&self.messages, &mut self.shown);
        self.feed.update(ui, |ui, row, key| {
            let message = &messages[key as usize];
            let text = &message.text;
            // No wider than is good to read.
            let width = Layout {
                max_width: Some(720.),
                align_self: Some(Place::Center),
                width: Length::Part(1.),
                ..Layout::column(0.)
            };
            let inner = ui.group(Rect::default());
            ui.set_parent(inner, Some(row));
            ui.set_layout(inner, Some(width));
            if !message.mine {
                let style = TextStyle::new(&ui.theme);
                let mut view = Markdown::new(ui, inner, style);
                view.set(ui, text);
                shown.insert(key, view);
                return;
            }
            let bubble = ui.panel(Rect::default(), Paint(Ink::Surface, 255), 12.);
            ui.set_parent(bubble, Some(inner));
            let layout = Layout {
                padding: Edges::xy(14., 9.),
                align_self: Some(Place::End),
                max_width: Some(560.),
                ..Layout::column(0.)
            };
            ui.set_layout(bubble, Some(layout));
            ui.build(bubble, |b| b.rich_text(text, Vec::new()).id());
        });
        let feed = &self.feed;
        self.shown.retain(|&key, _| feed.row(key).is_some());
        let away = !self.feed.at_end(ui);
        ui.set_hidden(self.end, !away);
    }
    fn submit(&mut self, ui: &mut Ui) {
        let text = ui.text(self.field).unwrap_or_default().trim().to_owned();
        if text.is_empty() || self.timer.is_some() {
            return;
        }
        ui.set_text(self.field, "");
        self.add(ui, true, &text);
        self.add(ui, false, "");
        self.feed.scroll_to_end(ui);
        let window = self.window.as_ref();
        self.timer = window.map(|w| w.every(Duration::from_millis(33)));
    }
    /// Another part of the answer. Returns false after the last one.
    fn receive(&mut self, ui: &mut Ui) -> bool {
        let Some(message) = self.messages.last_mut() else {
            return false;
        };
        let have = message.text.len();
        message.text.extend(ANSWER[have..].chars().take(PART));
        let key = self.messages.len() as u64 - 1;
        let text = &self.messages[key as usize].text;
        if let Some(view) = self.shown.get_mut(&key) {
            view.set(ui, text);
        }
        text.len() < ANSWER.len()
    }
    fn tell(&mut self, ui: &mut Ui, text: &str) {
        ui.set_text(self.status, text);
        ui.set_hidden(self.status, false);
    }
}
impl Application for App {
    fn attached(&mut self, _ui: &mut Ui, window: Window) {
        self.window = Some(window);
    }
    fn control(&mut self, ui: &mut Ui, event: ControlEvent) {
        let found = self.shown.values().find_map(|v| v.control(ui, &event));
        match found {
            Some(MarkdownEvent::Link(link)) => {
                let result = self.window.as_ref().map(|w| w.open_address(&link));
                if let Some(Err(error)) = result {
                    self.tell(ui, &format!("{link}: {error}"));
                }
            }
            Some(_) => self.tell(ui, "Copied"),
            None => match event {
                ControlEvent::Scrolled(_) => self.update(ui),
                ControlEvent::Submitted(_) => self.submit(ui),
                ControlEvent::Activated(id) if id == self.send => self.submit(ui),
                ControlEvent::Activated(id) if id == self.end => self.feed.scroll_to_end(ui),
                _ => {}
            },
        }
    }
    fn key(&mut self, ui: &mut Ui, key: &Key, _: Modifiers) -> bool {
        press(key).is_some_and(|key| self.feed.key(ui, key))
    }
    fn event(&mut self, ui: &mut Ui, event: Event) -> bool {
        match event {
            Event::Timer(timer) if Some(timer) == self.timer => {
                if !self.receive(ui) {
                    if let Some(window) = &self.window {
                        window.cancel(timer);
                    }
                    self.timer = None;
                }
            }
            Event::PastedFiles(files) => self.tell(ui, &format!("{} files pasted", files.len())),
            Event::PastedImage(image) => {
                let (w, h) = image.size();
                self.tell(ui, &format!("Picture with {w} × {h} pixels pasted"));
            }
            _ => return false,
        }
        true
    }
    fn system_theme(&mut self, ui: &mut Ui, dark: bool) -> bool {
        ui.theme = if dark { Theme::DARK } else { Theme::LIGHT };
        let style = TextStyle::new(&ui.theme);
        for view in self.shown.values_mut() {
            view.set_style(ui, style.clone());
        }
        true
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut ui = Ui::default();
    let app = App::new(&mut ui).ok_or("no layout")?;
    let options = WindowOptions {
        title: "Chat".into(),
        size: (820, 680),
        minimum: (360, 300),
        renderer: Renderer::Adaptive,
        ..Default::default()
    };
    run(options, ui, app)
}

#[cfg(test)]
mod tests {
    use super::*;
    /// A frame as the desktop makes it.
    fn frame(app: &mut App, ui: &mut Ui, text: &mut Text, v: Viewport) {
        for _ in 0..9 {
            ui.layout(text, v);
            let mut found = false;
            while let Some(event) = ui.next_event() {
                app.control(ui, event);
                found = true;
            }
            if !found {
                return;
            }
        }
        panic!("does not come to rest");
    }
    #[test]
    fn a_conversation_stays_at_its_end() {
        let (mut ui, mut text) = (Ui::default(), Text::default());
        let v = Viewport::new(820, 680, 1.).unwrap();
        let mut app = App::new(&mut ui).unwrap();
        frame(&mut app, &mut ui, &mut text, v);
        for round in 0..20 {
            ui.set_text(app.field, &format!("Question {round}"));
            app.submit(&mut ui);
            while app.receive(&mut ui) {
                if round == 0 {
                    frame(&mut app, &mut ui, &mut text, v);
                    assert!(app.feed.at_end(&mut ui));
                }
            }
            frame(&mut app, &mut ui, &mut text, v);
        }
        assert_eq!(app.messages.len(), 40);
        assert!(app.shown.len() < 6 && ui.hidden(app.end));
        ui.scroll_to(app.feed.area(), 0.);
        frame(&mut app, &mut ui, &mut text, v);
        assert!(app.shown.contains_key(&1) && !app.shown.contains_key(&39));
        assert!(!ui.hidden(app.end));
        ui.input(Input::Click(app.end));
        frame(&mut app, &mut ui, &mut text, v);
        assert!(app.shown.contains_key(&39));
        // NATIVYRA_SHOT=file.ppm keeps a picture of it.
        if let Some(path) = std::env::var_os("NATIVYRA_SHOT") {
            let mut pixels = vec![0u32; 820 * 680];
            let scene = ui.scene(v, &mut text);
            scene.paint(&mut pixels, scene.bounds()).unwrap();
            let mut out = b"P6 820 680 255\n".to_vec();
            out.extend(pixels.iter().flat_map(|p| p.to_be_bytes()[1..].to_vec()));
            std::fs::write(path, out).unwrap();
        }
    }
}
