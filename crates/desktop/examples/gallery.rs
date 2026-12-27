//! Desktop services in one window: dialogs, further windows, the notification
//! area, timers, animation and the preferences of the user.
use nativyra::*;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq)]
enum Action {
    Message,
    Open,
    Save,
    Folder,
    Tools,
    Rename,
    Tray,
    Notify,
    Animate,
}
const ACTIONS: [(Action, &str); 9] = [
    (Action::Message, "Message"),
    (Action::Open, "Open files"),
    (Action::Save, "Save as"),
    (Action::Folder, "Choose folder"),
    (Action::Tools, "New window"),
    (Action::Rename, "Modal window"),
    (Action::Tray, "Tray icon"),
    (Action::Notify, "Notify"),
    (Action::Animate, "Animate"),
];
const TRAY_SHOW: u32 = 1;
const TRAY_QUIT: u32 = 2;

fn theme(p: &SystemPreferences) -> Theme {
    match (p.high_contrast, p.dark) {
        (true, _) => Theme::CONTRAST,
        (_, true) => Theme::DARK,
        _ => Theme::LIGHT,
    }
}

struct Gallery {
    window: Option<Window>,
    buttons: Vec<(Id, Action)>,
    status: Id,
    clock: Id,
    seconds: u32,
    /// The only timer that repeats.
    second: Option<Timer>,
    marker: Id,
    track: Rect,
    slide: Transition,
    preferences: SystemPreferences,
    grid: Flow,
    tray: Option<Tray>,
    children: Vec<Window>,
}
impl Gallery {
    fn new(ui: &mut Ui) -> Self {
        let status = ui.label("Ready", 16., Align::Start);
        ui.set_live(status, true);
        Self {
            window: None,
            buttons: ACTIONS
                .iter()
                .map(|&(action, label)| (ui.button(label, Style::Normal), action))
                .collect(),
            status,
            clock: ui.label("Open for 0 s", 16., Align::Start),
            seconds: 0,
            second: None,
            marker: ui.panel(Rect::default(), Paint::ACCENT, 6.),
            track: Rect::default(),
            slide: Transition::new(0., Duration::from_millis(400), Easing::InOut),
            preferences: SystemPreferences::default(),
            grid: Flow::default(),
            tray: None,
            children: Vec::new(),
        }
    }
    fn place_marker(&self, ui: &mut Ui, now: Instant) {
        let (t, side) = (self.track, self.track.h);
        let x = t.x + (t.w - side) * self.slide.value(now);
        ui.set_bounds(self.marker, Rect::new(x, t.y, side, side));
    }
    fn run(&mut self, ui: &mut Ui, action: Action) -> Result<(), ServiceError> {
        let window = self.window.clone().expect("attached before use");
        let files = |pick, filters: &[(&str, &[&str])]| FileDialog {
            pick,
            filters: filters
                .iter()
                .map(|(label, extensions)| {
                    let extensions = extensions.iter().map(|&e| e.into()).collect();
                    (label.to_string(), extensions)
                })
                .collect(),
            ..Default::default()
        };
        match action {
            Action::Message => {
                window.message(MessageBox {
                    title: "Nativyra".into(),
                    text: "Is the window behind this message still drawing?".into(),
                    buttons: Buttons::YesNo,
                    ..Default::default()
                })?;
            }
            Action::Open => {
                window.pick(files(
                    Pick::OpenMany,
                    &[("Text", &["txt", "md"]), ("All files", &[])],
                ))?;
            }
            Action::Save => {
                window.pick(FileDialog {
                    name: "report.txt".into(),
                    ..files(Pick::Save, &[("Text", &["txt"])])
                })?;
            }
            Action::Folder => {
                window.pick(files(Pick::Folder, &[]))?;
            }
            Action::Tools | Action::Rename => {
                let modal = action == Action::Rename;
                let mut ui = Ui::default();
                let app = Child::new(&mut ui, modal);
                let options = WindowOptions {
                    title: if modal { "Question" } else { "Tools" }.into(),
                    size: (320, 160),
                    // Small and mostly still, so not worth a graphics device.
                    renderer: Renderer::Cpu,
                    ..Default::default()
                };
                self.children.push(if modal {
                    window.open_modal(options, ui, app)
                } else {
                    window.open(options, ui, app)
                });
            }
            Action::Tray if self.tray.take().is_none() => {
                self.tray = Some(window.tray(TrayOptions {
                    tooltip: "Nativyra Gallery".into(),
                    icon: Some(([0x71, 0xda, 0xcb, 0xff].repeat(32 * 32), 32, 32)),
                    menu: vec![
                        TrayItem::new(TRAY_SHOW, "Show"),
                        TrayItem::separator(),
                        TrayItem::new(TRAY_QUIT, "Quit"),
                    ],
                })?);
                ui.set_text(self.status, "Tray icon added");
            }
            Action::Tray => {
                ui.set_text(self.status, "Tray icon removed");
            }
            Action::Notify => match &self.tray {
                Some(tray) => {
                    tray.notify("Nativyra", "Sent from the gallery.");
                    ui.set_text(self.status, "Notification sent");
                }
                None => {
                    ui.set_text(self.status, "Notifications need the tray icon");
                }
            },
            Action::Animate => {
                let target = if self.slide.target() == 0. { 1. } else { 0. };
                self.slide.to(Instant::now(), target);
                window.request_frame();
            }
        }
        Ok(())
    }
}
impl Application for Gallery {
    fn attached(&mut self, _: &mut Ui, window: Window) {
        self.second = Some(window.every(Duration::from_secs(1)));
        self.window = Some(window);
    }
    fn layout(&mut self, ui: &mut Ui, bounds: Rect) {
        let r = bounds.inset(16.);
        let scale = self.preferences.text_scale;
        let line = 24. * scale;
        for (i, id) in [self.status, self.clock].into_iter().enumerate() {
            ui.set_font(id, 16. * scale, Align::Start, true);
            ui.set_bounds(id, Rect::new(r.x, r.y + i as f32 * line, r.w, line));
        }
        self.track = Rect::new(r.x, r.y + 2. * line + 8., r.w, 24.);
        self.place_marker(ui, Instant::now());
        let top = self.track.y + self.track.h + 16.;
        let tracks = [Track::new(150. * scale, f32::INFINITY, 1.).unwrap(); ACTIONS.len()];
        let area = Rect::new(r.x, top, r.w, (r.y + r.h - top).max(0.));
        let cells = self.grid.arrange(area, 36. * scale, 8., &tracks);
        for (&(id, _), &cell) in self.buttons.iter().zip(cells) {
            ui.set_font(id, 16. * scale, Align::Center, true);
            ui.set_bounds(id, cell);
        }
    }
    fn activate(&mut self, ui: &mut Ui, id: Id) {
        let Some(&(_, action)) = self.buttons.iter().find(|(button, _)| *button == id) else {
            return;
        };
        if let Err(e) = self.run(ui, action) {
            ui.set_text(self.status, &format!("Not possible: {e}"));
        }
    }
    fn shortcut(&mut self, _: &mut Ui, _: &Key) -> bool {
        false
    }
    fn frame(&mut self, ui: &mut Ui, time: FrameTime) -> bool {
        self.place_marker(ui, time.now);
        self.slide.running(time.now)
    }
    fn event(&mut self, ui: &mut Ui, event: Event) -> bool {
        let status = match event {
            Event::Timer(timer) if Some(timer) == self.second => {
                self.seconds += 1;
                return ui.set_text(self.clock, &format!("Open for {} s", self.seconds));
            }
            Event::Preferences(preferences) => {
                self.preferences = preferences;
                ui.theme = theme(&preferences);
                let duration = preferences.motion(Duration::from_millis(400));
                self.slide = Transition::new(self.slide.target(), duration, Easing::InOut);
                return true;
            }
            Event::Answered { answer, .. } => match answer {
                Ok(answer) => format!("Answer: {answer:?}"),
                Err(e) => format!("Message failed: {e}"),
            },
            Event::Picked { paths, .. } => match paths {
                Ok(paths) if paths.is_empty() => "Nothing chosen".into(),
                Ok(paths) => {
                    let first = paths[0].display();
                    format!("Chosen: {}, first {first}", paths.len())
                }
                Err(e) => format!("Dialog failed: {e}"),
            },
            Event::Closed { window, error } => {
                self.children.retain(|child| child.id() != window);
                match error {
                    None => format!("Window closed, {} left", self.children.len()),
                    Some(e) => format!("Window failed: {e}"),
                }
            }
            Event::Tray(TrayEvent::Menu(TRAY_QUIT)) => {
                self.window.as_ref().unwrap().quit();
                return false;
            }
            Event::Tray(TrayEvent::Activated | TrayEvent::Menu(_)) => {
                self.window.as_ref().unwrap().focus();
                return false;
            }
            Event::Tray(TrayEvent::NotificationClicked) => "Notification clicked".into(),
            Event::ClipboardFailed(e) => e.to_string(),
            _ => return false,
        };
        ui.set_text(self.status, &status)
    }
}

