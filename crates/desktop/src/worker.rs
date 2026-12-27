//! Coalescing background work. The UI thread owns the receiver.
use crate::Id;
use std::{
    io,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
};

/// Wake the UI for a live target without polling the event loop.
#[derive(Clone)]
pub struct Dispatcher(pub(crate) Arc<dyn Fn(Id) -> bool + Send + Sync>);

#[derive(Clone, Default)]
pub struct Cancellation(Arc<AtomicBool>);
impl Cancellation {
    /// Check between units of work. Running work is never forcibly interrupted.
    pub fn cancelled(&self) -> bool {
        self.0.load(Ordering::Acquire)
    }
    fn cancel(&self) {
        self.0.store(true, Ordering::Release)
    }
}

struct Slot<I, O> {
    input: Option<(I, Cancellation)>,
    output: Option<thread::Result<O>>,
    notified: bool,
}

/// One running job and at most one queued replacement. A newer request
/// invalidates pending results, even when the older job ignores cancellation.
pub struct Worker<I, O> {
    slot: Arc<Mutex<Slot<I, O>>>,
    notify: mpsc::SyncSender<()>,
    current: Cancellation,
}
impl Dispatcher {
    /// Request `Application::wake` for a target from any thread. Returns false
    /// after the event loop has ended.
    pub fn wake(&self, target: Id) -> bool {
        (self.0)(target)
    }
    pub fn worker<I: Send + std::panic::UnwindSafe + 'static, O: Send + 'static>(
        &self,
        target: Id,
        work: impl Fn(I, &Cancellation) -> O + std::panic::RefUnwindSafe + Send + 'static,
    ) -> io::Result<Worker<I, O>> {
        let (notify, rx) = mpsc::sync_channel(1);
        let slot = Arc::new(Mutex::new(Slot::<I, O> {
            input: None,
            output: None,
            notified: false,
        }));
        let shared = slot.clone();
        let wake = self.0.clone();
        thread::Builder::new()
            .name("nativyra-worker".into())
            .spawn(move || {
                while rx.recv().is_ok() {
                    let pending = shared.lock().unwrap().input.take();
                    let Some((input, cancel)) = pending else {
                        continue;
                    };
                    if cancel.cancelled() {
                        continue;
                    }
                    let value = std::panic::catch_unwind(|| work(input, &cancel));
                    let send = {
                        let mut state = shared.lock().unwrap();
                        if cancel.cancelled() {
                            continue;
                        }
                        state.output = Some(value);
                        !std::mem::replace(&mut state.notified, true)
                    };
                    if send && !wake(target) {
                        break;
                    }
                }
            })?;
        Ok(Worker {
            slot,
            notify,
            current: Cancellation::default(),
        })
    }
}
impl<I, O> Worker<I, O> {
    /// Returns false if the worker has exited.
    pub fn request(&mut self, input: I) -> bool {
        self.cancel();
        self.current = Cancellation::default();
        self.slot.lock().unwrap().input = Some((input, self.current.clone()));
        !matches!(
            self.notify.try_send(()),
            Err(mpsc::TrySendError::Disconnected(()))
        )
    }
    pub fn cancel(&mut self) {
        self.current.cancel();
        // Drop application-owned data after releasing the slot lock.
        let _discarded = {
            let mut state = self.slot.lock().unwrap();
            (state.input.take(), state.output.take())
        };
    }
    /// Call from Application::wake, including for a cancelled request.
    /// An unwinding task panic is delivered as Err. Later requests can still run.
    pub fn take(&mut self) -> Option<thread::Result<O>> {
        let mut state = self.slot.lock().unwrap();
        state.notified = false;
        state.output.take()
    }
}
impl<I, O> Drop for Worker<I, O> {
    fn drop(&mut self) {
        self.cancel()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Style, Ui};
    use std::time::Duration;
    #[test]
    fn panicking_task_wakes_receiver_and_allows_recovery() {
        let mut ui = Ui::default();
        let id = ui.button("Retry", Style::Normal);
        let (tx, rx) = mpsc::channel();
        let dispatcher = Dispatcher(Arc::new(move |target| tx.send(target).is_ok()));
        let mut worker = dispatcher
            .worker(id, |n, _| {
                assert_ne!(n, 0);
                12 / n
            })
            .unwrap();
        worker.request(0);
        rx.recv_timeout(Duration::from_secs(5)).unwrap();
        assert!(worker.take().unwrap().is_err());
        worker.request(2);
        rx.recv_timeout(Duration::from_secs(5)).unwrap();
        assert_eq!(worker.take().unwrap().unwrap(), 6);
    }
    #[test]
    fn in_flight_and_queued_work_are_superseded() {
        let mut ui = Ui::default();
        let id = ui.button("Find", Style::Normal);
        let (signal, woken) = mpsc::channel();
        let dispatch = Dispatcher(Arc::new(move |target| signal.send(target).is_ok()));
        let (ready, started) = mpsc::channel();
        let (resume, block) = mpsc::channel();
        let mut worker = dispatch
            .worker(id, move |n, cancel| {
                ready.send(n).unwrap();
                if n == 1 {
                    block.recv().unwrap();
                    assert!(cancel.cancelled())
                }
                n
            })
            .unwrap();
        let timeout = Duration::from_secs(5);
        assert!(worker.request(1));
        assert_eq!(started.recv_timeout(timeout).unwrap(), 1);
        assert!(worker.request(2));
        assert!(worker.request(3));
        resume.send(()).unwrap();
        assert_eq!(started.recv_timeout(timeout).unwrap(), 3);
        assert_eq!(woken.recv_timeout(timeout).unwrap(), id);
        assert_eq!(worker.take().unwrap().unwrap(), 3);
        assert!(worker.take().is_none());
        assert!(worker.request(4));
        assert_eq!(woken.recv_timeout(timeout).unwrap(), id);
        worker.cancel();
        assert!(worker.take().is_none());
        ui.remove(id);
        assert_eq!(ui.resolve(id.raw()), None);
    }
}
