//! Notifications from the desktop that are not part of using a control.
use crate::{SystemPreferences, Timer, WindowId};

/// Passed to `Application::event`. More kinds can be added, so match the ones
/// you need and return false for the rest.
#[derive(Debug)]
#[non_exhaustive]
pub enum Event {
    /// A timer started with `Window::after` or `Window::every` elapsed.
    Timer(Timer),
    /// Current settings, sent before the first layout and after changes.
    Preferences(SystemPreferences),
    /// Copying, cutting or pasting failed. The selection is unchanged.
    ClipboardFailed(ClipboardError),
    /// A window opened by this one closed, by failure if there is an error.
    /// Other windows are not affected.
    Closed {
        window: WindowId,
        error: Option<String>,
    },
}

/// The system clipboard could not be used, often because another program
/// holds it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClipboardError {
    /// True for copy and cut, false for paste.
    pub writing: bool,
    pub message: String,
}
impl std::fmt::Display for ClipboardError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(if self.writing {
            "clipboard not written: "
        } else {
            "clipboard not read: "
        })?;
        f.write_str(&self.message)
    }
}
impl std::error::Error for ClipboardError {}
