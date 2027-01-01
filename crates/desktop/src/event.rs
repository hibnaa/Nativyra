//! Notifications from the desktop that are not part of using a control.
use crate::{
    Answer, Dialog, Id, Image, ServiceError, SystemPreferences, Timer, TrayEvent, WindowId,
};
use std::path::PathBuf;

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
    /// Files or folders were pasted into the focused text field, which has no
    /// use for them.
    PastedFiles(Vec<PathBuf>),
    /// A picture was pasted into the focused text field. Only with the feature
    /// `images`. `Image::to_png` turns it into a file.
    PastedImage(Image),
    /// Typed or pasted text did not fit into this text field, and so many
    /// bytes at its end are missing. See `Ui::set_max_len`.
    Truncated { field: Id, bytes: usize },
    /// A window opened by this one closed, by failure if there is an error.
    /// Other windows are not affected.
    Closed {
        window: WindowId,
        error: Option<String>,
    },
    /// A message box shown with `Window::message` closed.
    Answered {
        dialog: Dialog,
        answer: Result<Answer, ServiceError>,
    },
    /// A dialog shown with `Window::pick` closed. No paths were chosen if the
    /// user cancelled.
    Picked {
        dialog: Dialog,
        paths: Result<Vec<PathBuf>, ServiceError>,
    },
    /// Use of the icon added with `Window::tray`.
    Tray(TrayEvent),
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
