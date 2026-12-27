//! Long work on another thread, with progress and a way to stop it. The
//! window stays responsive all the time.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
use nativyra::*;
use std::sync::{
    Arc,
    atomic::{AtomicU32, Ordering},
};

const LIMIT: u32 = 20_000_000;
const STEP: u32 = 50_000;

/// Counts prime numbers. None when it was stopped.
fn count(limit: u32, cancel: &Cancellation, progress: impl Fn(u32)) -> Option<u32> {
    let mut found = 0;
    for n in 2..limit {
        if n % STEP == 0 {
            if cancel.cancelled() {
                return None;
            }
            progress(n);
        }
        let divisors = (2..).take_while(|d| d * d <= n);
        found += u32::from(divisors.into_iter().all(|d| n % d != 0));
    }
    Some(found)
}

struct App {
    start: Id,
    stop: Id,
    bar: Id,
    status: Id,
    worker: Option<Worker<u32, Option<u32>>>,
    done: Arc<AtomicU32>,
}
impl App {
    fn new(ui: &mut Ui) -> Self {
        let page = ui.group(Rect::default());
        ui.build(page, |b| {
            let status = b.label("Counts prime numbers").id();
            b.ui().set_live(status, true);
            let bar = b.progress("Progress", Some(0.)).id();
            b.row(|b| Self {
                start: b.button("Start").accent().id(),
                stop: b.button("Stop").disabled().id(),
                bar,
                status,
                worker: None,
                done: Arc::default(),
            })
        })
    }
    fn running(&self, ui: &mut Ui, running: bool) {
        ui.set_enabled(self.start, !running);
        ui.set_enabled(self.stop, running);
    }
}
impl Application for App {
    fn connected(&mut self, dispatcher: Dispatcher) -> std::io::Result<()> {
        let (done, bar) = (self.done.clone(), self.bar);
        let wake = std::panic::AssertUnwindSafe(dispatcher.clone());
        let work = move |limit: u32, cancel: &Cancellation| {
            count(limit, cancel, |n| {
                done.store(n, Ordering::Relaxed);
                wake.wake(bar);
            })
        };
        self.worker = Some(dispatcher.worker(self.status, work)?);
        Ok(())
    }
    fn wake(&mut self, ui: &mut Ui, target: Id) -> bool {
        if target == self.bar {
            let part = f64::from(self.done.load(Ordering::Relaxed)) / f64::from(LIMIT);
            return ui.set_progress(self.bar, Some(part));
        }
        let Some(result) = self.worker.as_mut().and_then(Worker::take) else {
            return false;
        };
        let text = match result {
            Ok(Some(found)) => format!("Found {found}"),
            Ok(None) => "Stopped".to_owned(),
            Err(_) => "The work failed".to_owned(),
        };
        ui.set_text(self.status, &text);
        self.running(ui, false);
        true
    }
    fn activate(&mut self, ui: &mut Ui, id: Id) {
        let Some(worker) = &mut self.worker else {
            return;
        };
        if id == self.start {
            worker.request(LIMIT);
            ui.set_text(self.status, "Working…");
            self.running(ui, true);
        } else if id == self.stop {
            worker.cancel();
            ui.set_text(self.status, "Stopped");
            self.running(ui, false);
        }
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut ui = Ui::default();
    let app = App::new(&mut ui);
    let options = WindowOptions {
        title: "Background work".into(),
        size: (400, 170),
        ..Default::default()
    };
    run(options, ui, app)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn counts() {
        assert_eq!(count(100, &Cancellation::default(), |_| {}), Some(25));
    }
}
