use super::{Id, Ui};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Capture,
    Target,
    Bubble,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Propagation {
    Continue,
    Stop,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Activation {
    pub target: Id,
    pub current: Id,
    pub phase: Phase,
}

impl Ui {
    /// Route a pointer, keyboard or accessibility activation over one path.
    /// Stop immediately if a callback disables, detaches or removes the target.
    pub fn route_activation(
        &mut self,
        target: Id,
        mut handle: impl FnMut(&mut Self, Activation) -> Propagation,
    ) {
        if !self.interactive(target) || self.controls[&target].button.is_none() {
            return;
        }
        let path: Vec<_> = self.path(target).collect();
        let parents = &path[1..];
        let capture = parents.iter().rev().map(|&id| (id, Phase::Capture));
        let bubble = parents.iter().map(|&id| (id, Phase::Bubble));
        for (current, phase) in capture.chain([(target, Phase::Target)]).chain(bubble) {
            let event = Activation {
                target,
                current,
                phase,
            };
            if handle(self, event) == Propagation::Stop
                || !self.interactive(target)
                || !self.path(target).eq(path.iter().copied())
            {
                break;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Input, Style};
    use nativyra_core::Rect;
    #[test]
    fn order_stop_and_reparent() {
        let mut ui = Ui::default();
        let bounds = Rect::new(0., 0., 100., 40.);
        let a = ui.group(bounds);
        let b = ui.group(bounds);
        let target = ui.button("Select", Style::Normal);
        ui.set_bounds(target, bounds);
        ui.set_parent(target, Some(b));
        ui.set_parent(b, Some(a));
        let mut seen = Vec::new();
        let clicked = ui.input(Input::Click(target)).activated.unwrap();
        ui.route_activation(clicked, |_, event| {
            assert_eq!(event.target, target);
            seen.push((event.current, event.phase));
            Propagation::Continue
        });
        assert_eq!(
            seen,
            [
                (a, Phase::Capture),
                (b, Phase::Capture),
                (target, Phase::Target),
                (b, Phase::Bubble),
                (a, Phase::Bubble)
            ]
        );
        for action in 0..3 {
            seen.clear();
            ui.route_activation(clicked, |ui, event| {
                seen.push((event.current, event.phase));
                match action {
                    0 => return Propagation::Stop,
                    1 => assert!(ui.set_parent(target, Some(a))),
                    _ => assert!(ui.remove(a)),
                }
                Propagation::Continue
            });
            assert_eq!(seen, [(a, Phase::Capture)]);
        }
        ui.route_activation(clicked, |_, _| panic!("late event"));
    }
}
