//! The application's handle to its window.
use std::{cell::Cell, rc::Rc};

/// Requests that take effect after the current callback returns. Keep the
/// handle passed to `Application::attached`. Clones refer to the same window,
/// and a closed window ignores requests.
#[derive(Clone)]
pub struct Window(Rc<Local>);

/// Requests collected for one window until the event loop picks them up.
#[derive(Default)]
pub(crate) struct Local {
    pub(crate) close: Cell<bool>,
}
impl Window {
    pub(crate) fn new(local: Rc<Local>) -> Self {
        Self(local)
    }
    /// Close the window without asking `Application::close_requested`.
    pub fn close(&self) {
        self.0.close.set(true)
    }
}
