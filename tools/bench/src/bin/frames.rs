//! Presents real frames through the public renderer in its own window and logs each frame.
//! frames MODE N FRAMES WIDTH HEIGHT SCALE [--cpu] ; WGPU_BACKEND selects the API.
//! BEGIN/END on stdout wait for one stdin line each so a monitor can read counters.
use nativyra_bench::*;
use nativyra_core::{Rect, Viewport};
use nativyra_layout::Track;
use nativyra_render::{Scene, Text, gpu::Gpu, rgb};
use nativyra_ui::*;
use std::{num::NonZeroU32, sync::Arc, time::Instant};
use winit::{
    application::ApplicationHandler, dpi::PhysicalSize, event::WindowEvent, event_loop::*,
    window::*,
};

#[global_allocator]
static A: Counting = Counting;

/// Processor cycles of this thread.
#[cfg(windows)]
fn cycles() -> u64 {
    let mut c = 0;
    // SAFETY: the pseudo handle and the out pointer are valid.
    unsafe {
        windows_sys::Win32::System::WindowsProgramming::QueryThreadCycleTime(
            windows_sys::Win32::System::Threading::GetCurrentThread(),
            &mut c,
        )
    };
    c
}
#[cfg(not(windows))]
fn cycles() -> u64 {
    0
}
enum Out {
    Gpu(Box<Gpu>),
    Cpu(softbuffer::Surface<Arc<Window>, Arc<Window>>),
}
struct Row {
    scene: u64,
    present: u64,
    gap: u64,
    cyc: u64,
    up: u64,
}
struct App {
    mode: String,
    n: usize,
    frames: usize,
    size: (u32, u32),
    scale: f32,
    cpu: bool,
    window: Option<Arc<Window>>,
    out: Option<Out>,
    ui: Ui,
    text: Text,
    ids: Vec<Id>,
    table: Option<Table>,
    rows: Vec<Row>,
    i: usize,
    last: Instant,
    error: Option<String>,
    start: Instant,
}
fn draw_table(t: &mut Table, ui: &mut Ui) {
    t.draw(ui, |i, cells, row| {
        row.name = label(i);
        row.pieces = cells
            .iter()
            .enumerate()
            .map(|(c, r)| Piece::text(*r, format!("{} {}", c, i * (c + 3)), 13., Paint::TEXT))
            .collect();
    });
}
impl App {
    fn setup(&mut self) {
        let (w, h) = (
            self.size.0 as f32 / self.scale,
            self.size.1 as f32 / self.scale,
        );
        let ui = &mut self.ui;
        match self.mode.as_str() {
            "scroll" | "scrollpx" => {
                let mut t = Table::new(ui, None, 24.).unwrap();
                let cols = (0..self.n)
                    .map(|c| Column::new(format!("C{c}"), Track::FLEX))
                    .collect();
                t.set_columns(ui, cols);
                t.set_count(1_000_000);
                t.layout(ui, Rect::new(0., 0., w, h));
                draw_table(&mut t, ui);
                self.table = Some(t);
            }
            "overdraw" => {
                for _ in 0..self.n {
                    let p = ui.panel(Rect::new(0., 0., w, h), Paint(Ink::Accent, 8), 0.);
                    self.ids.push(p);
                }
            }
            _ => {
                let cw = 130.0f32;
                let cols = (w / cw).max(1.) as usize;
                let rows = self.n.div_ceil(cols);
                let ch = (h / rows as f32).clamp(18., 28.);
                for i in 0..self.n {
                    let r = Rect::new(
                        (i % cols) as f32 * cw,
                        (i / cols) as f32 * ch % h,
                        cw - 2.,
                        ch - 2.,
                    );
                    let id = if self.mode == "quads" || self.mode == "anim" {
                        ui.button("", Style::Normal)
                    } else {
                        ui.label(label(i), 13., Align::Start)
                    };
                    ui.set_bounds(id, r);
                    self.ids.push(id);
                }
            }
        }
    }
    fn step(&mut self) {
        let i = self.i;
        let ui = &mut self.ui;
        match self.mode.as_str() {
            "counter" => {
                let id = self.ids[0];
                ui.set_text(id, &format!("Frame {i}"));
            }
            "last" => {
                let id = *self.ids.last().unwrap();
                ui.set_text(id, &format!("Frame {i}"));
            }
            "anim" => {
                for (j, id) in self.ids.iter().enumerate() {
                    let mut r = ui.bounds(*id).unwrap();
                    r.x += if (i / 30 + j).is_multiple_of(2) {
                        0.5
                    } else {
                        -0.5
                    };
                    ui.set_bounds(*id, r);
                }
            }
            "scroll" | "scrollpx" => {
                let t = self.table.as_mut().unwrap();
                t.scroll(if self.mode == "scroll" { 24. } else { 3. });
                draw_table(t, ui);
            }
            "resize" => {
                let k = (i % 120).abs_diff(60) as u32 * 6;
                let _ = self
                    .window
                    .as_ref()
                    .unwrap()
                    .request_inner_size(PhysicalSize::new(self.size.0 - k, self.size.1 - k));
            }
            _ => {}
        }
    }
    fn frame(&mut self) -> Result<(), String> {
        let c0 = cycles();
        let t0 = Instant::now();
        self.step();
        let s = self.window.as_ref().unwrap().inner_size();
        let Some(v) = Viewport::new(s.width, s.height, self.scale) else {
            return Ok(());
        };
        let scene = self.ui.scene(v, &mut self.text);
        let t1 = Instant::now();
        let damage = self.ui.take_damage(v);
        let mut up = 0;
        match self.out.as_mut().unwrap() {
            Out::Gpu(g) => {
                g.present(&scene).map_err(|e| e.to_string())?;
                up = g.last_image_upload_bytes();
            }
            Out::Cpu(c) => {
                c.resize(
                    NonZeroU32::new(s.width).unwrap(),
                    NonZeroU32::new(s.height).unwrap(),
                )
                .map_err(|e| e.to_string())?;
                let mut b = c.buffer_mut().map_err(|e| e.to_string())?;
                let d = if b.age() == 1 {
                    damage.unwrap_or(Scene::new(1, 1, 0).bounds())
                } else {
                    scene.bounds()
                };
                scene.paint(&mut b, d)?;
                b.present().map_err(|e| e.to_string())?;
            }
        }
        let t2 = Instant::now();
        self.rows.push(Row {
            scene: (t1 - t0).as_nanos() as u64,
            present: (t2 - t1).as_nanos() as u64,
            gap: (t2 - self.last).as_nanos() as u64,
            cyc: cycles() - c0,
            up,
        });
        self.last = t2;
        Ok(())
    }
}
fn sync(mark: &str) {
    println!("{mark}");
    let _ = std::io::stdin().read_line(&mut String::new());
}
impl ApplicationHandler for App {
    fn resumed(&mut self, e: &ActiveEventLoop) {
        let w = Arc::new(
            e.create_window(
                Window::default_attributes()
                    .with_title("nativyra audit frames")
                    .with_decorations(self.mode == "resize")
                    .with_resizable(self.mode == "resize")
                    .with_inner_size(PhysicalSize::new(self.size.0, self.size.1)),
            )
            .unwrap(),
        );
        w.set_outer_position(winit::dpi::PhysicalPosition::new(0, 0));
        self.out = Some(if self.cpu {
            let c = softbuffer::Context::new(w.clone()).unwrap();
            Out::Cpu(softbuffer::Surface::new(&c, w.clone()).unwrap())
        } else {
            Out::Gpu(Box::new(Gpu::desktop(w.clone()).unwrap()))
        });
        self.setup();
        self.window = Some(w.clone());
        w.request_redraw();
    }
    fn window_event(&mut self, e: &ActiveEventLoop, _: WindowId, ev: WindowEvent) {
        match ev {
            WindowEvent::CloseRequested => e.exit(),
            WindowEvent::RedrawRequested => {
                if self.i == 30 {
                    let s = self.window.as_ref().unwrap().inner_size();
                    eprintln!("size {}x{}", s.width, s.height);
                    sync("BEGIN");
                    self.rows.clear();
                    self.last = Instant::now();
                    self.start = self.last;
                }
                if let Err(x) = self.frame() {
                    self.error = Some(x);
                    e.exit();
                    return;
                }
                self.i += 1;
                if self.i >= self.frames + 30 {
                    let wall = self.start.elapsed();
                    sync("END");
                    let ghz = 3.5; // Nominal TSC rate of the test machine.
                    let col = |f: fn(&Row) -> u64| stats(self.rows.iter().skip(1).map(f).collect());
                    for (name, s) in [
                        ("scene", col(|r| r.scene)),
                        ("present_wall", col(|r| r.present)),
                        ("interval", col(|r| r.gap)),
                        (
                            "thread_cpu",
                            stats(
                                self.rows
                                    .iter()
                                    .skip(1)
                                    .map(|r| (r.cyc as f64 / ghz) as u64)
                                    .collect(),
                            ),
                        ),
                        ("upload_bytes", col(|r| r.up)),
                    ] {
                        println!(
                            "STAT,{name},{},{:.0},{},{},{},{},{}",
                            s.n, s.mean, s.p50, s.p95, s.p99, s.min, s.max
                        );
                    }
                    println!("WALL,{}", wall.as_nanos());
                    e.exit();
                } else {
                    self.window.as_ref().unwrap().request_redraw();
                }
            }
            _ => {}
        }
    }
}
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let p = |i: usize| a[i].parse::<f32>().unwrap();
    let events = EventLoop::new().unwrap();
    events.set_control_flow(ControlFlow::Wait);
    let _ = rgb(0);
    let mut app = App {
        mode: a[0].clone(),
        n: p(1) as usize,
        frames: p(2) as usize,
        size: (p(3) as u32, p(4) as u32),
        scale: p(5),
        cpu: a.iter().any(|x| x == "--cpu"),
        window: None,
        out: None,
        ui: Ui::default(),
        text: Text::default(),
        ids: vec![],
        table: None,
        rows: vec![],
        i: 0,
        last: Instant::now(),
        error: None,
        start: Instant::now(),
    };
    events.run_app(&mut app).unwrap();
    if let Some(e) = app.error {
        println!("ERROR,frame {},{e}", app.i);
        std::process::exit(3)
    }
}
