//! Clipboard shared by all windows, opened on first use.
use crate::{ClipboardError, Event, Ui};

pub(crate) trait Clipboard {
    fn read(&mut self) -> Option<String>;
    fn write(&mut self, text: &str) -> bool;
}

trait Source {
    /// None means that the clipboard holds something other than text.
    fn get(&mut self) -> Result<Option<String>, String>;
    fn set(&mut self, text: &str) -> Result<(), String>;
    /// Files or a picture, where there is no text.
    fn other(&mut self) -> Option<Event> {
        None
    }
}
impl Source for arboard::Clipboard {
    fn get(&mut self) -> Result<Option<String>, String> {
        match self.get_text() {
            Ok(text) => Ok(Some(text)),
            Err(arboard::Error::ContentNotAvailable) => Ok(None),
            Err(e) => Err(e.to_string()),
        }
    }
    fn set(&mut self, text: &str) -> Result<(), String> {
        self.set_text(text.to_owned()).map_err(|e| e.to_string())
    }
    fn other(&mut self) -> Option<Event> {
        let files = self.get().file_list().unwrap_or_default();
        if !files.is_empty() {
            return Some(Event::PastedFiles(files));
        }
        #[cfg(feature = "images")]
        if let Ok(found) = self.get_image() {
            let size = (found.width.try_into().ok()?, found.height.try_into().ok()?);
            let (pixels, _) = found.bytes.as_chunks();
            return crate::Image::new(size.0, size.1, pixels.to_vec()).map(Event::PastedImage);
        }
        None
    }
}

type Open = fn() -> Result<Box<dyn Source>, String>;
pub(crate) struct SystemClipboard {
    open: Open,
    source: Option<Box<dyn Source>>,
    error: Option<ClipboardError>,
}
impl Default for SystemClipboard {
    fn default() -> Self {
        Self::with(|| match arboard::Clipboard::new() {
            Ok(clipboard) => Ok(Box::new(clipboard)),
            Err(e) => Err(e.to_string()),
        })
    }
}
impl SystemClipboard {
    fn with(open: Open) -> Self {
        Self {
            open,
            source: None,
            error: None,
        }
    }
    /// The failure of the last operation, reported once.
    pub(crate) fn take_error(&mut self) -> Option<ClipboardError> {
        self.error.take()
    }
    /// What [`read`](Clipboard::read) did not find text in.
    pub(crate) fn read_other(&mut self) -> Option<Event> {
        self.source.as_mut()?.other()
    }
    fn attempt<T>(
        &mut self,
        writing: bool,
        run: impl FnOnce(&mut dyn Source) -> Result<T, String>,
    ) -> Option<T> {
        let result = match &mut self.source {
            Some(source) => run(&mut **source),
            None => (self.open)().and_then(|s| run(&mut **self.source.insert(s))),
        };
        result
            .map_err(|message| {
                // A broken connection must not outlive the failure.
                self.source = None;
                self.error = Some(ClipboardError { writing, message });
            })
            .ok()
    }
}
impl Clipboard for SystemClipboard {
    fn read(&mut self) -> Option<String> {
        self.attempt(false, |source| source.get()).flatten()
    }
    fn write(&mut self, text: &str) -> bool {
        self.attempt(true, |source| source.set(text)).is_some()
    }
}
/// Copy the selection of the focused field. Returns whether the clipboard has
/// it now. A masked field never gives its text away.
pub(crate) fn copy_selection(ui: &Ui, clipboard: &mut impl Clipboard) -> bool {
    ui.selected_text()
        .is_some_and(|text| !text.is_empty() && clipboard.write(text))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Edit, Input, Rect};

    #[test]
    fn cutting_requires_a_successful_copy_and_masked_text_stays_inside() {
        struct Local(Option<String>);
        impl Clipboard for Local {
            fn read(&mut self) -> Option<String> {
                self.0.clone()
            }
            fn write(&mut self, text: &str) -> bool {
                let Some(s) = &mut self.0 else { return false };
                text.clone_into(s);
                true
            }
        }
        let mut ui = Ui::default();
        let field = ui.text_input("İşlem").unwrap();
        ui.set_bounds(field, Rect::new(0., 0., 150., 40.));
        ui.input(Input::Focus(field));
        ui.edit(Edit::SelectAll, false);
        assert!(!copy_selection(&ui, &mut Local(None)));
        assert_eq!(ui.text(field), Some("İşlem"));
        let mut clip = Local(Some(String::new()));
        assert!(copy_selection(&ui, &mut clip));
        assert!(ui.edit(Edit::Delete, false));
        assert_eq!(ui.text(field), Some(""));
        assert!(!copy_selection(&ui, &mut clip), "nothing selected");
        assert!(ui.edit(Edit::Insert(&clip.read().unwrap()), false));
        assert_eq!(ui.text(field), Some("İşlem"));
        ui.set_masked(field, true);
        ui.edit(Edit::SelectAll, false);
        clip.write("before");
        assert!(!copy_selection(&ui, &mut clip));
        assert_eq!(clip.read().unwrap(), "before");
    }

    #[test]
    fn failures_are_reported_once_and_recover() {
        use std::cell::Cell;
        thread_local!(static STEP: Cell<u32> = const { Cell::new(0) });
        struct Flaky;
        impl Source for Flaky {
            fn get(&mut self) -> Result<Option<String>, String> {
                Ok(None)
            }
            fn set(&mut self, _: &str) -> Result<(), String> {
                if STEP.get() == 1 {
                    return Err("busy".into());
                }
                Ok(())
            }
        }
        let mut clip = SystemClipboard::with(|| {
            if STEP.get() == 0 {
                return Err("no display".into());
            }
            Ok(Box::new(Flaky))
        });
        assert_eq!(clip.read(), None);
        let error = clip.take_error().unwrap();
        assert_eq!(
            (error.writing, error.message.as_str()),
            (false, "no display")
        );
        assert!(clip.take_error().is_none());
        STEP.set(1);
        assert_eq!(clip.read(), None);
        assert!(clip.take_error().is_none(), "no text is not a failure");
        assert!(!clip.write("a"));
        assert!(clip.take_error().unwrap().writing);
        STEP.set(2);
        assert!(clip.write("a"));
        assert!(clip.take_error().is_none());
    }
}
