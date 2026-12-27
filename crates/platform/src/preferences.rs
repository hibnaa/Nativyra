//! Accessibility settings of the current user.
#![allow(unsafe_code)]
use std::{ffi::c_void, ptr::null_mut};
use windows_sys::{
    Win32::{
        System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW},
        UI::{
            Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW},
            WindowsAndMessaging::{
                SPI_GETCLIENTAREAANIMATION, SPI_GETHIGHCONTRAST, SystemParametersInfoW,
            },
        },
    },
    core::w,
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Preferences {
    pub high_contrast: bool,
    /// Text size from 1 to 2.25, on top of the display scale.
    pub text_scale: f32,
    /// Animations are switched off.
    pub reduced_motion: bool,
}

/// Read the current settings. Unreadable ones have their usual values.
pub fn preferences() -> Preferences {
    let size = size_of::<HIGHCONTRASTW>() as u32;
    let mut contrast = HIGHCONTRASTW {
        cbSize: size,
        dwFlags: 0,
        lpszDefaultScheme: null_mut(),
    };
    let mut animation = 1i32;
    let mut percent = 100u32;
    let mut bytes = size_of::<u32>() as u32;
    // SAFETY: each call writes one value of the size passed with it, or a BOOL
    // for the animation setting. The scheme name stays owned by the system and
    // is not read.
    unsafe {
        SystemParametersInfoW(
            SPI_GETHIGHCONTRAST,
            size,
            (&raw mut contrast).cast::<c_void>(),
            0,
        );
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            (&raw mut animation).cast::<c_void>(),
            0,
        );
        // Missing until the user first changes the text size.
        let status = RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Accessibility"),
            w!("TextScaleFactor"),
            RRF_RT_REG_DWORD,
            null_mut(),
            (&raw mut percent).cast::<c_void>(),
            &mut bytes,
        );
        if status != 0 {
            percent = 100;
        }
    }
    Preferences {
        high_contrast: contrast.dwFlags & HCF_HIGHCONTRASTON != 0,
        text_scale: percent.clamp(100, 225) as f32 / 100.,
        reduced_motion: animation == 0,
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn settings_are_in_range() {
        let p = super::preferences();
        assert!((1. ..=2.25).contains(&p.text_scale));
    }
}
