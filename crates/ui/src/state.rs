use super::{Id, Ui};
use std::collections::{HashMap, HashSet};

/// UI-thread string state shared by any number of controls.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct TextSignal(Id);

pub(super) struct State {
    value: String,
    subscribers: HashSet<Id>,
}

impl Ui {
    pub fn text_signal(&mut self, value: impl Into<String>) -> TextSignal {
        let signal = TextSignal(Id::fresh());
        self.signals.insert(
            signal,
            State {
                value: value.into(),
                subscribers: HashSet::new(),
            },
        );
        signal
    }
    pub fn read_text(&self, signal: TextSignal) -> Option<&str> {
        self.signals.get(&signal).map(|s| s.value.as_str())
    }
    pub fn bind_text(&mut self, id: Id, signal: TextSignal) -> bool {
        if self.slot(id).is_none() || self.is_group(id) || !self.signals.contains_key(&signal) {
            return false;
        }
        let value = &self.signals[&signal].value;
        let editor = self.control(id).editor.as_ref();
        if editor.is_some_and(|e| !super::edit::valid(value, e.limit)) {
            return false;
        }
        self.unbind_text(id);
        let state = self.signals.get_mut(&signal).unwrap();
        state.subscribers.insert(id);
        let slot = self.controls.slot(id).unwrap();
        let control = self.controls.content_mut(slot);
        control.signal = Some(signal);
        if state.value != control.text {
            control.text.clone_from(&state.value);
            if let Some(editor) = &mut control.editor {
                editor.reset(control.text.len());
            }
            self.changed(id);
            self.resized(id);
        }
        true
    }
    pub fn unbind_text(&mut self, id: Id) -> bool {
        let Some(key) = self.control_mut(id).and_then(|c| c.signal.take()) else {
            return false;
        };
        self.signals.get_mut(&key).unwrap().subscribers.remove(&id)
    }
    /// Disconnect all listeners, leaving their last displayed values intact.
    pub fn drop_signal(&mut self, signal: TextSignal) -> bool {
        let Some(state) = self.signals.remove(&signal) else {
            return false;
        };
        for id in state.subscribers {
            self.control_mut(id).unwrap().signal = None;
        }
        true
    }
    /// Validate all keys before writing. Last write wins per key. Returns
    /// None for a foreign or disposed key or a value that a bound text field
    /// cannot hold, see [`Ui::set_text`], and Some(false) for a no-op.
    pub fn publish<'a>(
        &mut self,
        writes: impl IntoIterator<Item = (TextSignal, &'a str)>,
    ) -> Option<bool> {
        let batch: HashMap<_, _> = writes.into_iter().collect();
        if batch.iter().any(|(key, value)| {
            self.signals.get(key).is_none_or(|state| {
                state.subscribers.iter().any(|&id| {
                    let editor = self.control(id).editor.as_ref();
                    editor.is_some_and(|e| !super::edit::valid(value, e.limit))
                })
            })
        }) {
            return None;
        }
        let mut changed = false;
        for (key, value) in batch {
            let state = self.signals.get_mut(&key).unwrap();
            if state.value == value {
                continue;
            }
            changed = true;
            value.clone_into(&mut state.value);
            let subscribers = std::mem::take(&mut state.subscribers);
            for &id in &subscribers {
                let slot = self.controls.slot(id).unwrap();
                let control = self.controls.content_mut(slot);
                value.clone_into(&mut control.text);
                if let Some(editor) = &mut control.editor {
                    editor.reset(value.len());
                }
                self.changed(id);
                self.resized(id);
            }
            self.signals.get_mut(&key).unwrap().subscribers = subscribers;
        }
        Some(changed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Align, Style};
    #[test]
    fn batch_rebind_and_dispose() {
        let mut ui = Ui::default();
        let a = ui.label("", 16., Align::Start);
        let b = ui.button("", Style::Normal);
        let signal = ui.text_signal("A");
        let other = ui.text_signal("B");
        assert!(ui.bind_text(a, signal) && ui.bind_text(b, signal));
        assert_eq!(ui.publish([(signal, "unused"), (signal, "A")]), Some(false));
        assert!(ui.set_text(a, "東京"));
        assert_eq!(ui.text(b), Some("東京"));
        assert!(ui.bind_text(b, other));
        assert!(ui.remove(a));
        assert!(ui.signals[&signal].subscribers.is_empty());
        assert!(ui.drop_signal(signal));
        assert_eq!(ui.publish([(other, "partial"), (signal, "late")]), None);
        assert_eq!(ui.text(b), Some("B"));
        assert!(ui.drop_signal(other));
        assert!(ui.set_text(b, "independent"));
    }
}
