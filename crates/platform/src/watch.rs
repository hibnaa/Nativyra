//! Window messages that winit drops, observed with a window subclass.
#![allow(unsafe_code)]
use std::{cell::Cell, rc::Rc};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, WPARAM},
    System::Power::{
        HPOWERNOTIFY, RegisterSuspendResumeNotification, UnregisterSuspendResumeNotification,
    },
    UI::{
        Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
        WindowsAndMessaging::{
            DEVICE_NOTIFY_WINDOW_HANDLE, PBT_APMRESUMEAUTOMATIC, WM_NCDESTROY, WM_POWERBROADCAST,
        },
    },
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Notice {
    /// The computer woke up. Graphics surfaces may be stale.
    Resumed,
}

/// Runs inside the window procedure, so it must only queue work.
type Notify = Box<dyn Fn(Notice)>;

struct State {
    window: HWND,
    power: HPOWERNOTIFY,
    notify: Notify,
    installed: Cell<bool>,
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
    fn a_stale_handle_is_refused() {
        assert!(super::watch(0x7fff_fff0, |_| {}).is_none());
    }
}
