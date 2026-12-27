//! Wheel rotation to scroll distance.

/// Logical pixels per line, so that three lines cover the usual 40 pixels.
const LINE: f64 = 40. / 3.;

/// Horizontal and vertical distance per notch.
pub(crate) struct Notch {
    pub(crate) x: f64,
    pub(crate) y: f64,
}
impl Notch {
    /// The user setting where the system has one, else three lines.
    pub(crate) fn system(page: (f32, f32)) -> Self {
        #[cfg(windows)]
        let (characters, lines) = {
            let wheel = nativyra_platform::wheel();
            (wheel.characters, wheel.lines)
        };
        #[cfg(not(windows))]
        let (characters, lines) = (3, 3);
        Self::new(characters, lines, page)
    }
    /// `u32::MAX` scrolls by a page. A line count beyond a page does as well.
    fn new(characters: u32, lines: u32, page: (f32, f32)) -> Self {
        let distance = |count: u32, page: f32| match count {
            u32::MAX => page.into(),
            count => (f64::from(count) * LINE).min(f64::from(page).max(LINE)),
        };
        Self {
            x: distance(characters, page.0),
            y: distance(lines, page.1),
        }
    }
    /// Rotation in notches, positive to the left and up as winit reports it.
    pub(crate) fn scroll(&self, x: f32, y: f32) -> (f64, f64) {
        (-f64::from(x) * self.x, -f64::from(y) * self.y)
    }
}

/// Shift turns a vertical wheel sideways.
pub(crate) fn sideways((x, y): (f64, f64), shift: bool) -> (f64, f64) {
    if shift && x == 0. { (y, 0.) } else { (x, y) }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn notches_follow_the_line_setting() {
        let page = (300., 200.);
        let three = Notch::new(3, 3, page);
        let (x, y) = three.scroll(1., -1.);
        assert!((x + 40.).abs() < 1e-9 && (y - 40.).abs() < 1e-9);
        let one = Notch::new(3, 1, page).scroll(0., -3.).1;
        assert!((one - 40.).abs() < 1e-9);
        assert_eq!(Notch::new(3, u32::MAX, page).scroll(0., -1.).1, 200.);
        assert_eq!(Notch::new(3, 1000, page).scroll(0., -1.).1, 200.);
        assert_eq!(Notch::new(3, 0, page).scroll(0., -1.).1, 0.);
    }
    #[test]
    fn shift_scrolls_sideways_once() {
        assert_eq!(sideways((0., 40.), false), (0., 40.));
        assert_eq!(sideways((0., 40.), true), (40., 0.));
        assert_eq!(sideways((40., 0.), true), (40., 0.));
    }
}
