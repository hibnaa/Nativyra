//! Dialogs and the notification area, described without native types.
use std::path::PathBuf;

/// Why a system service could not be used.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ServiceError {
    /// There is no implementation for this operating system yet.
    Unsupported,
    Failed(String),
}
impl std::fmt::Display for ServiceError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unsupported => f.write_str("not available on this operating system"),
            Self::Failed(message) => f.write_str(message),
        }
    }
}
impl std::error::Error for ServiceError {}

/// The icon of a message.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Level {
    #[default]
    Info,
    Warning,
    Error,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Buttons {
    #[default]
    Ok,
    OkCancel,
    YesNo,
    YesNoCancel,
    RetryCancel,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    Ok,
    /// Also closing the message, where that is possible.
    Cancel,
    Yes,
    No,
    Retry,
}
/// A question or message with system buttons.
#[derive(Clone, Debug, Default)]
pub struct MessageBox {
    pub title: String,
    pub text: String,
    pub level: Level,
    pub buttons: Buttons,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Pick {
    /// One existing file.
    #[default]
    Open,
    /// One or more existing files.
    OpenMany,
    /// A file to write. The dialog asks before an existing one is chosen, and
    /// does not create it.
    Save,
    Folder,
}
#[derive(Clone, Debug, Default)]
pub struct FileDialog {
    pub pick: Pick,
    /// The system chooses a title when empty.
    pub title: String,
    /// Suggested file name.
    pub name: String,
    /// Where to start. The system remembers the last folder otherwise.
    pub folder: Option<PathBuf>,
    /// Labels with file extensions, without dots. No extensions match all
    /// files. Saving appends the first extension of the chosen entry.
    pub filters: Vec<(String, Vec<String>)>,
}

/// One entry of a tray menu.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrayItem {
    /// Chosen by the application and passed back in `TrayEvent::Menu`.
    pub id: u32,
    /// A line between entries when empty.
    pub label: String,
    pub enabled: bool,
    pub checked: bool,
}
impl TrayItem {
    pub fn new(id: u32, label: impl Into<String>) -> Self {
        Self {
            id,
            label: label.into(),
            enabled: true,
            checked: false,
        }
    }
    pub fn separator() -> Self {
        Self::new(0, "")
    }
}
#[derive(Clone, Debug, Default)]
pub struct TrayOptions {
    pub tooltip: String,
    /// Straight RGBA pixels with width and height. The system has a generic
    /// icon for applications without one.
    pub icon: Option<(Vec<u8>, u32, u32)>,
    pub menu: Vec<TrayItem>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrayEvent {
    /// The icon was clicked or activated with the keyboard.
    Activated,
    /// A menu entry was chosen.
    Menu(u32),
    /// The last notification was clicked.
    NotificationClicked,
}

/// Fallbacks for systems without an implementation.
#[cfg(not(windows))]
mod unsupported {
    use super::*;
    pub const DIALOGS: bool = false;
    pub fn message(_owner: Option<isize>, _message: &MessageBox) -> Result<Answer, ServiceError> {
        Err(ServiceError::Unsupported)
    }
    pub fn pick(_owner: Option<isize>, _dialog: &FileDialog) -> Result<Vec<PathBuf>, ServiceError> {
        Err(ServiceError::Unsupported)
    }
    /// An icon in the notification area. Never created on this system.
    pub struct Tray(std::convert::Infallible);
    impl Tray {
        pub fn new(
            _options: TrayOptions,
            _event: impl Fn(TrayEvent) + Send + 'static,
        ) -> Result<Self, ServiceError> {
            Err(ServiceError::Unsupported)
        }
        pub fn set_menu(&self, _menu: Vec<TrayItem>) {
            match self.0 {}
        }
        pub fn set_tooltip(&self, _tooltip: impl Into<String>) {
            match self.0 {}
        }
        pub fn notify(&self, _title: impl Into<String>, _text: impl Into<String>) {
            match self.0 {}
        }
    }
}
#[cfg(not(windows))]
pub use unsupported::*;
