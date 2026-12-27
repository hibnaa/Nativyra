//! Pointer settings and devices.
#![allow(unsafe_code)]
use std::ffi::c_void;
use windows_sys::Win32::UI::{
    HiDpi::GetSystemMetricsForDpi,
    Input::{KeyboardAndMouse::GetDoubleClickTime, Pointer::GetPointerType},
    WindowsAndMessaging::{
        GetCaretBlinkTime, PT_PEN, SM_CXDOUBLECLK, SM_CYDOUBLECLK, SPI_GETCARETTIMEOUT,
        SPI_GETWHEELSCROLLCHARS, SPI_GETWHEELSCROLLLINES, SystemParametersInfoW,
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

/// Two presses within this time and rectangle are a double click.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DoubleClick {
    pub time: std::time::Duration,
    /// Logical pixels around the first press.
    pub width: u32,
    pub height: u32,
}
/// The current user setting.
pub fn double_click() -> DoubleClick {
    // SAFETY: these calls only take and return numbers.
    unsafe {
        let size = |metric| GetSystemMetricsForDpi(metric, 96).max(0) as u32;
        DoubleClick {
            time: std::time::Duration::from_millis(GetDoubleClickTime().into()),
            width: size(SM_CXDOUBLECLK),
            height: size(SM_CYDOUBLECLK),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CaretBlink {
    /// Between showing and hiding.
    pub time: std::time::Duration,
    /// The caret stays visible after so long without input.
    pub stop: std::time::Duration,
}
/// The current user setting, None if the caret must not blink.
pub fn caret_blink() -> Option<CaretBlink> {
    // SAFETY: only returns a number.
    let time = unsafe { GetCaretBlinkTime() };
    // The default of the system, kept when the call fails.
    let mut stop = 5000u32;
    // SAFETY: writes one u32.
    unsafe { SystemParametersInfoW(SPI_GETCARETTIMEOUT, 0, (&raw mut stop).cast::<c_void>(), 0) };
    let ms = |v: u32| std::time::Duration::from_millis(v.into());
    // Zero is a failure and the maximum means never.
    (time != 0 && time != u32::MAX).then(|| CaretBlink {
        time: ms(time),
        stop: ms(stop),
    })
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
        assert!(caret_blink().is_none_or(|b| !b.time.is_zero()));
        let click = double_click();
        assert!(click.width > 0 && click.height > 0 && !click.time.is_zero());
    }
}
