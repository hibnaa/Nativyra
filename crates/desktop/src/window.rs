//! The application's handle to its window.
use crate::{
    Application, Event, FileDialog, MessageBox, ServiceError, Timer, Tray, TrayOptions, Ui,
    WindowId, WindowOptions, schedule::Schedule,
};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    sync::Arc,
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
    pub(crate) dialogs: RefCell<Vec<(Dialog, Request)>>,
}

/// Identifies the answer to a dialog.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Dialog(u64);
pub(crate) enum Request {
    Message(MessageBox),
    Pick(FileDialog),
}

/// Queue an event for a window from any thread.
pub(crate) type Post = Arc<dyn Fn(WindowId, Event) + Send + Sync>;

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
pub(crate) struct Desktop {
    last: Cell<u64>,
    pub(crate) post: Post,
    pub(crate) openings: RefCell<Vec<Opening>>,
    pub(crate) quit: Cell<bool>,
}
impl Desktop {
    pub(crate) fn new(post: Post) -> Self {
        Self {
            last: Cell::new(0),
            post,
            openings: RefCell::default(),
            quit: Cell::new(false),
        }
    }
    fn next(&self) -> u64 {
        self.last.set(self.last.get() + 1);
        self.last.get()
    }
    pub(crate) fn window(self: &Rc<Self>) -> Window {
        Window {
            id: WindowId(self.next()),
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
    /// Show a system message box. `Event::Answered` brings the answer. The
    /// window takes no input until then, but it and all others keep drawing.
    pub fn message(&self, message: MessageBox) -> Result<Dialog, ServiceError> {
        self.ask(Request::Message(message))
    }
    /// Let the user choose files or a folder. `Event::Picked` brings the
    /// paths. The window takes no input until then.
    pub fn pick(&self, dialog: FileDialog) -> Result<Dialog, ServiceError> {
        self.ask(Request::Pick(dialog))
    }
    fn ask(&self, request: Request) -> Result<Dialog, ServiceError> {
        if !nativyra_platform::DIALOGS {
            return Err(ServiceError::Unsupported);
        }
        let dialog = Dialog(self.desktop.next());
        self.local.dialogs.borrow_mut().push((dialog, request));
        Ok(dialog)
    }
    /// Add an icon to the notification area. This window receives its events
    /// as `Event::Tray`. The icon stays while the application keeps the value.
    pub fn tray(&self, options: TrayOptions) -> Result<Tray, ServiceError> {
        let (post, id) = (self.desktop.post.clone(), self.id);
        Tray::new(options, move |event| post(id, Event::Tray(event)))
    }
    /// Open an `http`, `https` or `mailto` address in the browser or mail
    /// program of the user. Others are refused, so a link in text from
    /// elsewhere cannot start programs.
    pub fn open_address(&self, address: &str) -> Result<(), ServiceError> {
        nativyra_platform::open_address(address)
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

/// Run a dialog on its own thread. A modal loop inside a callback would hold up
/// the events and frames of all windows.
pub(crate) fn show(
    post: &Post,
    window: WindowId,
    owner: Option<isize>,
    (dialog, request): (Dialog, Request),
) {
    let picking = matches!(request, Request::Pick(_));
    let answer = post.clone();
    let thread = std::thread::Builder::new()
        .name("nativyra-dialog".into())
        .spawn(move || {
            let event = match request {
                Request::Message(message) => Event::Answered {
                    dialog,
                    answer: nativyra_platform::message(owner, &message),
                },
                Request::Pick(options) => Event::Picked {
                    dialog,
                    paths: nativyra_platform::pick(owner, &options),
                },
            };
            answer(window, event)
        });
    if let Err(e) = thread {
        let error = ServiceError::Failed(e.to_string());
        let event = if picking {
            let paths = Err(error);
            Event::Picked { dialog, paths }
        } else {
            let answer = Err(error);
            Event::Answered { dialog, answer }
        };
        post(window, event)
    }
}
