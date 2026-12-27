//! A real `nativyra::run` application driven from outside.
//! app MODE N [--cpu] : controls | table | editor | dense | tick | latency | crash
use nativyra::*;
use nativyra_bench::label;
use std::time::Duration;

struct App {
    mode: String,
    n: usize,
    ids: Vec<Id>,
    table: Option<Table>,
    bounds: Rect,
    count: usize,
    dispatcher: Option<Dispatcher>,
}
impl App {
    fn rows(&mut self, ui: &mut Ui) {
        if let Some(t) = &mut self.table {
            t.draw(ui, |i, cells, row| {
                row.name = label(i);
                row.pieces = cells
                    .iter()
                    .enumerate()
                    .map(|(c, r)| {
                        Piece::text(*r, format!("{} {}", c, i * (c + 3)), 13., Paint::TEXT)
                    })
                    .collect();
            });
        }
    }
}
impl Application for App {
    fn connected(&mut self, d: Dispatcher) -> std::io::Result<()> {
        if self.mode == "burst" {
            // Much to draw for five seconds, then nothing.
            let (id, d) = (self.ids[0], d.clone());
            std::thread::spawn(move || {
                let start = std::time::Instant::now();
                while start.elapsed() < Duration::from_secs(5) && d.wake(id) {
                    std::thread::sleep(Duration::from_millis(2));
                }
            });
        }
        if self.mode == "tick" {
            let (id, hz, d2) = (self.ids[0], self.n as u64, d.clone());
            std::thread::spawn(move || {
                while d2.wake(id) {
                    std::thread::sleep(Duration::from_micros(1_000_000 / hz))
                }
            });
        }
        self.dispatcher = Some(d);
        Ok(())
    }
    fn wake(&mut self, ui: &mut Ui, id: Id) -> bool {
        self.count += 1;
        if self.mode == "burst" {
            ui.set_style(id, [Style::Normal, Style::Accent][self.count % 2]);
        }
        ui.set_text(id, &format!("Tick {}", self.count))
    }
    fn layout(&mut self, ui: &mut Ui, b: Rect) {
        self.bounds = b;
        if let Some(t) = &mut self.table {
            t.layout(ui, b);
        }
        self.rows(ui);
        let cols = (b.w / 150.).max(1.) as usize;
        for (i, id) in self.ids.iter().enumerate() {
            let r = match self.mode.as_str() {
                "editor" => Rect::new(10., 10., b.w - 20., 36.),
                "latency" | "burst" => b,
                // The first control fills a corner and signals the frame. The rest is dense text.
                "dense" if i == 0 => Rect::new(0., 0., 60., 60.),
                "dense" => Rect::new(64. + (i % 24) as f32 * 76., (i / 24) as f32 * 15., 75., 15.),
                _ => Rect::new((i % cols) as f32 * 150., (i / cols) as f32 * 24., 146., 22.),
            };
            ui.set_bounds(*id, r);
        }
    }
    fn activate(&mut self, _: &mut Ui, _: Id) {}
    fn scroll(&mut self, ui: &mut Ui, px: f64) -> bool {
        let moved = self.table.as_mut().is_some_and(|t| t.scroll(px));
        if moved {
            self.rows(ui)
        }
        moved
    }
    fn shortcut(&mut self, ui: &mut Ui, _: &Key) -> bool {
        self.count += 1;
        ui.set_style(
            self.ids[0],
            if self.count % 2 == 1 {
                Style::Accent
            } else {
                Style::Normal
            },
        );
        if self.mode == "dense" {
            for (i, id) in self.ids.iter().enumerate().skip(1) {
                ui.set_text(*id, &label(i));
            }
        }
        if self.mode == "crash" {
            panic!("application callback panic")
        }
        true
    }
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let (mode, n) = (a[0].clone(), a[1].parse::<usize>().unwrap());
    let mut ui = Ui::default();
    let (mut ids, mut table) = (vec![], None);
    match mode.as_str() {
        "table" => {
            let mut t = Table::new(&mut ui, None, 24.).unwrap();
            t.set_columns(
                &mut ui,
                (0..6)
                    .map(|c| Column::new(format!("C{c}"), Track::FLEX))
                    .collect(),
            );
            t.set_count(n);
            table = Some(t);
        }
        "editor" => {
            let id = ui
                .text_input(&"the quick brown fox jumps over the lazy dog ".repeat(12)[..n])
                .unwrap();
            ui.input(Input::Focus(id));
            ids.push(id);
        }
        "tick" => ids.push(ui.label("Tick", 18., Align::Start)),
        "latency" | "crash" | "burst" => ids.push(ui.button("", Style::Normal)),
        "dense" => {
            for i in 0..n {
                ids.push(if i == 0 {
                    ui.button("", Style::Normal)
                } else {
                    ui.label("", 10., Align::Start)
                });
            }
        }
        _ => {
            for i in 0..n {
                ids.push(if i % 2 == 0 {
                    ui.button(label(i), Style::Normal)
                } else {
                    ui.label(label(i), 14., Align::Start)
                });
            }
        }
    }
    let app = App {
        mode,
        n,
        ids,
        table,
        bounds: Rect::default(),
        count: 0,
        dispatcher: None,
    };
    let options = WindowOptions {
        title: "nativyra audit app".into(),
        size: (800, 600),
        renderer: match () {
            _ if a.iter().any(|x| x == "--cpu") => Renderer::Cpu,
            _ if a.iter().any(|x| x == "--adaptive") => Renderer::Adaptive,
            _ => Renderer::Auto,
        },
        ..Default::default()
    };
    run(options, ui, app)
}
