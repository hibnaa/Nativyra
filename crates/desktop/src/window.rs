//! The application's handle to its window.
use crate::{Application, Timer, Ui, WindowId, WindowOptions, schedule::Schedule};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::{Duration, Instant},
};

/// Requests that take effect after the current callback returns. Keep the
/// handle passed to `Application::attached`. Clones refer to the same window,
/// and a closed window ignores requests.
#[derive(Clone)]
pub struct Window {
    id: WindowId,
    local: Rc<Local>,
    desktop: Rc<Desktop>,
}

/// Requests collected for one window until the event loop picks them up.
#[derive(Default)]
pub(crate) struct Local {
    pub(crate) close: Cell<bool>,
    pub(crate) frame: Cell<bool>,
    pub(crate) schedule: RefCell<Schedule>,
    pub(crate) focus: Cell<bool>,
    pub(crate) title: RefCell<Option<String>>,
    pub(crate) closed: Cell<bool>,
}

/// A window to create at the next safe point.
pub(crate) struct Opening {
    pub(crate) window: Window,
    pub(crate) opener: WindowId,
    pub(crate) modal: bool,
    pub(crate) options: WindowOptions,
    pub(crate) ui: Ui,
    pub(crate) app: Box<dyn Application>,
}
/// Requests that concern all windows.
#[derive(Default)]
pub(crate) struct Desktop {
    last: Cell<u64>,
    pub(crate) openings: RefCell<Vec<Opening>>,
    pub(crate) quit: Cell<bool>,
}
impl Desktop {
    pub(crate) fn window(self: &Rc<Self>) -> Window {
        self.last.set(self.last.get() + 1);
        Window {
            id: WindowId(self.last.get()),
            local: Rc::default(),
            desktop: self.clone(),
        }
    }
}

impl Window {
    pub(crate) fn local(&self) -> &Local {
        &self.local
    }
    pub fn id(&self) -> WindowId {
        self.id
    }
    /// Open another window with its own controls, focus and application. The
    /// `connected` and `attached` methods of the application run before its
    /// first layout. Fonts are shared, so `WindowOptions::font` has no effect.
    ///
    /// Windows of one process share state through `Rc`, or wake each other with
    /// `Dispatcher::wake` and the Id of a control in the other window. This
    /// window receives `Event::Closed` when the new one is gone or could not
    /// be opened. It can close first without affecting the new one.
    pub fn open(&self, options: WindowOptions, ui: Ui, app: impl Application + 'static) -> Window {
        self.start_window(options, ui, Box::new(app), false)
    }
    /// Like `open`, but this window takes no input until the new one closes,
    /// and closing this window closes the new one as well.
    pub fn open_modal(
        &self,
        options: WindowOptions,
        ui: Ui,
        app: impl Application + 'static,
    ) -> Window {
        self.start_window(options, ui, Box::new(app), true)
    }
    fn start_window(
        &self,
        options: WindowOptions,
        ui: Ui,
        app: Box<dyn Application>,
        modal: bool,
    ) -> Window {
        let window = self.desktop.window();
        self.desktop.openings.borrow_mut().push(Opening {
            window: window.clone(),
            opener: self.id,
            modal,
            options,
            ui,
            app,
        });
        window
    }
    /// Close every window without asking, which ends `run`.
    pub fn quit(&self) {
        self.desktop.quit.set(true)
    }
    /// False once the window is gone.
    pub fn is_open(&self) -> bool {
        !self.local.closed.get()
    }
    /// Bring the window to the front, as far as the system allows it.
    pub fn focus(&self) {
        self.local.focus.set(true)
    }
    pub fn set_title(&self, title: impl Into<String>) {
        *self.local.title.borrow_mut() = Some(title.into());
    }
    /// Close the window without asking `Application::close_requested`.
    pub fn close(&self) {
        self.local.close.set(true)
    }
    /// Call `Application::frame` with the next frame, once. Return true there
    /// to continue. Hidden windows wait, and nothing runs without a request.
    pub fn request_frame(&self) {
        self.local.frame.set(true)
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
        let mut schedule = self.local.schedule.borrow_mut();
        schedule.add(Instant::now(), delay, repeat)
    }
    /// Returns false if the timer is unknown or has already elapsed.
    pub fn cancel(&self, timer: Timer) -> bool {
        self.local.schedule.borrow_mut().cancel(timer)
    }
}
