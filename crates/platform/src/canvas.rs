//! Place inside a window that a graphics device draws on.
#![allow(unsafe_code)]
use raw_window_handle::{
    DisplayHandle, HandleError, HasDisplayHandle, HasWindowHandle, Win32WindowHandle, WindowHandle,
};
use std::{
    ffi::c_void,
    num::NonZeroIsize,
    sync::{
        Once,
        atomic::{AtomicU64, Ordering},
    },
};
use windows_sys::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, WPARAM},
        Graphics::Gdi::ValidateRect,
        System::LibraryLoader::GetModuleHandleW,
        UI::WindowsAndMessaging::{
            CreateWindowExW, DefWindowProcW, DestroyWindow, HTTRANSPARENT, RegisterClassW,
            SWP_NOACTIVATE, SWP_NOCOPYBITS, SWP_NOMOVE, SWP_NOZORDER, SetWindowPos, WM_ERASEBKGND,
            WM_NCHITTEST, WM_PAINT, WNDCLASSW, WS_CHILD, WS_DISABLED, WS_EX_NOPARENTNOTIFY,
            WS_VISIBLE,
        },
    },
    core::w,
};

/// Child window that covers the content of its parent and leaves all input to
/// it.
///
/// Once a device presented to a window, Windows never shows anything there
/// that a program draws in memory, not even after the device is gone. With the
/// device on a child, removing the child brings back the parent with what was
/// drawn there last. Until the first frame the parent stays visible too.
///
/// Create and drop it on the thread of the parent, and drop the graphics
/// surface before.
pub struct Canvas {
    window: NonZeroIsize,
    instance: Option<NonZeroIsize>,
    /// Width and height, 32 bits each.
    size: AtomicU64,
}
impl Canvas {
    /// None if the parent is gone.
    pub fn new(parent: isize, (width, height): (u32, u32)) -> Option<Self> {
        static CLASS: Once = Once::new();
        const NAME: *const u16 = w!("NativyraCanvas");
        // SAFETY: a null name asks for this program, which stays loaded.
        let instance = unsafe { GetModuleHandleW(std::ptr::null()) };
        CLASS.call_once(|| {
            let class = WNDCLASSW {
                style: 0,
                lpfnWndProc: Some(procedure),
                cbClsExtra: 0,
                cbWndExtra: 0,
                hInstance: instance,
                hIcon: std::ptr::null_mut(),
                hCursor: std::ptr::null_mut(),
                hbrBackground: std::ptr::null_mut(),
                lpszMenuName: std::ptr::null(),
                lpszClassName: NAME,
            };
            // SAFETY: the strings and the procedure are static.
            unsafe { RegisterClassW(&class) };
        });
        // SAFETY: Windows rejects a stale parent. The class exists.
        let window = unsafe {
            CreateWindowExW(
                WS_EX_NOPARENTNOTIFY,
                NAME,
                std::ptr::null(),
                // A disabled child passes input to its parent.
                WS_CHILD | WS_VISIBLE | WS_DISABLED,
                0,
                0,
                width as i32,
                height as i32,
                parent as HWND,
                std::ptr::null_mut(),
                instance,
                std::ptr::null(),
            )
        };
        Some(Self {
            window: NonZeroIsize::new(window as isize)?,
            instance: NonZeroIsize::new(instance as isize),
            size: AtomicU64::new(pack(width, height)),
        })
    }
    /// Follow the size of the parent, just before drawing a frame of it.
    pub fn resize(&self, width: u32, height: u32) {
        let size = pack(width, height);
        if self.size.swap(size, Ordering::Relaxed) == size {
            return;
        }
        let flags = SWP_NOACTIVATE | SWP_NOCOPYBITS | SWP_NOMOVE | SWP_NOZORDER;
        // SAFETY: Windows rejects a stale handle.
        unsafe {
            SetWindowPos(
                self.window.get() as HWND,
                std::ptr::null_mut(),
                0,
                0,
                width as i32,
                height as i32,
                flags,
            )
        };
    }
}
fn pack(width: u32, height: u32) -> u64 {
    u64::from(width) << 32 | u64::from(height)
}
impl Drop for Canvas {
    fn drop(&mut self) {
        // SAFETY: created by this object. Fails if the parent took it along.
        unsafe { DestroyWindow(self.window.get() as *mut c_void) };
    }
}
impl HasWindowHandle for Canvas {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        let mut handle = Win32WindowHandle::new(self.window);
        handle.hinstance = self.instance;
        // SAFETY: the window lives as long as this object.
        Ok(unsafe { WindowHandle::borrow_raw(handle.into()) })
    }
}
impl HasDisplayHandle for Canvas {
    fn display_handle(&self) -> Result<DisplayHandle<'_>, HandleError> {
        Ok(DisplayHandle::windows())
    }
}

unsafe extern "system" fn procedure(h: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match message {
        WM_NCHITTEST => HTTRANSPARENT as LRESULT,
        // Nothing is painted here, so the parent shows through.
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            // SAFETY: the handle comes from the system, null means all of it.
            unsafe { ValidateRect(h, std::ptr::null()) };
            0
        }
        // SAFETY: passes on what the system sent.
        _ => unsafe { DefWindowProcW(h, message, w, l) },
    }
}
