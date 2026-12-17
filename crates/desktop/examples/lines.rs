//! Read-only UTF-8 line navigator with fixed-height recycling.
use nativyra::*;
use std::{fmt::Write, fs::File, io::Read};

struct Lines<'a> {
    lines: Vec<&'a str>,
    list: VirtualList,
    status: Id,
    query: Id,
    bounds: Rect,
    header: Flow,
}
impl Lines<'_> {
    fn show(&mut self, ui: &mut Ui, offset: f64) -> bool {
        let old = self.list.offset();
        let rows = self
            .list
            .show(ui, self.bounds, self.lines.len(), offset, |i, out| {
                let line = self.lines[i];
                let end = line.floor_char_boundary(512.min(line.len()));
                write!(
                    out,
                    "{}  {}{}",
                    i + 1,
                    &line[..end],
                    if end < line.len() { "…" } else { "" }
                )
                .unwrap();
            });
        rows.is_some() && old != self.list.offset()
    }
}
impl Application for Lines<'_> {
    fn layout(&mut self, ui: &mut Ui, bounds: Rect) {
        let r = bounds.inset(12.);
        let header = self.header.arrange(
            r,
            36.,
            8.,
            &[
                Track::new(180., 320., 1.).unwrap(),
                Track::new(210., f32::INFINITY, 2.).unwrap(),
            ],
        );
        ui.set_bounds(self.status, header[0]);
        ui.set_bounds(self.query, header[1]);
        let y = header[1].y + header[1].h + 8.;
        self.bounds = Rect::new(r.x, y, r.w, r.y + r.h - y);
        self.show(ui, self.list.offset());
    }
    fn activate(&mut self, ui: &mut Ui, id: Id) {
        if let Some(index) = self.list.index(id) {
            ui.set_text(
                self.status,
                &format!("Line {} of {}", index + 1, self.lines.len()),
            );
        }
    }
    fn scroll(&mut self, ui: &mut Ui, pixels: f64) -> bool {
        self.show(ui, self.list.offset() + pixels)
    }
    fn shortcut(&mut self, ui: &mut Ui, key: &Key) -> bool {
        match key {
            Key::Named(NamedKey::Enter) if ui.editing() == Some(self.query) => {
                let needle = ui.text(self.query).unwrap();
                if !needle.is_empty()
                    && let Some(i) = self.lines.iter().position(|line| line.contains(needle))
                {
                    self.show(ui, i as f64 * 32.);
                    ui.set_text(
                        self.status,
                        &format!("Line {} of {}", i + 1, self.lines.len()),
                    );
                } else {
                    ui.set_text(self.status, "No match");
                }
                true
            }
            Key::Named(NamedKey::Home) => self.show(ui, 0.),
            Key::Named(NamedKey::End) => self.show(ui, f64::MAX),
            Key::Named(NamedKey::PageUp) => self.scroll(ui, -f64::from(self.bounds.h)),
            Key::Named(NamedKey::PageDown) => self.scroll(ui, self.bounds.h.into()),
            Key::Named(NamedKey::ArrowDown) => self.scroll(ui, 32.),
            Key::Named(NamedKey::ArrowUp) => self.scroll(ui, -32.),
            _ => false,
        }
    }
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = std::env::args_os().nth(1).ok_or("pass a UTF-8 text file")?;
    const LIMIT: u64 = 32 * 1024 * 1024;
    let mut input = String::new();
    File::open(path)?
        .take(LIMIT + 1)
        .read_to_string(&mut input)?;
    if input.len() as u64 > LIMIT {
        return Err("file exceeds 32 MiB".into());
    }
    let lines: Vec<_> = input.lines().take(1_000_001).collect();
    if lines.len() > 1_000_000 {
        return Err("file exceeds one million lines".into());
    }
    let mut ui = Ui::default();
    let status = ui.label(format!("{} lines", lines.len()), 18., Align::Start);
    ui.set_live(status, true);
    let query = ui.text_input("").unwrap();
    ui.set_name(query, "Find in lines");
    let list = VirtualList::new(&mut ui, 32., 2).unwrap();
    let app = Lines {
        lines,
        list,
        status,
        query,
        bounds: Rect::default(),
        header: Flow::default(),
    };
    run(
        WindowOptions {
            title: "Nativyra Lines".into(),
            minimum: (320, 200),
            ..Default::default()
        },
        ui,
        app,
    )
}
