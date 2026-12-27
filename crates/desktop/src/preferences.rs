//! Appearance and accessibility settings of the desktop.
use std::time::Duration;

/// Delivered with `Event::Preferences` before the first layout and after
/// changes. The application decides what to follow. Outside Windows only
/// `dark` is known and the other fields keep their defaults.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SystemPreferences {
    /// False when the desktop has no preference.
    pub dark: bool,
    /// The user needs strong contrast. `Theme::CONTRAST` is one answer.
    pub high_contrast: bool,
    /// Text enlargement in addition to the display scale, at least 1.
    pub text_scale: f32,
    /// The user switched animations off.
    pub reduced_motion: bool,
}
impl Default for SystemPreferences {
    fn default() -> Self {
        Self {
            dark: false,
            high_contrast: false,
            text_scale: 1.,
            reduced_motion: false,
        }
    }
}
impl SystemPreferences {
    pub(crate) fn read(dark: bool) -> Self {
        #[cfg(windows)]
        {
            let p = nativyra_platform::preferences();
            Self {
                dark,
                high_contrast: p.high_contrast,
                text_scale: p.text_scale,
                reduced_motion: p.reduced_motion,
            }
        }
        #[cfg(not(windows))]
        Self {
            dark,
            ..Default::default()
        }
    }
    /// The duration for a transition, zero with reduced motion.
    pub fn motion(&self, duration: Duration) -> Duration {
        if self.reduced_motion {
            Duration::ZERO
        } else {
            duration
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reduced_motion_removes_transitions() {
        let mut p = SystemPreferences::read(true);
        assert!(p.dark && p.text_scale >= 1.);
        let time = Duration::from_millis(150);
        p.reduced_motion = false;
        assert_eq!(p.motion(time), time);
        p.reduced_motion = true;
        assert!(p.motion(time).is_zero());
    }
}
