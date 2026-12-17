//! Read-only UTF-8 line navigator with fixed-height recycling.
use nativyra::*;
use std::{fmt::Write, fs::File, io::Read, sync::Arc};

struct Document {
    text: String,
    offsets: Vec<u32>,
}
impl Document {
    fn new(text: String) -> Result<Self, &'static str> {
        if text.len() > 32 * 1024 * 1024 {
            return Err("file exceeds 32 MiB");
        }
        let mut offsets = vec![0];
        for part in text.split_inclusive('\n') {
            if offsets.len() > 1_000_000 {
                return Err("file exceeds one million lines");
            }
            offsets.push(offsets.last().unwrap() + part.len() as u32);
        }
        Ok(Self { text, offsets })
    }
    fn len(&self) -> usize {
        self.offsets.len() - 1
    }
    fn line(&self, i: usize) -> &str {
        let part = &self.text[self.offsets[i] as usize..self.offsets[i + 1] as usize];
        part.strip_suffix("\r\n")
            .or_else(|| part.strip_suffix('\n'))
            .unwrap_or(part)
    }
    fn find(&self, needle: &str, cancel: &Cancellation) -> Option<usize> {
        if needle.is_empty() {
            return None;
        }
        for i in 0..self.len() {
            if i % 256 == 0 && cancel.cancelled() {
                return None;
            }
            if self.line(i).contains(needle) {
                return Some(i);
            }
        }
        None
    }
}

struct Lines {
    lines: Arc<Document>,
    search: Option<Worker<String, Option<usize>>>,
    list: VirtualList,
    status: Id,
    query: Id,
    bounds: Rect,
    header: Flow,
    selected: Option<usize>,
}
impl Lines {
    fn show(&mut self, ui: &mut Ui, offset: f64) -> bool {
        let old = self.list.offset();
        let rows = self
            .list
            .show(ui, self.bounds, self.lines.len(), offset, |i, out| {
                let line = self.lines.line(i);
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
        if let Some(id) = self.selected.and_then(|i| self.list.row(i)) {
            ui.set_style(id, Style::Accent);
        }
        rows.is_some() && old != self.list.offset()
    }
    fn select(&mut self, ui: &mut Ui, index: usize) {
        if let Some(old) = self.selected.and_then(|i| self.list.row(i)) {
            ui.set_style(old, Style::Normal);
        }
        self.selected = Some(index);
        if let Some(id) = self.list.row(index) {
            ui.set_style(id, Style::Accent)
        }
        ui.set_text(
            self.status,
            &format!("Line {} of {}", index + 1, self.lines.len()),
        );
    }
}
impl Application for Lines {
    fn connected(&mut self, dispatcher: Dispatcher) -> std::io::Result<()> {
        let lines = self.lines.clone();
        self.search = Some(
            dispatcher.worker(self.query, move |needle: String, cancel| {
                lines.find(&needle, cancel)
            })?,
        );
        Ok(())
    }
    fn wake(&mut self, ui: &mut Ui, target: Id) -> bool {
        if target != self.query {
            return false;
        }
        let Some(result) = self.search.as_mut().and_then(Worker::take) else {
            return false;
        };
        let Ok(result) = result else {
            ui.set_text(self.status, "Search failed");
            return true;
        };
        if let Some(i) = result {
            self.show(ui, i as f64 * 32.);
            self.select(ui, i);
        } else {
            ui.set_text(self.status, "No match");
        }
        true
    }
    fn edited(&mut self, ui: &mut Ui, target: Id) {
        if target == self.query {
            if let Some(worker) = &mut self.search {
                worker.cancel()
            }
            ui.set_text(self.status, &format!("{} lines", self.lines.len()));
        }
    }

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
    fn route(&mut self, ui: &mut Ui, event: Activation) -> Propagation {
        match event.phase {
            Phase::Capture if event.current == self.list.group() => {
                if let Some(worker) = self.search.as_mut() {
                    worker.cancel();
                }
            }
            Phase::Target => self.activate(ui, event.target),
            _ => {}
        }
        Propagation::Continue
    }
    fn activate(&mut self, ui: &mut Ui, id: Id) {
        if let Some(index) = self.list.index(id) {
            self.select(ui, index)
        }
    }
    fn scroll(&mut self, ui: &mut Ui, pixels: f64) -> bool {
        self.show(ui, self.list.offset() + pixels)
    }
    fn shortcut(&mut self, ui: &mut Ui, key: &Key) -> bool {
        match key {
            Key::Named(NamedKey::Enter) if ui.editing() == Some(self.query) => {
                let needle = ui.text(self.query).unwrap().to_owned();
                let worker = self
                    .search
                    .as_mut()
                    .expect("connected before event delivery");
                let status = if needle.is_empty() {
                    worker.cancel();
                    "No match"
                } else if worker.request(needle) {
                    "Searching…"
                } else {
                    "Search unavailable"
                };
                ui.set_text(self.status, status);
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
    let lines = Arc::new(Document::new(input)?);
    let mut ui = Ui::default();
    let status = ui.label(format!("{} lines", lines.len()), 18., Align::Start);
    ui.set_live(status, true);
    let query = ui.text_input("").unwrap();
    ui.set_name(query, "Find in lines");
    let list = VirtualList::new(&mut ui, 32., 2).unwrap();
    ui.set_tokens(
        list.group(),
        Tokens {
            radius: Some(4.),
            surface: Some(0x192235),
            ..Default::default()
        },
    );
    let app = Lines {
        lines,
        search: None,
        list,
        status,
        query,
        bounds: Rect::default(),
        header: Flow::default(),
        selected: None,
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

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn compact_index_matches_utf8_lines() {
        for s in ["", "a", "a\r", "\r\n", "a\n\n", "a\r\n東京\nİşlem"] {
            let doc = Document::new(s.to_owned()).unwrap();
            assert_eq!(
                (0..doc.len()).map(|i| doc.line(i)).collect::<Vec<_>>(),
                s.lines().collect::<Vec<_>>()
            );
            assert_eq!(
                doc.find("東京", &Cancellation::default()),
                s.lines().position(|l| l.contains("東京"))
            );
        }
    }
}
