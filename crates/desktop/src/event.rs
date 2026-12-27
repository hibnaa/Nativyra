//! Notifications from the desktop that are not part of using a control.
use crate::{SystemPreferences, Timer};

/// Passed to `Application::event`. More kinds can be added, so match the ones
/// you need and return false for the rest.
#[derive(Debug)]
#[non_exhaustive]
pub enum Event {
    /// A timer started with `Window::after` or `Window::every` elapsed.
    Timer(Timer),
    /// Current settings, sent before the first layout and after changes.
    Preferences(SystemPreferences),
}
