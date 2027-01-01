//! What the user did to controls, in order. Nothing needs to be polled or
//! compared with older values.
use super::*;
use std::{collections::VecDeque, sync::Arc};

/// State of a check box.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Check {
    #[default]
    Off,
    On,
    /// Stands for several things of which only some are on. The user can only
    /// change it to one of the others.
    Mixed,
}
impl From<bool> for Check {
    fn from(on: bool) -> Self {
        if on { Self::On } else { Self::Off }
    }
}

/// A change made by the user, by pointer, keyboard or assistive technology.
/// Changes made by the application are not reported.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum Event {
    /// A button, link or row. [`Response::activated`] reports the same, so
    /// handle only one of both.
    Activated(Id),
    /// The value of a text field, see [`Ui::text`].
    Edited(Id),
    /// Check box or switch.
    Toggled { id: Id, state: Check },
    /// Item of a radio group, tab bar, combo box or tree.
    Selected { id: Id, index: usize },
    /// Slider, number field or splitter.
    Changed { id: Id, value: f64 },
    /// Item of a tree.
    Expanded { id: Id, index: usize, open: bool },
    /// Item of a menu that belongs to `id`, one index for each level. For a
    /// tree, the item that was activated.
    Chosen { id: Id, path: Vec<usize> },
    /// The user wants to leave a dialog, which stays until it is closed.
    Dismissed(Id),
    /// The focus moved from this text field to another control.
    Left(Id),
    /// A link in a text was clicked or chosen with the Enter key. The library
    /// opens nothing by itself.
    Followed { id: Id, link: Arc<str> },
    /// Enter was pressed in a text area, see [`Ui::set_submits`].
    Submitted(Id),
    /// Another part of a [`Feed`] came into view. Pass it to
    /// [`Feed::update`] right away.
    Scrolled(Id),
    /// Answer to [`Ui::measure_texts`].
    Measured { id: Id, width: f32 },
}
impl Event {
    /// The control that the event belongs to.
    pub fn id(&self) -> Id {
        match *self {
            Self::Activated(id)
            | Self::Edited(id)
            | Self::Dismissed(id)
            | Self::Submitted(id)
            | Self::Scrolled(id)
            | Self::Left(id) => id,
            Self::Toggled { id, .. }
            | Self::Selected { id, .. }
            | Self::Changed { id, .. }
            | Self::Measured { id, .. }
            | Self::Followed { id, .. }
            | Self::Expanded { id, .. }
            | Self::Chosen { id, .. } => id,
        }
    }
}

/// Events nobody asks for must not pile up.
const LIMIT: usize = 1024;

#[derive(Default)]
pub(super) struct Events(VecDeque<Event>);
impl Events {
    pub fn push(&mut self, event: Event) {
        // Dragging and typing repeat themselves, and only the last counts.
        if let Some(last) = self.0.back_mut() {
            let repeated = match (&*last, &event) {
                (Event::Changed { id: a, .. }, Event::Changed { id: b, .. })
                | (Event::Scrolled(a), Event::Scrolled(b))
                | (Event::Edited(a), Event::Edited(b)) => a == b,
                _ => false,
            };
            if repeated {
                *last = event;
                return;
            }
        }
        if self.0.len() == LIMIT {
            self.0.pop_front();
        }
        self.0.push_back(event);
    }
}
impl Ui {
    /// For hosts: whether an [`Event::Scrolled`] waits. Deliver all events and
    /// call [`layout`](Self::layout) again before drawing, or new rows of a
    /// [`Feed`] appear one frame late.
    pub fn scrolled(&self) -> bool {
        self.events
            .0
            .iter()
            .any(|e| matches!(e, Event::Scrolled(_)))
    }
    /// The oldest event that was not taken yet. Those of removed controls are
    /// left out, and at most 1024 are kept.
    ///
    /// ```
    /// # use nativyra_ui::*;
    /// # let mut ui = Ui::default();
    /// let agree = ui.checkbox("I agree", Check::Off);
    /// # ui.set_bounds(agree, Rect::new(0., 0., 99., 30.));
    /// ui.input(Input::Click(agree));
    /// while let Some(event) = ui.next_event() {
    ///     match event {
    ///         Event::Toggled { id, state } if id == agree => {
    ///             assert_eq!(state, Check::On);
    ///         }
    ///         other => panic!("{other:?}"),
    ///     }
    /// }
    /// ```
    pub fn next_event(&mut self) -> Option<Event> {
        loop {
            let event = self.events.0.pop_front()?;
            if self.slot(event.id()).is_some() {
                return Some(event);
            }
        }
    }
}