/// A second window with one way out.
struct Child {
    window: Option<Window>,
    text: Id,
    done: Id,
}
impl Child {
    fn new(ui: &mut Ui, modal: bool) -> Self {
        let text = if modal {
            "The gallery waits for this window."
        } else {
            "This window is independent."
        };
        Self {
            window: None,
            text: ui.label(text, 16., Align::Center),
            done: ui.button("Done", Style::Accent),
        }
    }
}
impl Application for Child {
    fn attached(&mut self, _: &mut Ui, window: Window) {
        self.window = Some(window);
    }
    fn layout(&mut self, ui: &mut Ui, bounds: Rect) {
        let r = bounds.inset(16.);
        let button = 40f32.min(r.h);
        ui.set_bounds(self.text, Rect::new(r.x, r.y, r.w, r.h - button));
        let bottom = r.y + r.h - button;
        ui.set_bounds(self.done, Rect::new(r.x, bottom, r.w, button));
    }
    fn activate(&mut self, _: &mut Ui, _: Id) {
        self.window.as_ref().unwrap().close();
    }
    fn shortcut(&mut self, _: &mut Ui, key: &Key) -> bool {
        if *key == Key::Named(NamedKey::Escape) {
            self.window.as_ref().unwrap().close();
        }
        false
    }
    fn event(&mut self, ui: &mut Ui, event: Event) -> bool {
        let Event::Preferences(preferences) = event else {
            return false;
        };
        ui.theme = theme(&preferences);
        true
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut ui = Ui::default();
    let app = Gallery::new(&mut ui);
    let renderer = match std::env::args().nth(1).as_deref() {
        Some("--cpu") => Renderer::Cpu,
        Some("--gpu") => Renderer::Gpu,
        _ => Renderer::Auto,
    };
    run(
        WindowOptions {
            title: "Nativyra Gallery".into(),
            size: (560, 300),
            minimum: (240, 200),
            renderer,
            ..Default::default()
        },
        ui,
        app,
    )
}
