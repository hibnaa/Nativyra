//! The application's handle to its window.
use crate::{Timer, schedule::Schedule};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::{Duration, Instant},
};

/// Requests that take effect after the current callback returns. Keep the
/// handle passed to `Application::attached`. Clones refer to the same window,
/// and a closed window ignores requests.
#[derive(Clone)]
pub struct Window(Rc<Local>);

/// Requests collected for one window until the event loop picks them up.
#[derive(Default)]
pub(crate) struct Local {
    pub(crate) close: Cell<bool>,
    pub(crate) frame: Cell<bool>,
    pub(crate) schedule: RefCell<Schedule>,
}
impl Window {
    pub(crate) fn new(local: Rc<Local>) -> Self {
        Self(local)
    }
    /// Close the window without asking `Application::close_requested`.
    pub fn close(&self) {
        self.0.close.set(true)
    }
    /// Call `Application::frame` with the next frame, once. Return true there
    /// to continue. Hidden windows wait, and nothing runs without a request.
    pub fn request_frame(&self) {
        self.0.frame.set(true)
    }
    /// Deliver `Event::Timer` once. The event loop sleeps until then.
    pub fn after(&self, delay: Duration) -> Timer {
        self.start(delay, false)
    }
    /// Deliver `Event::Timer` periodically until cancelled. Periods missed
    /// while the application was busy are skipped.
    pub fn every(&self, period: Duration) -> Timer {
        self.start(period, true)
    }
    fn start(&self, delay: Duration, repeat: bool) -> Timer {
        let mut schedule = self.0.schedule.borrow_mut();
        schedule.add(Instant::now(), delay, repeat)
    }
    /// Returns false if the timer is unknown or has already elapsed.
    pub fn cancel(&self, timer: Timer) -> bool {
        self.0.schedule.borrow_mut().cancel(timer)
    }
}
