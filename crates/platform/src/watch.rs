//! Window messages that winit drops, observed with a window subclass.
#![allow(unsafe_code)]
use std::{cell::Cell, rc::Rc};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, WPARAM},
    System::Power::{
        HPOWERNOTIFY, RegisterSuspendResumeNotification, UnregisterSuspendResumeNotification,
    },
    System::Shutdown::{ShutdownBlockReasonCreate, ShutdownBlockReasonDestroy},
    UI::{
        Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
        WindowsAndMessaging::{
            DEVICE_NOTIFY_WINDOW_HANDLE, PBT_APMRESUMEAUTOMATIC, SWP_HIDEWINDOW, SWP_SHOWWINDOW,
            WINDOWPOS, WM_CLOSE, WM_ENDSESSION, WM_NCDESTROY, WM_POINTERCAPTURECHANGED,
            WM_POWERBROADCAST, WM_QUERYENDSESSION, WM_SETTINGCHANGE, WM_WINDOWPOSCHANGED,
        },
    },
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Notice {
    /// The computer woke up. Graphics surfaces may be stale.
    Resumed,
    /// The system took over this touch or pen contact. It will not end.
    PointerLost(u32),
    /// Some system setting changed. Compare the ones in use.
    Settings,
    /// The window was shown or hidden, by whatever program. Not sent when it
    /// is minimized.
    Shown(bool),
}

/// A question or announcement about sign-out, restart or shutdown. The system
/// waits for the window procedure to return, so it cannot be queued. Instead
/// the window receives WM_CLOSE while `Watch::session` holds the reason.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Session {
    /// May the session end? Reply with `Watch::answer`.
    Asked,
    /// The session ends. The process can be terminated any time after the
    /// close request was handled.
    Ending,
}

/// Runs inside the window procedure, so it must only queue work.
type Notify = Box<dyn Fn(Notice)>;

struct State {
    window: HWND,
    power: HPOWERNOTIFY,
    notify: Notify,
    installed: Cell<bool>,
    session: Cell<Option<Session>>,
    /// The system is waiting for an answer right now.
    asking: Cell<bool>,
    refused: Cell<bool>,
}
impl State {
    fn detach(self: &Rc<Self>) {
        if !self.installed.replace(false) {
            return;
        }
        // SAFETY: the window belongs to this thread and still carries this
        // subclass. The reference leaked by `watch` is reclaimed once, because
        // `installed` was just cleared and the procedure cannot run again.
        unsafe {
            if self.power != 0 {
                UnregisterSuspendResumeNotification(self.power);
            }
            RemoveWindowSubclass(self.window, Some(procedure), ID);
            Rc::decrement_strong_count(Rc::as_ptr(self));
        }
    }
}

/// Stops observing when dropped or when the window is destroyed.
pub struct Watch(Rc<State>);
impl Watch {
    /// Take the reason for the close request being handled. None means that
    /// the user or another program asked to close this window.
    pub fn session(&self) -> Option<Session> {
        self.0.session.take()
    }
    /// Reply to `Session::Asked`. With a reason, the session keeps running and
    /// Windows shows the reason to the user, who can still end the session.
    pub fn answer(&self, reason: Option<&str>) {
        let (true, Some(reason)) = (self.0.asking.get(), reason) else {
            return;
        };
        let reason: Vec<u16> = reason.encode_utf16().chain([0]).collect();
        // SAFETY: the string ends with zero and outlives the call.
        unsafe { ShutdownBlockReasonCreate(self.0.window, reason.as_ptr()) };
        self.0.refused.set(true);
    }
}
impl Drop for Watch {
    fn drop(&mut self) {
        self.0.detach()
    }
}

const ID: usize = 0x4e56;

/// Observe a window created by the calling thread.
pub fn watch(window: isize, notify: impl Fn(Notice) + 'static) -> Option<Watch> {
    let window = window as HWND;
    // SAFETY: the call only validates the handle and registers it. Zero is
    // returned on failure.
    let power = unsafe { RegisterSuspendResumeNotification(window, DEVICE_NOTIFY_WINDOW_HANDLE) };
    let state = Rc::new(State {
        window,
        power,
        notify: Box::new(notify),
        installed: Cell::new(true),
        session: Cell::new(None),
        asking: Cell::new(false),
        refused: Cell::new(false),
    });
    // SAFETY: the subclass owns the reference leaked into its data until
    // `detach`. Win32 refuses windows of other threads, which keeps the Rc on
    // its own thread.
    let installed = unsafe {
        SetWindowSubclass(
            window,
            Some(procedure),
            ID,
            Rc::into_raw(state.clone()) as usize,
        )
    } != 0;
    if !installed {
        state.detach();
        return None;
    }
    Some(Watch(state))
}

