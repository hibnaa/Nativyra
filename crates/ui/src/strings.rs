//! Words and signs that the library itself shows or announces. Everything
//! else comes from the application, and platforms name the kinds of controls.
use super::*;

/// Change the fields of the default, which is English:
///
/// ```
/// # use nativyra_ui::*;
/// # let mut ui = Ui::default();
/// let mut strings = Strings::default();
/// strings.scroll_bar = "Bildlaufleiste".into();
/// strings.decimal = ',';
/// ui.set_strings(strings);
/// ```
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Strings {
    /// Accessible name of scroll bars.
    pub scroll_bar: String,
    /// Accessible name of the check box that selects all rows of a table.
    pub select_all: String,
    /// Between whole numbers and fractions in number fields. A point is
    /// always understood as well.
    pub decimal: char,
}
impl Default for Strings {
    fn default() -> Self {
        Self {
            scroll_bar: "Scroll bar".into(),
            select_all: "Select all".into(),
            decimal: '.',
        }
    }
}
impl Ui {
    pub fn strings(&self) -> &Strings {
        &self.strings
    }
    /// Takes effect immediately, also for controls that exist already.
    pub fn set_strings(&mut self, strings: Strings) {
        if self.strings != strings {
            self.strings = strings;
            self.semantics.restart();
            self.rewrite_numbers();
        }
    }
}
