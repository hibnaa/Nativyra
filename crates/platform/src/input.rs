//! Pointer settings and devices.
#![allow(unsafe_code)]
use std::ffi::c_void;
use windows_sys::Win32::UI::{
    Input::Pointer::GetPointerType,
    WindowsAndMessaging::{
        PT_PEN, SPI_GETWHEELSCROLLCHARS, SPI_GETWHEELSCROLLLINES, SystemParametersInfoW,
    },
};

/// Lines and characters to scroll per wheel notch. `u32::MAX` means a page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Wheel {
    pub lines: u32,
    pub characters: u32,
}

/// The current user setting. Windows keeps it in memory, so ask every time.
pub fn wheel() -> Wheel {
    let read = |action| {
        let mut value = 3u32;
        // SAFETY: both actions write one u32. It keeps the system default of
        // three when the call fails.
        unsafe { SystemParametersInfoW(action, 0, (&raw mut value).cast::<c_void>(), 0) };
        value
    };
    Wheel {
        lines: read(SPI_GETWHEELSCROLLLINES),
        characters: read(SPI_GETWHEELSCROLLCHARS),
    }
}

/// Whether a pointer is a pen. Only valid while its message is handled.
pub fn is_pen(pointer: u32) -> bool {
    let mut kind = 0;
    // SAFETY: `kind` outlives the call. Unknown pointers are refused.
    unsafe { GetPointerType(pointer, &mut kind) != 0 && kind == PT_PEN }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn settings_are_readable_and_unknown_pointers_are_no_pens() {
        assert!(wheel().lines > 0 || wheel().characters > 0);
        assert!(!is_pen(u32::MAX));
    }
}