unsafe extern "system" fn procedure(
    window: HWND,
    message: u32,
    wide: WPARAM,
    long: LPARAM,
    _: usize,
    data: usize,
) -> LRESULT {
    let state = data as *const State;
    // SAFETY: `data` is the live reference leaked by `watch`. The extra count
    // keeps the state alive if the callback drops its Watch.
    let state = unsafe {
        Rc::increment_strong_count(state);
        Rc::from_raw(state)
    };
    match message {
        WM_POWERBROADCAST if wide == PBT_APMRESUMEAUTOMATIC as usize => {
            (state.notify)(Notice::Resumed)
        }
        WM_SETTINGCHANGE => (state.notify)(Notice::Settings),
        WM_POINTERCAPTURECHANGED => (state.notify)(Notice::PointerLost(wide as u32 & 0xffff)),
        // Sent for every way to show or hide, unlike WM_SHOWWINDOW.
        WM_WINDOWPOSCHANGED => {
            // SAFETY: this message carries a WINDOWPOS that lives until the
            // procedure returns.
            let flags = unsafe { (*(long as *const WINDOWPOS)).flags };
            if flags & (SWP_SHOWWINDOW | SWP_HIDEWINDOW) != 0 {
                (state.notify)(Notice::Shown(flags & SWP_SHOWWINDOW != 0))
            }
        }
        WM_QUERYENDSESSION => {
            state.refused.set(false);
            state.asking.set(true);
            state.session.set(Some(Session::Asked));
            // SAFETY: WM_CLOSE carries no pointers.
            unsafe { DefSubclassProc(window, WM_CLOSE, 0, 0) };
            state.asking.set(false);
            if state.refused.get() {
                return 0;
            }
        }
        WM_ENDSESSION if wide != 0 => {
            state.session.set(Some(Session::Ending));
            // SAFETY: WM_CLOSE carries no pointers.
            unsafe { DefSubclassProc(window, WM_CLOSE, 0, 0) };
        }
        // The user or another application cancelled.
        // SAFETY: only takes a window handle, and fails without a reason.
        WM_ENDSESSION => unsafe {
            ShutdownBlockReasonDestroy(window);
        },
        WM_NCDESTROY => state.detach(),
        _ => {}
    }
    // SAFETY: forwards the arguments of this call to the next procedure.
    unsafe { DefSubclassProc(window, message, wide, long) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DestroyWindow, HWND_MESSAGE, SendMessageW,
    };

    fn window() -> HWND {
        let class: Vec<u16> = "STATIC\0".encode_utf16().collect();
        // SAFETY: creates an invisible message window of a system class.
        let window = unsafe {
            CreateWindowExW(
                0,
                class.as_ptr(),
                null(),
                0,
                0,
                0,
                0,
                0,
                HWND_MESSAGE,
                null_mut(),
                null_mut(),
                null(),
            )
        };
        assert!(!window.is_null());
        window
    }
    fn send(window: HWND, message: u32, wide: usize) -> isize {
        // SAFETY: the messages used here carry no pointers.
        unsafe { SendMessageW(window, message, wide, 0) }
    }

    #[test]
    fn resume_is_reported_until_the_watch_is_dropped() {
        let window = window();
        let count = Rc::new(Cell::new(0));
        let seen = count.clone();
        let watch = watch(window as isize, move |notice| {
            assert_eq!(notice, Notice::Resumed);
            seen.set(seen.get() + 1)
        })
        .unwrap();
        send(window, WM_POWERBROADCAST, 4); // PBT_APMSUSPEND
        assert_eq!(count.get(), 0);
        send(window, WM_POWERBROADCAST, PBT_APMRESUMEAUTOMATIC as usize);
        assert_eq!(count.get(), 1);
        drop(watch);
        assert_eq!(Rc::strong_count(&count), 1, "callback released");
        send(window, WM_POWERBROADCAST, PBT_APMRESUMEAUTOMATIC as usize);
        assert_eq!(count.get(), 1);
        // SAFETY: the window was created above on this thread.
        unsafe { DestroyWindow(window) };
    }

    #[test]
    fn destroying_the_window_first_releases_the_callback_once() {
        let window = window();
        let count = Rc::new(());
        let held = count.clone();
        let watch = watch(window as isize, move |_| {
            let _ = &held;
        })
        .unwrap();
        // SAFETY: the window was created above on this thread.
        unsafe { DestroyWindow(window) };
        assert_eq!(Rc::strong_count(&count), 2);
        drop(watch);
        assert_eq!(Rc::strong_count(&count), 1);
    }

    #[test]
    fn hiding_is_reported() {
        let window = window();
        let seen = Rc::new(Cell::new(None));
        let last = seen.clone();
        let _watch = watch(window as isize, move |notice| last.set(Some(notice))).unwrap();
        let mut place = WINDOWPOS {
            hwnd: window,
            hwndInsertAfter: null_mut(),
            x: 0,
            y: 0,
            cx: 1,
            cy: 1,
            flags: 0,
        };
        for (flags, notice) in [
            (0, None),
            (SWP_HIDEWINDOW, Some(Notice::Shown(false))),
            (SWP_SHOWWINDOW, Some(Notice::Shown(true))),
        ] {
            place.flags = flags;
            // SAFETY: the structure outlives this call, which waits.
            unsafe { SendMessageW(window, WM_WINDOWPOSCHANGED, 0, &raw const place as isize) };
            assert_eq!(seen.get(), notice);
        }
        // SAFETY: the window was created above on this thread.
        unsafe { DestroyWindow(window) };
    }
    #[test]
    fn a_stale_handle_is_refused() {
        assert!(super::watch(0x7fff_fff0, |_| {}).is_none());
    }
}
