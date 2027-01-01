//! Operating system services that winit does not expose. This is the only
//! desktop crate with unsafe code, and every public function is safe to call.
//! A window is passed as its raw Win32 handle. Win32 rejects stale handles,
//! so a wrong one makes a call fail without touching memory.
mod link;
mod services;
pub use link::open_address;
pub use services::*;
#[cfg(target_os = "linux")]
mod libraries;
#[cfg(target_os = "linux")]
pub use libraries::missing_library;
#[cfg(windows)]
mod canvas;
#[cfg(windows)]
pub use canvas::Canvas;
#[cfg(windows)]
mod dialog;
#[cfg(windows)]
pub use dialog::{DIALOGS, message, pick};
#[cfg(windows)]
mod tray;
#[cfg(windows)]
pub use tray::Tray;
#[cfg(windows)]
mod input;
#[cfg(windows)]
mod preferences;
#[cfg(windows)]
mod watch;
#[cfg(windows)]
pub use input::*;
#[cfg(windows)]
pub use preferences::*;
#[cfg(windows)]
pub use watch::*;
#[cfg(all(windows, feature = "simulate"))]
pub mod simulate;
