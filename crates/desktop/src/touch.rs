//! Maps one finger or pen to pointer input and scrolling.

/// Logical pixels a finger may wander while still pressing a control.
const THRESHOLD: f32 = 8.;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Contact {
    Started,
    Moved,
    Ended,
    Cancelled,
}
/// Pointer input to apply in order.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Step {
    Move(f32, f32),
    Down,
    Up,
    /// Release the pressed control without activating it.
    Cancel,
    Leave,
    /// Content distance in the direction of later rows and columns.
    Scroll(f32, f32),
}
type Steps = [Option<Step>; 3];

#[derive(PartialEq)]
enum Mode {
    Press,
    Drag,
    Scroll,
}
struct Active {
    id: u64,
    last: (f32, f32),
    mode: Mode,
}
#[derive(Default)]
pub(crate) struct Touch(Option<Active>);
impl Touch {
    /// Mouse events seen now are emulated from the contact.
    pub(crate) fn active(&self) -> bool {
        self.0.is_some()
    }
    /// The pressed control follows the finger, so movement does not scroll.
    pub(crate) fn capture(&mut self) {
        if let Some(active) = &mut self.0 {
            active.mode = Mode::Drag;
        }
    }
    /// Forget the contact because all pointer input was cancelled.
    pub(crate) fn reset(&mut self) {
        self.0 = None;
    }
    /// The system took the contact away without ending it.
    pub(crate) fn cancel(&mut self, id: u64) -> Steps {
        match self.0.take_if(|active| active.id == id) {
            Some(_) => [Some(Step::Cancel), Some(Step::Leave), None],
            None => [None; 3],
        }
    }
    /// A pen is as precise as a mouse. It hovers, and it drags at once.
    pub(crate) fn event(&mut self, contact: Contact, id: u64, x: f32, y: f32, pen: bool) -> Steps {
        use Step::*;
        let Some(active) = &mut self.0 else {
            return match contact {
                Contact::Started => {
                    let mode = if pen { Mode::Drag } else { Mode::Press };
                    self.0 = Some(Active {
                        id,
                        last: (x, y),
                        mode,
                    });
                    [Some(Move(x, y)), Some(Down), None]
                }
                Contact::Moved if pen => [Some(Move(x, y)), None, None],
                _ => [None; 3],
            };
        };
        // Further fingers neither press nor scroll.
        if active.id != id {
            return [None; 3];
        }
        match contact {
            Contact::Started => [None; 3],
            Contact::Moved => {
                let (dx, dy) = (active.last.0 - x, active.last.1 - y);
                match active.mode {
                    Mode::Drag => [Some(Move(x, y)), None, None],
                    Mode::Press if dx.hypot(dy) < THRESHOLD => [None; 3],
                    Mode::Press => {
                        active.last = (x, y);
                        active.mode = Mode::Scroll;
                        [Some(Cancel), Some(Scroll(dx, dy)), None]
                    }
                    Mode::Scroll => {
                        active.last = (x, y);
                        [Some(Scroll(dx, dy)), None, None]
                    }
                }
            }
            Contact::Ended => {
                let mode = self.0.take().map(|a| a.mode);
                match mode {
                    Some(Mode::Drag) => [Some(Move(x, y)), Some(Up), Some(Leave)],
                    Some(Mode::Press) => [Some(Up), Some(Leave), None],
                    _ => [Some(Leave), None, None],
                }
            }
            Contact::Cancelled => self.cancel(id),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Contact::*, Step::*, *};
    fn steps(list: Steps) -> Vec<Step> {
        list.into_iter().flatten().collect()
    }

    #[test]
    fn tap_presses_once_despite_jitter() {
        let mut t = Touch::default();
        assert_eq!(
            steps(t.event(Started, 1, 10., 10., false)),
            [Move(10., 10.), Down]
        );
        assert!(t.active());
        assert!(steps(t.event(Moved, 1, 14., 13., false)).is_empty());
        assert_eq!(steps(t.event(Ended, 1, 14., 13., false)), [Up, Leave]);
        assert!(!t.active());
    }

    #[test]
    fn swipe_scrolls_without_activating() {
        let mut t = Touch::default();
        t.event(Started, 1, 10., 100., false);
        assert_eq!(
            steps(t.event(Moved, 1, 10., 80., false)),
            [Cancel, Scroll(0., 20.)]
        );
        assert_eq!(
            steps(t.event(Moved, 1, 7., 82., false)),
            [Scroll(3., -2.)],
            "no threshold once scrolling"
        );
        assert_eq!(steps(t.event(Ended, 1, 7., 82., false)), [Leave]);
    }

    #[test]
    fn captured_control_is_dragged() {
        let mut t = Touch::default();
        t.event(Started, 1, 10., 100., false);
        t.capture();
        assert_eq!(steps(t.event(Moved, 1, 10., 99., false)), [Move(10., 99.)]);
        assert_eq!(
            steps(t.event(Ended, 1, 10., 50., false)),
            [Move(10., 50.), Up, Leave]
        );
    }

    #[test]
    fn pen_hovers_and_drags_without_threshold() {
        let mut t = Touch::default();
        assert_eq!(steps(t.event(Moved, 4, 1., 1., true)), [Move(1., 1.)]);
        assert_eq!(
            steps(t.event(Started, 4, 2., 2., true)),
            [Move(2., 2.), Down]
        );
        assert_eq!(steps(t.event(Moved, 4, 3., 2., true)), [Move(3., 2.)]);
    }

    #[test]
    fn second_finger_and_lost_contacts_are_harmless() {
        let mut t = Touch::default();
        t.event(Started, 1, 0., 0., false);
        for contact in [Started, Moved, Ended, Cancelled] {
            assert!(steps(t.event(contact, 2, 90., 90., false)).is_empty());
        }
        assert!(steps(t.cancel(2)).is_empty());
        assert_eq!(steps(t.cancel(1)), [Cancel, Leave]);
        assert!(steps(t.cancel(1)).is_empty());
        for contact in [Moved, Ended, Cancelled] {
            assert!(steps(t.event(contact, 1, 0., 0., false)).is_empty());
        }
    }
}
