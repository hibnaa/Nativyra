//! Text clipboard shared by all windows, opened on first use.
use crate::{Edit, Ui};

pub(crate) trait Clipboard {
    fn read(&mut self) -> Option<String>;
    fn write(&mut self, text: &str) -> bool;
}
impl Clipboard for arboard::Clipboard {
    fn read(&mut self) -> Option<String> {
        self.get_text().ok()
    }
    fn write(&mut self, text: &str) -> bool {
        self.set_text(text.to_owned()).is_ok()
    }
}
pub(crate) fn clipboard_action(ui: &mut Ui, clipboard: &mut impl Clipboard, action: &str) -> bool {
    if action == "v" {
        return clipboard
            .read()
            .is_some_and(|s| !s.is_empty() && ui.edit(Edit::Insert(&s), false));
    }
    let Some(text) = ui.selected_text() else {
        return false;
    };
    !text.is_empty() && clipboard.write(text) && action == "x" && ui.edit(Edit::Delete, false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Input, Rect};

    #[test]
    fn cut_requires_successful_copy() {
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
        assert!(!clipboard_action(&mut ui, &mut Local(None), "x"));
        assert_eq!(ui.text(field), Some("İşlem"));
        let mut clip = Local(Some(String::new()));
        assert!(clipboard_action(&mut ui, &mut clip, "x"));
        assert_eq!(ui.text(field), Some(""));
        assert!(clipboard_action(&mut ui, &mut clip, "v"));
        assert_eq!(ui.text(field), Some("İşlem"));
    }
}
