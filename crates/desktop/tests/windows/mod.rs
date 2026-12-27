//! Each scenario runs in a child process: a driver thread sends messages to
//! the window while the main thread runs the event loop.
use nativyra::*;
use nativyra_platform::simulate::{self, Event as System};
use std::{
    process::Command,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

type Scenario = (&'static str, fn());
const SCENARIOS: &[Scenario] = &[
    ("close", close),
    ("session", session),
    ("pointer", pointer),
    ("panic", panic),
    ("many", many),
    ("services", services),
    ("access", access),
    ("regions", regions),
    ("editing", editing),
    ("caret", caret),
    ("widgets", widgets),
    ("notes", notes),
    ("display_cpu", || display(Renderer::Cpu)),
    ("display_gpu", || display(Renderer::Gpu)),
    ("motion_cpu", || motion(true)),
    ("motion_gpu", || motion(false)),
];
const CHILD: &str = "NATIVYRA_SCENARIO";

pub fn main() {
    if let Ok(name) = std::env::var(CHILD) {
        let (_, run) = SCENARIOS.iter().find(|(n, _)| *n == name).unwrap();
        // A hung window must not outlive the test.
        std::thread::spawn(|| {
            std::thread::sleep(Duration::from_secs(60));
            eprintln!("scenario timed out");
            std::process::exit(9);
        });
        return run();
    }
    let filter = std::env::args().skip(1).find(|arg| !arg.starts_with('-'));
    let mut failed = Vec::new();
    for (name, _) in SCENARIOS {
        if filter.as_deref().is_some_and(|f| f != *name) {
            continue;
        }
        let status = Command::new(std::env::current_exe().unwrap())
            .env(CHILD, name)
            .arg("--ignored")
            .status()
            .unwrap();
        println!("native {name} ... {status}");
        if !status.success() {
            failed.push(name);
        }
    }
    assert!(failed.is_empty(), "failed: {failed:?}");
}

/// What happened, in order, seen by the driver and the application.
#[derive(Clone, Default)]
struct Log(Arc<Mutex<Vec<String>>>);
impl Log {
    fn add(&self, entry: impl Into<String>) {
        self.0.lock().unwrap().push(entry.into());
    }
    fn count(&self, entry: &str) -> usize {
        self.0
            .lock()
            .unwrap()
            .iter()
            .filter(|e| *e == entry)
            .count()
    }
    fn wait(&self, entry: &str) {
        let mut last = 0;
        wait(entry, || {
            let log = self.0.lock().unwrap();
            if std::env::var_os("NATIVYRA_TEST_LOG").is_some() && log.len() > last {
                eprintln!("{:?}", &log[last..]);
                last = log.len();
            }
            log.iter().any(|e| e == entry).then_some(())
        })
    }
}
fn wait<T>(what: &str, mut ready: impl FnMut() -> Option<T>) -> T {
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        if let Some(value) = ready() {
            return value;
        }
        if Instant::now() >= deadline {
            eprintln!("timed out waiting for {what}");
            std::process::exit(7);
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}
fn window(title: &str) -> isize {
    wait(title, || simulate::find(title))
}
/// Run the driver beside the event loop and pass its panics on.
fn drive(driver: impl FnOnce() + Send + 'static) -> impl FnOnce() {
    let driver = std::thread::spawn(move || {
        if std::panic::catch_unwind(std::panic::AssertUnwindSafe(driver)).is_err() {
            std::process::exit(8);
        }
    });
    move || driver.join().unwrap()
}
fn options(title: &str) -> WindowOptions {
    WindowOptions {
        title: title.into(),
        size: (320, 200),
        software: true,
        ..Default::default()
    }
}

struct Editor {
    log: Log,
    dirty: bool,
    window: Option<Window>,
}
impl Application for Editor {
    fn attached(&mut self, _: &mut Ui, window: Window) {
        self.log.add("attached");
        self.window = Some(window)
    }
    fn layout(&mut self, _: &mut Ui, _: Rect) {
        self.log.add("layout")
    }
    fn activate(&mut self, _: &mut Ui, _: Id) {}
    fn shortcut(&mut self, _: &mut Ui, _: &Key) -> bool {
        false
    }
    fn event(&mut self, _: &mut Ui, event: Event) -> bool {
        if let Event::Preferences(_) = event {
            self.log.add("preferences")
        }
        false
    }
    fn close_requested(&mut self, _: &mut Ui) -> bool {
        self.log.add("close requested");
        if self.log.count("close requested") == 2 {
            self.window.as_ref().unwrap().close();
        }
        false
    }
    fn session_ending(&mut self, _: &mut Ui) -> Option<String> {
        self.log.add("session ending");
        std::mem::take(&mut self.dirty).then(|| "Report is not saved".into())
    }
    fn hover(&mut self, _: &mut Ui, _: f32, _: f32) -> bool {
        assert!(self.log.count("panic") == 0, "expected panic");
        false
    }
    fn save_state(&mut self) {
        self.log.add("saved")
    }
}
fn editor(title: &str, log: &Log) {
    let app = Editor {
        log: log.clone(),
        dirty: true,
        window: None,
    };
    run(options(title), Ui::default(), app).unwrap();
}

fn close() {
    let log = Log::default();
    let seen = log.clone();
    let driver = drive(move || {
        let window = window("Nativyra close");
        seen.wait("layout");
        simulate::send(window, System::Close);
        assert_eq!(seen.count("close requested"), 1);
        assert!(simulate::find("Nativyra close").is_some(), "kept open");
        simulate::send(window, System::Resume);
        simulate::send(window, System::SettingChange);
        simulate::send(window, System::Close);
    });
    editor("Nativyra close", &log);
    driver();
    assert_eq!(
        log.0.lock().unwrap()[..3],
        ["attached", "preferences", "layout"]
    );
    assert_eq!(log.count("preferences"), 1, "nothing changed since");
    assert_eq!(log.count("close requested"), 2);
    assert_eq!(log.count("saved"), 0);
}

fn session() {
    let log = Log::default();
    let seen = log.clone();
    let driver = drive(move || {
        let window = window("Nativyra session");
        seen.wait("layout");
        assert!(!simulate::send(window, System::QueryEndSession));
        simulate::send(window, System::EndSession(false));
        assert_eq!(seen.count("saved"), 0);
        assert!(simulate::send(window, System::QueryEndSession));
        simulate::send(window, System::EndSession(true));
        assert_eq!(seen.count("saved"), 1, "saved before the message returns");
    });
    editor("Nativyra session", &log);
    driver();
    assert_eq!(log.count("session ending"), 2);
    assert_eq!(log.count("close requested"), 0);
}

/// Records scrolling and activation of a button that fills the window.
struct Pad {
    log: Log,
    button: Id,
    scrolled: Arc<Mutex<(f64, f64)>>,
}
impl Application for Pad {
    fn layout(&mut self, ui: &mut Ui, bounds: Rect) {
        ui.set_bounds(self.button, bounds);
        self.log.add("layout")
    }
    fn activate(&mut self, _: &mut Ui, _: Id) {
        self.log.add("activate")
    }
    fn shortcut(&mut self, _: &mut Ui, _: &Key) -> bool {
        false
    }
    fn scroll(&mut self, _: &mut Ui, pixels: f64) -> bool {
        self.scrolled.lock().unwrap().1 += pixels;
        true
    }
    fn scroll_horizontal(&mut self, _: &mut Ui, pixels: f64) -> bool {
        self.scrolled.lock().unwrap().0 += pixels;
        true
    }
}

fn pointer() {
    let log = Log::default();
    let scrolled = Arc::new(Mutex::new((0., 0.)));
    let (seen, distance) = (log.clone(), scrolled.clone());
    let driver = drive(move || {
        let window = window("Nativyra pointer");
        seen.wait("layout");
        let take = || std::mem::take(&mut *distance.lock().unwrap());
        let wheel = nativyra_platform::wheel();
        simulate::send(window, System::Wheel(-2));
        let (x, y) = take();
        assert!(x == 0. && (y > 0.) == (wheel.lines > 0), "{x} {y}");
        simulate::send(window, System::TiltWheel(1));
        let (x, y) = take();
        assert!(y == 0. && (x > 0.) == (wheel.characters > 0), "{x} {y}");
        if simulate::touch(window, &[(100, 100), (101, 101)]) {
            seen.wait("activate");
            assert_eq!(take(), (0., 0.), "a tap does not scroll");
            assert!(simulate::touch(
                window,
                &[(100, 150), (100, 140), (100, 120), (100, 90)]
            ));
            wait("touch scrolling", || {
                (distance.lock().unwrap().1 > 30.).then_some(())
            });
            assert_eq!(take().0, 0.);
            std::thread::sleep(Duration::from_millis(200));
            assert_eq!(seen.count("activate"), 1, "no emulated click");
        } else {
            println!("touch injection unavailable, skipped");
        }
        simulate::send(window, System::Close);
    });
    let mut ui = Ui::default();
    let button = ui.button("Pad", Style::Normal);
    let app = Pad {
        log,
        button,
        scrolled,
    };
    run(options("Nativyra pointer"), ui, app).unwrap();
    driver();
}

struct Clock {
    log: Log,
    label: Id,
    window: Option<Window>,
    tick: Option<Timer>,
    frames: u32,
}
impl Application for Clock {
    fn attached(&mut self, _: &mut Ui, window: Window) {
        self.window = Some(window)
    }
    fn layout(&mut self, ui: &mut Ui, bounds: Rect) {
        ui.set_bounds(self.label, bounds);
        if self.log.count("layout") == 0 {
            let window = self.window.as_ref().unwrap();
            window.after(Duration::from_millis(300));
        }
        self.log.add("layout")
    }
    fn activate(&mut self, _: &mut Ui, _: Id) {}
    fn shortcut(&mut self, _: &mut Ui, _: &Key) -> bool {
        false
    }
    fn event(&mut self, _: &mut Ui, event: Event) -> bool {
        let window = self.window.as_ref().unwrap();
        let Event::Timer(timer) = event else {
            return false;
        };
        if self.tick != Some(timer) {
            self.log.add("once");
            window.request_frame();
            self.tick = Some(window.every(Duration::from_millis(20)));
        } else {
            self.log.add("tick");
            if self.log.count("tick") == 5 {
                assert!(window.cancel(timer));
            }
        }
        false
    }
    fn frame(&mut self, ui: &mut Ui, time: FrameTime) -> bool {
        self.frames += 1;
        self.log.add("frame");
        assert_eq!(time.delta.is_zero(), self.frames == 1);
        ui.set_text(self.label, &format!("{:?}", time.delta));
        self.log.count("stop") == 0
    }
}

fn motion(software: bool) {
    let title = "Nativyra motion";
    let log = Log::default();
    let seen = log.clone();
    let driver = drive(move || {
        let window = window(title);
        seen.wait("layout");
        assert_eq!(seen.count("frame"), 0, "no frames without a request");
        seen.wait("once");
        let pause = |ms| std::thread::sleep(Duration::from_millis(ms));
        pause(500);
        let shown = seen.count("frame");
        println!("{shown} frames in 500 ms");
        // Between 20 and 500 Hz: neither stalled nor spinning.
        assert!((10..=250).contains(&shown), "{shown}");
        assert_eq!(seen.count("tick"), 5);
        simulate::send(window, System::Minimize(true));
        pause(100);
        let hidden = seen.count("frame");
        pause(300);
        assert_eq!(seen.count("frame"), hidden, "minimized windows wait");
        simulate::send(window, System::Minimize(false));
        wait("frames after restoring", || {
            (seen.count("frame") > hidden + 5).then_some(())
        });
        seen.add("stop");
        pause(100);
        let stopped = seen.count("frame");
        pause(300);
        assert_eq!(seen.count("frame"), stopped);
        simulate::send(window, System::Close);
    });
    let mut ui = Ui::default();
    let label = ui.label("", 20., Align::Start);
    let app = Clock {
        log,
        label,
        window: None,
        tick: None,
        frames: 0,
    };
    let options = WindowOptions {
        software,
        ..options(title)
    };
    run(options, ui, app).unwrap();
    driver();
}

fn panic() {
    let log = Log::default();
    let seen = log.clone();
    let driver = drive(move || {
        let window = window("Nativyra panic");
        seen.wait("layout");
        seen.add("panic");
        simulate::send(window, System::MouseMove(20, 20));
    });
    let result = std::panic::catch_unwind(|| editor("Nativyra panic", &log));
    driver();
    let message = result.expect_err("the panic must reach the caller");
    assert_eq!(message.downcast_ref(), Some(&"expected panic"));
    assert_eq!(log.count("saved"), 1);
}

/// One of several windows. Its log entries start with its name.
struct Member {
    name: &'static str,
    log: Log,
    label: Id,
    window: Option<Window>,
    fails: bool,
    names: Vec<(WindowId, &'static str)>,
}
impl Member {
    fn new(name: &'static str, log: &Log) -> (Ui, Self) {
        let mut ui = Ui::default();
        let label = ui.button(name, Style::Normal);
        let member = Self {
            name,
            log: log.clone(),
            label,
            window: None,
            fails: false,
            names: Vec::new(),
        };
        (ui, member)
    }
    fn note(&self, what: &str) {
        self.log.add(format!("{} {what}", self.name));
    }
    fn open(&mut self, name: &'static str, modal: bool, fails: bool) {
        let (ui, mut member) = Self::new(name, &self.log);
        member.fails = fails;
        let window = self.window.as_ref().unwrap();
        let options = options(name);
        let opened = if modal {
            window.open_modal(options, ui, member)
        } else {
            window.open(options, ui, member)
        };
        assert!(opened.is_open());
        self.names.push((opened.id(), name));
    }
}
impl Application for Member {
    fn connected(&mut self, _: Dispatcher) -> std::io::Result<()> {
        if self.fails {
            return Err(std::io::Error::other("no worker"));
        }
        Ok(())
    }
    fn attached(&mut self, _: &mut Ui, window: Window) {
        self.window = Some(window);
    }
    fn layout(&mut self, ui: &mut Ui, bounds: Rect) {
        ui.set_bounds(self.label, bounds);
        self.note("layout")
    }
    fn activate(&mut self, _: &mut Ui, _: Id) {}
    fn shortcut(&mut self, _: &mut Ui, key: &Key) -> bool {
        match key {
            Key::Character(k) if k == "t" => self.open("tools", false, false),
            Key::Character(k) if k == "f" => self.open("broken", false, true),
            Key::Character(k) if k == "m" => self.open("question", true, false),
            key => self.note(&format!("{key:?}")),
        }
        false
    }
    fn hover(&mut self, _: &mut Ui, _: f32, _: f32) -> bool {
        self.note("hover");
        false
    }
    fn event(&mut self, _: &mut Ui, event: Event) -> bool {
        if let Event::Closed { window, error } = event {
            let (_, name) = self.names.iter().find(|(id, _)| *id == window).unwrap();
            self.note(&format!("saw {name} close, error {error:?}"));
        }
        false
    }
}

fn many() {
    let log = Log::default();
    let seen = log.clone();
    let driver = drive(move || {
        let main = window("main");
        seen.wait("main layout");
        // A failing window reaches its opener and nobody else.
        simulate::send(main, System::Key(b'F'));
        seen.wait("main saw broken close, error Some(\"no worker\")");

        simulate::send(main, System::Key(b'T'));
        let tools = window("tools");
        seen.wait("tools layout");
        simulate::send(tools, System::MouseMove(20, 20));
        assert_eq!(seen.count("tools hover"), 1);
        assert_eq!(seen.count("main hover"), 0);

        // A modal window blocks its owner but not the others.
        simulate::send(main, System::Key(b'M'));
        let question = window("question");
        seen.wait("question layout");
        simulate::send(main, System::MouseMove(20, 20));
        simulate::send(main, System::Close);
        assert_eq!(seen.count("main hover"), 0);
        simulate::send(tools, System::MouseMove(30, 30));
        assert_eq!(seen.count("tools hover"), 2);
        simulate::send(question, System::Close);
        seen.wait("main saw question close, error None");
        simulate::send(main, System::MouseMove(25, 25));
        assert_eq!(seen.count("main hover"), 1);

        // The tools window outlives the first one, a modal window does not.
        simulate::send(main, System::Key(b'M'));
        wait("second question", || {
            (seen.count("question layout") > 1).then_some(())
        });
        simulate::send(main, System::EndSession(true));
        wait("owned window to close", || {
            (simulate::find("question").is_none() && simulate::find("main").is_none()).then_some(())
        });
        simulate::send(tools, System::MouseMove(40, 40));
        assert_eq!(seen.count("tools hover"), 3);
        simulate::send(tools, System::Close);
    });
    let (ui, main) = Member::new("main", &log);
    run(options("main"), ui, main).unwrap();
    driver();
}

/// Asks for each service once and logs what comes back.
struct Services {
    log: Log,
    window: Option<Window>,
    tray: Option<Tray>,
    asked: Vec<Dialog>,
}
impl Application for Services {
    fn attached(&mut self, _: &mut Ui, window: Window) {
        self.window = Some(window);
    }
    fn layout(&mut self, _: &mut Ui, _: Rect) {
        self.log.add("layout")
    }
    fn activate(&mut self, _: &mut Ui, _: Id) {}
    fn shortcut(&mut self, _: &mut Ui, key: &Key) -> bool {
        let window = self.window.as_ref().unwrap();
        let Key::Character(key) = key else {
            return false;
        };
        let file = |pick, title: &str| FileDialog {
            pick,
            title: title.into(),
            name: "Cargo.toml".into(),
            folder: Some(env!("CARGO_MANIFEST_DIR").into()),
            filters: vec![("Manifest".into(), vec!["toml".into()])],
        };
        let asked = match key.as_str() {
            "m" => window.message(MessageBox {
                title: "Nativyra question".into(),
                text: "Save the report?".into(),
                buttons: Buttons::YesNoCancel,
                ..Default::default()
            }),
            "o" => window.pick(file(Pick::Open, "Nativyra open")),
            "s" => window.pick(file(Pick::Save, "Nativyra save")),
            "t" => {
                let menu = vec![
                    TrayItem::new(7, "First & last"),
                    TrayItem::separator(),
                    TrayItem::new(9, "Quit"),
                ];
                let tray = window.tray(TrayOptions {
                    tooltip: "Nativyra test".into(),
                    icon: Some(([0x71, 0xda, 0xcb, 0xff].repeat(256), 16, 16)),
                    menu,
                });
                self.tray = Some(tray.unwrap());
                return false;
            }
            "d" => {
                self.tray = None;
                self.log.add("tray gone");
                return false;
            }
            _ => return false,
        };
        self.asked.push(asked.unwrap());
        false
    }
    fn hover(&mut self, _: &mut Ui, _: f32, _: f32) -> bool {
        self.log.add("hover");
        false
    }
    fn event(&mut self, _: &mut Ui, event: Event) -> bool {
        let last = self.asked.last().copied();
        match event {
            Event::Answered { dialog, answer } => {
                assert_eq!(Some(dialog), last);
                self.log.add(format!("answer {:?}", answer.unwrap()));
            }
            Event::Picked { dialog, paths } => {
                assert_eq!(Some(dialog), last);
                self.log.add(format!("picked {:?}", paths.unwrap()));
            }
            Event::Tray(event) => self.log.add(format!("tray {event:?}")),
            _ => {}
        }
        false
    }
}

fn services() {
    simulate::use_original_dialogs();
    let log = Log::default();
    let seen = log.clone();
    let manifest = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
    let manifest = format!("picked {:?}", [manifest]);
    let driver = drive(move || {
        let (ok, cancel, yes) = (1, 2, 6);
        let main = window("Nativyra services");
        seen.wait("layout");
        simulate::send(main, System::Key(b'M'));
        let question = window("Nativyra question");
        // The event loop is not inside the dialog.
        let title = |text: &str| wait(text, || simulate::find(text));
        assert_eq!(seen.count("hover"), 0);
        simulate::send(main, System::MouseMove(20, 20));
        assert_eq!(seen.count("hover"), 1);
        simulate::command(question, yes);
        seen.wait("answer Yes");

        for (key, name) in [(b'O', "Nativyra open"), (b'S', "Nativyra save")] {
            simulate::send(main, System::Key(key));
            let dialog = title(name);
            // The shell fills the dialog after showing it.
            std::thread::sleep(Duration::from_millis(1500));
            if key == b'O' {
                simulate::command(dialog, ok);
                seen.wait(&manifest);
            } else {
                simulate::command(dialog, cancel);
                seen.wait("picked []");
            }
        }

        simulate::send(main, System::Key(b'T'));
        wait("tray icon", || {
            simulate::tray(simulate::TRAY_SELECT, &[]).then_some(())
        });
        seen.wait("tray Activated");
        let (down, enter) = (0x28, 0x0d);
        assert!(simulate::tray(simulate::TRAY_MENU, &[down, down, enter]));
        seen.wait("tray Menu(9)");
        simulate::send(main, System::Key(b'D'));
        seen.wait("tray gone");
        assert!(!simulate::tray(simulate::TRAY_SELECT, &[]));

        // Ending the session with an open dialog must not hang.
        simulate::send(main, System::Key(b'M'));
        title("Nativyra question");
        simulate::send(main, System::EndSession(true));
    });
    let app = Services {
        log,
        window: None,
        tray: None,
        asked: Vec::new(),
    };
    run(options("Nativyra services"), Ui::default(), app).unwrap();
    driver();
}

/// Logs its logical size and when the user closes it.
struct Sized {
    log: Log,
    closing: Arc<Mutex<Option<Instant>>>,
}
impl Application for Sized {
    fn layout(&mut self, _: &mut Ui, bounds: Rect) {
        self.log.add(format!("{}x{}", bounds.w, bounds.h))
    }
    fn activate(&mut self, _: &mut Ui, _: Id) {}
    fn shortcut(&mut self, _: &mut Ui, _: &Key) -> bool {
        false
    }
    fn close_requested(&mut self, _: &mut Ui) -> bool {
        *self.closing.lock().unwrap() = Some(Instant::now());
        true
    }
}

fn display(renderer: Renderer) {
    let title = "Nativyra display";
    let log = Log::default();
    let closing = Arc::new(Mutex::new(None::<Instant>));
    let (seen, asked) = (log.clone(), closing.clone());
    let driver = drive(move || {
        let window = window(title);
        seen.wait("320x200");
        for (dpi, size) in [(144, (480, 300)), (240, (800, 500)), (96, (320, 200))] {
            let before = seen.count("320x200");
            simulate::send(window, System::Dpi(dpi));
            assert_eq!(simulate::client_size(window), size);
            wait("layout for the new scale", || {
                (seen.count("320x200") > before).then_some(())
            });
        }
        // No layout with the scale of one display and the size of another.
        assert_eq!(seen.count("320x200"), seen.0.lock().unwrap().len());
        simulate::send(window, System::Close);
        wait("window to disappear", || {
            (!simulate::visible(window)).then_some(())
        });
        let hidden = asked.lock().unwrap().unwrap().elapsed();
        println!("hidden after {hidden:?}");
    });
    let options = WindowOptions {
        renderer,
        software: false,
        ..options(title)
    };
    let app = Sized {
        log,
        closing: closing.clone(),
    };
    run(options, Ui::default(), app).unwrap();
    let elapsed = closing.lock().unwrap().unwrap().elapsed();
    println!("closed after {elapsed:?}");
    driver();
}

/// Changes a name with every timer and never asks for a frame.
struct Named {
    log: Log,
    label: Id,
    count: u32,
    window: Option<Window>,
}
impl Application for Named {
    fn attached(&mut self, _: &mut Ui, window: Window) {
        self.window = Some(window);
    }
    fn layout(&mut self, ui: &mut Ui, bounds: Rect) {
        ui.set_bounds(self.label, bounds);
        self.log.add("layout")
    }
    fn activate(&mut self, _: &mut Ui, _: Id) {}
    fn shortcut(&mut self, _: &mut Ui, _: &Key) -> bool {
        false
    }
    fn hover(&mut self, _: &mut Ui, _: f32, _: f32) -> bool {
        let window = self.window.as_ref().unwrap();
        window.set_title(format!("Nativyra access {}", self.count));
        window.after(Duration::from_millis(1));
        false
    }
    fn event(&mut self, ui: &mut Ui, event: Event) -> bool {
        if let Event::Timer(_) = event {
            self.count += 1;
            ui.set_name(self.label, format!("name {}", self.count));
        }
        false
    }
}

fn access() {
    let log = Log::default();
    let seen = log.clone();
    let driver = drive(move || {
        let window = window("Nativyra access");
        seen.wait("layout");
        let named = |name: &str| {
            wait(name, || {
                let names = simulate::names(window);
                names.iter().any(|n| n == name).then_some(())
            })
        };
        named("name 0");
        for i in 1..4 {
            simulate::send(window, System::MouseMove(20 + i, 20));
            named(&format!("name {i}"));
        }
        simulate::send(window, System::Close);
    });
    let mut ui = Ui::default();
    let label = ui.button("text", Style::Normal);
    ui.set_name(label, "name 0");
    let app = Named {
        log,
        label,
        count: 0,
        window: None,
    };
    run(options("Nativyra access"), ui, app).unwrap();
    driver();
}

/// Two buttons in opposite corners that change their colors together.
struct Corners {
    log: Log,
    buttons: [Id; 2],
    accent: bool,
}
impl Application for Corners {
    fn layout(&mut self, ui: &mut Ui, bounds: Rect) {
        let (w, h) = (60., 30.);
        ui.set_bounds(self.buttons[0], Rect::new(0., 0., w, h));
        let far = Rect::new(bounds.w - w, bounds.h - h, w, h);
        ui.set_bounds(self.buttons[1], far);
        self.log.add("layout")
    }
    fn activate(&mut self, _: &mut Ui, _: Id) {}
    fn shortcut(&mut self, ui: &mut Ui, _: &Key) -> bool {
        self.accent = !self.accent;
        let style = if self.accent {
            Style::Accent
        } else {
            Style::Normal
        };
        for id in self.buttons {
            ui.set_style(id, style);
        }
        true
    }
}

fn regions() {
    let title = "Nativyra regions";
    let log = Log::default();
    let seen = log.clone();
    let driver = drive(move || {
        let window = window(title);
        seen.wait("layout");
        let (w, h) = simulate::client_size(window);
        let theme = Theme::DARK;
        let show = |button| {
            wait("both corners and nothing else to change", || {
                let at = |x, y| simulate::pixel(window, x, y);
                let corners = [at(30, 15), at(w - 30, h - 15)];
                (corners == [button; 2] && at(w / 2, h / 2) == theme.background).then_some(())
            })
        };
        show(theme.surface);
        for _ in 0..2 {
            simulate::send(window, System::Key(b'A'));
            show(theme.accent);
            simulate::send(window, System::Minimize(true));
            simulate::send(window, System::Minimize(false));
            show(theme.accent);
            simulate::send(window, System::Key(b'A'));
            show(theme.surface);
            // Changes made meanwhile are not all that is missing afterwards.
            simulate::send(window, System::Minimize(true));
            simulate::send(window, System::Key(b'A'));
            simulate::send(window, System::Key(b'A'));
            simulate::send(window, System::Key(b'A'));
            simulate::send(window, System::Minimize(false));
            show(theme.accent);
            simulate::send(window, System::Key(b'A'));
            show(theme.surface);
        }
        simulate::send(window, System::Close);
    });
    let mut ui = Ui::default();
    let buttons = [(); 2].map(|()| ui.button("", Style::Normal));
    let app = Corners {
        log,
        buttons,
        accent: false,
    };
    run(options(title), ui, app).unwrap();
    driver();
}

/// One text field above areas that change the keyboard and the mouse.
struct Field {
    log: Log,
    field: Id,
}
impl Application for Field {
    fn layout(&mut self, ui: &mut Ui, bounds: Rect) {
        ui.set_bounds(self.field, Rect::new(0., 0., bounds.w, 40.));
        self.log.add("layout")
    }
    fn activate(&mut self, _: &mut Ui, _: Id) {}
    fn shortcut(&mut self, _: &mut Ui, _: &Key) -> bool {
        false
    }
    fn hover(&mut self, _: &mut Ui, x: f32, y: f32) -> bool {
        if y > 100. {
            // Only the thread of the window can change its keys.
            simulate::hold_control(y > 150.);
            self.log.add(format!("control {}", y > 150.));
        } else if y > 50. {
            // Below 60, 70 and so on for as many clicks into the field. Sent
            // from here they stay together. The real mouse is elsewhere, so
            // Windows reports soon that the pointer has left.
            let window = simulate::find("Nativyra editing").unwrap();
            let scale = simulate::client_size(window).0 as f32 / 320.;
            let at = System::MouseMove((x * scale) as u16, (20. * scale) as u16);
            simulate::send(window, at);
            for _ in 0..(y - 50.) as u32 / 10 {
                simulate::send(window, System::Button(true));
                simulate::send(window, System::Button(false));
            }
            self.log.add(format!("clicked at {x}"));
        }
        false
    }
    fn edited(&mut self, ui: &mut Ui, id: Id) {
        self.log.add(ui.text(id).unwrap())
    }
    fn event(&mut self, _: &mut Ui, event: Event) -> bool {
        if let Event::Truncated { field, bytes } = event {
            assert_eq!(field, self.field);
            self.log.add(format!("{bytes} missing"));
        }
        false
    }
}

fn editing() {
    let title = "Nativyra editing";
    let log = Log::default();
    let seen = log.clone();
    let driver = drive(move || {
        let window = window(title);
        seen.wait("layout");
        let scale = simulate::client_size(window).0 as f32 / 320.;
        let to = |x: f32, y: f32| {
            let at = System::MouseMove((x * scale) as u16, (y * scale) as u16);
            simulate::send(window, at);
        };
        let key = |key| simulate::send(window, System::Key(key));
        // The second word is replaced after a double click.
        to(60., 75.);
        seen.wait("clicked at 60");
        key(b'X');
        seen.wait("one x three");
        to(60., 180.);
        seen.wait("control true");
        let backspace = 8;
        key(backspace);
        seen.wait("one  three");
        key(b'Z');
        wait("undo", || (seen.count("one x three") == 2).then_some(()));
        key(b'Y');
        wait("redo", || (seen.count("one  three") == 2).then_some(()));
        key(b'A');
        to(60., 120.);
        seen.wait("control false");
        key(b'1');
        seen.wait("1");
        // The field takes 13 bytes.
        for _ in 0..13 {
            key(b'2');
        }
        seen.wait("1222222222222");
        seen.wait("1 missing");
        to(100., 85.);
        seen.wait("clicked at 100");
        key(b'3');
        seen.wait("3");
        simulate::send(window, System::Close);
    });
    let mut ui = Ui::default();
    let field = ui.text_input("one two three").unwrap();
    assert!(ui.set_max_len(field, 13));
    let app = Field { log, field };
    run(options(title), ui, app).unwrap();
    driver();
}

/// Leaves the mouse alone, which may be the real one.
struct Still(Log);
impl Application for Still {
    fn layout(&mut self, _: &mut Ui, _: Rect) {
        self.0.add("layout")
    }
    fn activate(&mut self, _: &mut Ui, _: Id) {}
    fn shortcut(&mut self, _: &mut Ui, _: &Key) -> bool {
        false
    }
}
fn caret() {
    let title = "Nativyra caret";
    let log = Log::default();
    let seen = log.clone();
    let driver = drive(move || {
        let window = window(title);
        seen.wait("layout");
        // Pixels along the middle of the empty field.
        let middle = simulate::client_size(window).0 / 16;
        let row = || -> Vec<u32> {
            let pixels = 0..middle;
            pixels.map(|x| simulate::pixel(window, x, middle)).collect()
        };
        let changes = |time| {
            let end = Instant::now() + time;
            let (mut changes, mut last) = (0, row());
            while Instant::now() < end {
                std::thread::sleep(Duration::from_millis(20));
                let now = row();
                changes += usize::from(now != last);
                last = now;
            }
            changes
        };
        // The desktop really activates and deactivates new windows, which
        // can interrupt an attempt.
        let expect = |active, time, range: std::ops::RangeInclusive<usize>| {
            let attempts = (0..4).map(|_| {
                simulate::send(window, System::Active(active));
                std::thread::sleep(Duration::from_millis(300));
                changes(time)
            });
            let mut seen = Vec::new();
            for n in attempts {
                seen.push(n);
                if range.contains(&n) {
                    return;
                }
            }
            panic!("active {active}: the caret changed {seen:?} times");
        };
        let rest = Duration::from_secs(2);
        match nativyra_platform::caret_blink() {
            Some(blink) => expect(true, blink.time * 4, 3..=5),
            None => expect(true, rest, 0..=0),
        }
        expect(false, rest, 0..=0);
        simulate::send(window, System::Close);
    });
    let mut ui = Ui::default();
    let field = ui.text_input("").unwrap();
    ui.set_bounds(field, Rect::new(0., 0., 320., 40.));
    ui.input(Input::Focus(field));
    run(options(title), ui, Still(log)).unwrap();
    driver();
}

/// A button with a menu above a scroll area.
struct Widgets {
    log: Log,
    button: Id,
    area: Id,
}
impl Application for Widgets {
    fn layout(&mut self, _: &mut Ui, _: Rect) {
        self.log.add("layout")
    }
    fn control(&mut self, ui: &mut Ui, event: ControlEvent) {
        if event == ControlEvent::Activated(self.button) {
            let more = vec![MenuItem::new("Inner")];
            let items = vec![MenuItem::new("Outer").submenu(more)];
            assert!(ui.open_menu(self.button, None, 150., items));
        }
        self.log.add(match event {
            ControlEvent::Activated(_) => "activated".into(),
            ControlEvent::Chosen { path, .. } => format!("chosen {path:?}"),
            event => format!("{event:?}"),
        });
    }
    fn hover(&mut self, ui: &mut Ui, x: f32, _: f32) -> bool {
        // Turned from here, the wheel comes before Windows notices that the
        // real mouse is elsewhere.
        let window = simulate::find("Nativyra widgets").unwrap();
        if x < 100. {
            self.log
                .add(format!("offset {:?}", ui.scroll_offset(self.area)));
        } else {
            simulate::send(window, System::Wheel(if x < 200. { -100 } else { 100 }));
        }
        false
    }
    fn scroll(&mut self, _: &mut Ui, _: f64) -> bool {
        self.log.add("application scrolls");
        false
    }
}

fn widgets() {
    let title = "Nativyra widgets";
    let log = Log::default();
    let seen = log.clone();
    let driver = drive(move || {
        let window = window(title);
        seen.wait("layout");
        let scale = simulate::client_size(window).0 as f32 / 320.;
        let to = |x: f32, y: f32| {
            let at = System::MouseMove((x * scale) as u16, (y * scale) as u16);
            simulate::send(window, at);
        };
        let shown = |name: &str, shown: bool| {
            wait(name, || {
                let names = simulate::names(window);
                (names.iter().any(|n| n == name) == shown).then_some(())
            })
        };
        let key = |key| simulate::send(window, System::Key(key));
        let (tab, enter, right, down) = (9, 13, 0x27, 0x28);
        // Only a timer can show it, as nothing else happens.
        key(tab);
        shown("Explanation", true);
        key(enter);
        shown("Outer", true);
        for pressed in [down, right, enter] {
            key(pressed);
        }
        seen.wait("chosen [0, 0]");
        shown("Outer", false);
        key(enter);
        shown("Outer", true);
        // Like the menus of the system it closes with the focus.
        simulate::send(window, System::Active(true));
        simulate::send(window, System::Active(false));
        shown("Outer", false);
        // The area moves until its end, then the application is asked.
        to(150., 150.);
        to(50., 150.);
        wait("a scrolled area", || {
            let log = seen.0.lock().unwrap();
            let last = log.iter().rfind(|e| e.starts_with("offset"))?;
            (last != "offset Some(0.0)").then_some(())
        });
        assert_eq!(seen.count("application scrolls"), 0);
        to(151., 150.);
        seen.wait("application scrolls");
        simulate::send(window, System::Close);
    });
    let mut ui = Ui::default();
    let page = ui.group(Rect::default());
    let (button, area) = ui.build(page, |b| {
        let button = b.button("Menu").tooltip("Explanation").id();
        let area = b.scroll(|b| {
            for i in 0..40 {
                b.checkbox(format!("Option {i}"), false);
            }
            b.parent()
        });
        (button, area)
    });
    run(options(title), ui, Widgets { log, button, area }).unwrap();
    driver();
}

/// A text area above a line of rich text.
struct Notes {
    log: Log,
    area: Id,
    rich: Id,
    selected: String,
}
impl Application for Notes {
    fn attached(&mut self, _: &mut Ui, window: Window) {
        window.every(Duration::from_millis(20));
    }
    fn layout(&mut self, ui: &mut Ui, bounds: Rect) {
        ui.set_bounds(self.area, Rect::new(0., 0., bounds.w, 60.));
        ui.set_bounds(self.rich, Rect::new(0., 70., bounds.w, 30.));
    }
    fn shortcut(&mut self, ui: &mut Ui, key: &Key) -> bool {
        self.log.add(format!("application gets {key:?}"));
        *key == Key::Named(NamedKey::Enter)
            && ui.open_menu(self.area, None, 150., vec![MenuItem::new("7 items")])
    }
    fn hover(&mut self, _: &mut Ui, x: f32, y: f32) -> bool {
        if y < 110. {
            return false;
        }
        // Sent from here the clicks and moves stay together, see `Field`.
        simulate::hold_control(x < 100.);
        self.log.add(format!("control {}", x < 100.));
        let window = simulate::find("Nativyra notes").unwrap();
        let scale = simulate::client_size(window).0 as f32 / 320.;
        let to = |x: f32, y: f32| {
            let at = System::MouseMove((x * scale) as u16, (y * scale) as u16);
            simulate::send(window, at);
        };
        if x > 250. {
            // Stay below the area with the button down.
            to(10., 12.);
            simulate::send(window, System::Button(true));
            to(10., 64.);
        } else if x > 200. {
            to(10., 85.);
            for pressed in [true, false, true, false] {
                simulate::send(window, System::Button(pressed));
            }
        }
        false
    }
    fn edited(&mut self, ui: &mut Ui, id: Id) {
        self.log.add(ui.text(id).unwrap())
    }
    fn event(&mut self, ui: &mut Ui, event: Event) -> bool {
        if let Event::Timer(_) = event {
            self.log.add("timer");
            let selected = ui.selected_text().unwrap_or_default();
            if self.selected != selected {
                self.selected = selected.into();
                self.log.add(format!("selected {selected}"));
            }
        }
        false
    }
}

fn notes() {
    let title = "Nativyra notes";
    let log = Log::default();
    let seen = log.clone();
    let driver = drive(move || {
        let window = window(title);
        // Posted keys lose their text when they pile up behind the first frame.
        wait("a steady loop", || (seen.count("timer") > 20).then_some(()));
        let scale = simulate::client_size(window).0 as f32 / 320.;
        let to = |x: f32| {
            let at = System::MouseMove((x * scale) as u16, (150. * scale) as u16);
            simulate::send(window, at);
        };
        let key = |key| simulate::send(window, System::Key(key));
        let (enter, escape, up, home, page_up) = (13, 27, 0x26, 0x24, 0x21);
        key(b'1');
        key(enter);
        key(b'2');
        seen.wait("1\n2");
        key(up);
        key(b'3');
        seen.wait("13\n2");
        to(50.);
        seen.wait("control true");
        key(enter);
        seen.wait("application gets Named(Enter)");
        // The menu searches, and nothing reaches the area behind it.
        let menu = |open: bool| {
            wait("a menu", || {
                let names = simulate::names(window);
                (names.iter().any(|n| n == "7 items") == open).then_some(())
            })
        };
        menu(true);
        to(150.);
        key(b'7');
        key(escape);
        menu(false);
        to(50.);
        // To the start of the text, not of the line.
        key(b'Z');
        key(b'Y');
        key(home);
        to(150.);
        wait("control", || {
            (seen.count("control false") > 1).then_some(())
        });
        key(b'4');
        seen.wait("413\n2");
        for _ in 0..6 {
            key(enter);
        }
        seen.wait("4\n\n\n\n\n\n13\n2");
        for _ in 0..7 {
            key(page_up);
        }
        // Messages sent directly would overtake keys that are still queued.
        key(b'5');
        seen.wait("54\n\n\n\n\n\n13\n2");
        // Only time passes while the selection grows over all lines.
        to(260.);
        let grown = |start: &str| {
            let log = seen.0.lock().unwrap();
            let last = log.iter().rfind(|e| e.starts_with("selected"))?;
            (last.starts_with(start) && last.ends_with("13\n")).then_some(())
        };
        // The press is near the first digit, on either side of it.
        wait("a longer selection", || {
            grown("selected 4\n\n").or_else(|| grown("selected 54\n\n"))
        });
        simulate::send(window, System::Button(false));
        to(210.);
        seen.wait("selected Rich");
        simulate::send(window, System::Close);
    });
    let mut ui = Ui::default();
    let area = ui.text_area("").unwrap();
    let bold = Span {
        bold: true,
        ..Span::new(0..4)
    };
    let rich = ui.rich_text("Rich text", vec![bold]).unwrap();
    ui.set_bounds(area, Rect::new(0., 0., 320., 60.));
    ui.input(Input::Focus(area));
    let selected = String::new();
    let app = Notes {
        log,
        area,
        rich,
        selected,
    };
    run(options(title), ui, app).unwrap();
    driver();
}
