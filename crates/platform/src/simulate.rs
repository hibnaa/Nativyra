//! Sends the messages of rare system events to a window of this process. The
//! system itself is not affected.
#![allow(unsafe_code)]
use std::ptr::null;
use windows_sys::Win32::{
    Foundation::{HWND, POINT},
    Graphics::Gdi::ClientToScreen,
    System::Threading::GetCurrentProcessId,
    UI::{
        Input::KeyboardAndMouse::{MAPVK_VK_TO_VSC, MapVirtualKeyW},
        Input::Pointer::{
            InitializeTouchInjection, InjectTouchInput, POINTER_FLAG_DOWN, POINTER_FLAG_INCONTACT,
            POINTER_FLAG_INRANGE, POINTER_FLAG_UP, POINTER_FLAG_UPDATE, POINTER_TOUCH_INFO,
            TOUCH_FEEDBACK_NONE,
        },
        WindowsAndMessaging::{
            FindWindowW, GetWindowThreadProcessId, HWND_TOPMOST, PBT_APMRESUMEAUTOMATIC, PT_TOUCH,
            PostMessageW, SW_SHOWMINNOACTIVE, SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOMOVE,
            SWP_NOSIZE, SendMessageW, SetWindowPos, ShowWindow, WM_CLOSE, WM_ENDSESSION,
            WM_KEYDOWN, WM_KEYUP, WM_MOUSEHWHEEL, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_POWERBROADCAST,
            WM_QUERYENDSESSION, WM_SETTINGCHANGE, WindowFromPoint,
        },
    },
};

#[derive(Clone, Copy, Debug)]
pub enum Event {
    Close,
    /// Minimize or restore without taking the focus.
    Minimize(bool),
    Resume,
    SettingChange,
    /// Queue a press and release of a letter or digit key. Text input is
    /// translated from the queue, so this returns before it is handled.
    Key(u8),
    /// Physical client coordinates below 32768.
    MouseMove(u16, u16),
    /// The result is false when the application refuses.
    QueryEndSession,
    EndSession(bool),
    /// Notches away from the user.
    Wheel(i16),
    /// Notches to the right.
    TiltWheel(i16),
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

fn notches(count: i16) -> usize {
    usize::from((count * 120) as u16) << 16
}

/// Returns after the window handled the event.
pub fn send(window: isize, event: Event) -> bool {
    let mut long = 0;
    let (message, wide) = match event {
        Event::Minimize(minimize) => {
            let command = if minimize {
                SW_SHOWMINNOACTIVE
            } else {
                SW_SHOWNOACTIVATE
            };
            // SAFETY: only takes a window handle.
            return unsafe { ShowWindow(window as _, command) } != 0;
        }
        Event::Close => (WM_CLOSE, 0),
        Event::MouseMove(x, y) => {
            long = isize::from(x as i16) | isize::from(y as i16) << 16;
            (WM_MOUSEMOVE, 0)
        }
        Event::Key(key) => {
            // SAFETY: neither message carries a pointer.
            return unsafe {
                let scan = MapVirtualKeyW(key.into(), MAPVK_VK_TO_VSC) as isize;
                let released = scan << 16 | 0xc000_0001;
                PostMessageW(window as _, WM_KEYDOWN, key.into(), scan << 16 | 1) != 0
                    // Leave time to queue the translated character.
                    && { std::thread::sleep(std::time::Duration::from_millis(50)); true }
                    && PostMessageW(window as _, WM_KEYUP, key.into(), released) != 0
            };
        }
        Event::SettingChange => (WM_SETTINGCHANGE, 0),
        Event::Resume => (WM_POWERBROADCAST, PBT_APMRESUMEAUTOMATIC as usize),
        Event::QueryEndSession => (WM_QUERYENDSESSION, 0),
        Event::EndSession(ending) => (WM_ENDSESSION, ending as usize),
        Event::Wheel(n) => (WM_MOUSEWHEEL, notches(n)),
        Event::TiltWheel(n) => (WM_MOUSEHWHEEL, notches(n)),
    };
    // SAFETY: none of these messages carries a pointer.
    unsafe { SendMessageW(window as _, message, wide, long) != 0 }
}

/// Touch the window at client positions as one finger that moves through them.
/// Refuses unless the window is on top at every point, so that no other
/// application is touched.
pub fn touch(window: isize, path: &[(i32, i32)]) -> bool {
    let window = window as HWND;
    let mut points = Vec::new();
    // SAFETY: raises an own window. The handle and points are checked below.
    unsafe {
        SetWindowPos(
            window,
            HWND_TOPMOST,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        );
        for &(x, y) in path {
            let mut point = POINT { x, y };
            if ClientToScreen(window, &mut point) == 0 || WindowFromPoint(point) != window {
                return false;
            }
            points.push(point);
        }
        if InitializeTouchInjection(1, TOUCH_FEEDBACK_NONE) == 0 {
            return false;
        }
    }
    let inject = |point: POINT, flags| {
        // SAFETY: the structure holds only integers and null handles.
        let mut contact: POINTER_TOUCH_INFO = unsafe { std::mem::zeroed() };
        contact.pointerInfo.pointerType = PT_TOUCH;
        contact.pointerInfo.ptPixelLocation = point;
        contact.pointerInfo.pointerFlags = flags;
        // SAFETY: passes one initialized contact.
        let done = unsafe { InjectTouchInput(1, &contact) } != 0;
        std::thread::sleep(std::time::Duration::from_millis(15));
        done
    };
    let (Some(&first), Some(&last)) = (points.first(), points.last()) else {
        return false;
    };
    let held = POINTER_FLAG_INRANGE | POINTER_FLAG_INCONTACT;
    let mut done = inject(first, held | POINTER_FLAG_DOWN);
    for &point in &points[1..] {
        done &= inject(point, held | POINTER_FLAG_UPDATE);
    }
    inject(last, POINTER_FLAG_UP) && done
}
