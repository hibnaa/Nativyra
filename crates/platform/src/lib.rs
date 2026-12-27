//! Operating system services that winit does not expose. This is the only
//! desktop crate with unsafe code, and every public function is safe to call.
//! A window is passed as its raw Win32 handle. Win32 rejects stale handles,
//! so a wrong one makes a call fail without touching memory.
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
