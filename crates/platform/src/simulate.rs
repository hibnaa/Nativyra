//! Sends the messages of rare system events to a window of this process. The
//! system itself is not affected.
#![allow(unsafe_code)]
use std::ptr::null;
use windows_sys::Win32::{
    System::Threading::GetCurrentProcessId,
    UI::WindowsAndMessaging::{
        FindWindowW, GetWindowThreadProcessId, PBT_APMRESUMEAUTOMATIC, SendMessageW, WM_CLOSE,
        WM_ENDSESSION, WM_POWERBROADCAST, WM_QUERYENDSESSION,
    },
};

#[derive(Clone, Copy, Debug)]
pub enum Event {
    Close,
    Resume,
    /// The result is false when the application refuses.
    QueryEndSession,
    EndSession(bool),
}

/// A top-level window of this process.
pub fn find(title: &str) -> Option<isize> {
    let title: Vec<u16> = title.encode_utf16().chain([0]).collect();
    let mut process = 0;
    // SAFETY: the title ends with zero, and `process` outlives the call.
    let window = unsafe {
        let window = FindWindowW(null(), title.as_ptr());
        GetWindowThreadProcessId(window, &mut process);
        window
    };
    // SAFETY: takes no arguments.
    let own = process == unsafe { GetCurrentProcessId() };
    (own && !window.is_null()).then_some(window as isize)
}

/// Returns after the window handled the event.
pub fn send(window: isize, event: Event) -> bool {
    let (message, wide) = match event {
        Event::Close => (WM_CLOSE, 0),
        Event::Resume => (WM_POWERBROADCAST, PBT_APMRESUMEAUTOMATIC as usize),
        Event::QueryEndSession => (WM_QUERYENDSESSION, 0),
        Event::EndSession(ending) => (WM_ENDSESSION, ending as usize),
    };
    // SAFETY: none of these messages carries a pointer.
    unsafe { SendMessageW(window as _, message, wide, 0) != 0 }
}
