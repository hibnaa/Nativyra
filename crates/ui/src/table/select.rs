//! Selected rows, the current one, and moving between them.
use super::*;

/// How many rows the user can select.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SelectionMode {
    /// There still is a current row that keys move from.
    None,
    #[default]
    Single,
    /// Ctrl adds or removes one row, Shift extends a range, and Ctrl+A selects
    /// all rows.
    Multiple,
}

impl Table {
    /// Choose how rows are selected and let the table take the keyboard focus,
    /// so that Tab reaches it. A table without this call only shows a selection
    /// that the application makes.
    pub fn set_mode(&mut self, ui: &mut Ui, mode: SelectionMode) {
        self.mode = mode;
        if mode != SelectionMode::Multiple && self.selection.len() > 1 {
            self.clear_selection();
        }
        ui.set_rows_state(self.body(), None, mode == SelectionMode::Multiple);
    }
    pub fn mode(&self) -> SelectionMode {
        self.mode
    }
    /// Show a check box in front of every row and one for all rows in the
    /// header. A click on it changes only this row. Needs
    /// [`SelectionMode::Multiple`]. Follow with `draw` or `show`.
    pub fn set_checks(&mut self, ui: &mut Ui, checks: bool) {
        if checks == self.all.is_some() {
            return;
        }
        if let Some(all) = self.all.take() {
            ui.remove(all);
        } else {
            let all = ui.checkbox("", false);
            ui.set_name(all, ui.strings().select_all.clone());
            ui.set_parent(all, Some(self.group));
            self.all = Some(all);
        }
        self.arrange(ui);
    }

    /// Position of the selected row. With several, the one that keys move
    /// from, if it is selected.
    pub fn selected(&self) -> Option<usize> {
        let (key, row) = self.current?;
        self.selection.contains(key).then_some(row)
    }
    /// Select one row by its position, or none. Reports nothing, like all
    /// changes by the application.
    pub fn select(&mut self, row: Option<usize>) {
        match row.and_then(|row| Some((self.keys.get(row)?, row))) {
            Some(place) => {
                self.only(place);
            }
            None => {
                self.clear_selection();
                (self.current, self.anchor) = (None, None);
            }
        }
    }
    /// Select one row by its key. Returns false when it is not shown.
    pub fn select_key(&mut self, key: u64) -> bool {
        let row = self.keys.position(key);
        if let Some(row) = row {
            self.only((key, row));
        }
        row.is_some()
    }
    /// Add or take out one row, which need not be shown.
    pub fn set_selected(&mut self, key: u64, selected: bool) -> bool {
        if self.selection.contains(key) == selected {
            return false;
        }
        if !selected {
            self.selection.remove(key, key);
        } else {
            if self.mode != SelectionMode::Multiple {
                self.selection.clear();
            }
            self.selection.insert(key, key);
        }
        self.chosen = None;
        true
    }
    /// Replace the selection by any number of rows. A table for a single one
    /// keeps the first.
    pub fn select_keys(&mut self, mut keys: Vec<u64>) {
        if self.mode != SelectionMode::Multiple {
            keys.truncate(1);
        }
        self.selection = KeySet::collect(keys.into_iter());
        self.chosen = None;
    }
    /// Select every row that the table shows at the moment.
    pub fn select_all(&mut self) {
        if self.mode == SelectionMode::Multiple {
            self.selection = self.keys.set(0..self.keys.len());
            self.chosen = Some(self.keys.len());
        }
    }
    pub fn clear_selection(&mut self) {
        self.selection.clear();
        self.chosen = Some(0);
    }
    pub fn is_selected(&self, key: u64) -> bool {
        self.selection.contains(key)
    }
    /// Number of selected rows, including those that are filtered out.
    pub fn selected_count(&self) -> u64 {
        self.selection.len()
    }
    /// Keys of all selected rows, smallest first, including those that are
    /// filtered out.
    pub fn selected_keys(&self) -> impl Iterator<Item = u64> + '_ {
        self.selection.iter()
    }
    /// Selected rows on display, from top to bottom.
    pub fn selected_rows(&self) -> impl Iterator<Item = Row> + '_ {
        // Without any there is no need to look.
        let count = if self.selection.len() == 0 {
            0
        } else {
            self.keys.len()
        };
        let row = |index| Row {
            index,
            key: self.keys.get(index).unwrap_or(u64::MAX),
        };
        (0..count)
            .map(row)
            .filter(|row| self.selection.contains(row.key))
    }
    /// Forget rows that are not shown now: their selection, height and editor.
    /// For rows that were deleted, while filtered ones should stay selected.
    pub fn prune(&mut self) {
        if self.selection.len() > 0 {
            let present = self.keys.set(0..self.keys.len());
            self.selection.intersect(&present);
            self.chosen = Some(self.selection.len() as usize);
        }
        self.heights.prune(&self.keys);
    }
    /// The row that keys move from.
    pub fn current(&self) -> Option<Row> {
        self.current.map(|(key, index)| Row { index, key })
    }
    /// Column of the current cell in a table with editable columns.
    pub fn current_column(&self) -> usize {
        self.column
    }
    pub fn top(&mut self) {
        self.offset = 0.;
        self.select(None);
    }

    /// How many of the rows on display are selected.
    pub(super) fn chosen(&mut self) -> usize {
        if let Some(chosen) = self.chosen {
            return chosen;
        }
        let chosen = self.selected_rows().count();
        self.chosen = Some(chosen);
        chosen
    }
    /// Select one row and nothing else. Returns whether this is new.
    fn only(&mut self, place: (u64, usize)) -> bool {
        let same = self.selection.len() == 1 && self.selection.contains(place.0);
        if !same {
            self.selection.clear();
            self.selection.insert(place.0, place.0);
            self.chosen = Some(1);
        }
        self.anchor = Some(place);
        self.current.replace(place) != Some(place) || !same
    }
    /// The user went to a row. `keep` moves without selecting.
    pub(super) fn go(&mut self, row: usize, m: Modifiers, keep: bool) -> bool {
        let Some(key) = self.keys.get(row) else {
            return false;
        };
        let place = (key, row);
        let several = self.mode == SelectionMode::Multiple;
        if self.mode == SelectionMode::None {
            return self.current.replace(place) != Some(place);
        }
        if !several || !(m.shift || m.command) {
            return self.only(place);
        }
        let moved = self.current.replace(place) != Some(place);
        if !m.shift {
            self.anchor = Some(place);
            if keep {
                return moved;
            }
            self.toggle(key);
            return true;
        }
        let from = self.anchor.get_or_insert(place).1;
        let (first, last) = (from.min(row), from.max(row));
        let range = self.keys.set(first..last + 1);
        if m.command {
            self.selection.union(range);
            self.chosen = None;
        } else {
            if range == self.selection {
                return moved;
            }
            self.selection = range;
            self.chosen = Some(last + 1 - first);
        }
        true
    }
    pub(super) fn toggle(&mut self, key: u64) {
        let on = self.selection.contains(key);
        let chosen = self.chosen;
        self.set_selected(key, !on);
        // Only rows on display are toggled one by one.
        self.chosen = match chosen {
            Some(n) if self.mode == SelectionMode::Multiple => Some(if on { n - 1 } else { n + 1 }),
            _ => None,
        };
    }
    /// Move the selection. Returns false for an empty table.
    pub fn step(&mut self, step: Step) -> bool {
        let Some(row) = self.next(step) else {
            return false;
        };
        self.go(row, Modifiers::default(), false);
        self.reveal(row);
        true
    }
    pub(super) fn next(&self, step: Step) -> Option<usize> {
        let last = self.keys.len().checked_sub(1)?;
        let page = f64::from(self.rows.h - self.height);
        let current = self.current.map(|c| c.1);
        let row = match (step, current) {
            (Step::First, _) | (Step::Down | Step::PageDown, None) => 0,
            (Step::Last, _) | (Step::Up | Step::PageUp, None) => last,
            (Step::Up, Some(s)) => s.saturating_sub(1),
            (Step::Down, Some(s)) => s + 1,
            (Step::PageUp, Some(s)) => {
                let to = self.heights.row(s).0 - page;
                let row = self.heights.at(to);
                // Only as far as this row stays on screen.
                let cut = self.heights.row(row).0 < to;
                (row + usize::from(cut)).min(s.saturating_sub(1))
            }
            (Step::PageDown, Some(s)) => self.heights.at(self.heights.row(s).0 + page).max(s + 1),
        };
        Some(row.min(last))
    }
    /// Selected rows, one per line, with their cells in the order on screen
    /// and tabs between them, as spreadsheets expect it.
    pub fn copy_text(&self, mut cell: impl FnMut(Row, usize) -> String) -> String {
        let mut order: Vec<usize> = (0..self.columns.len()).collect();
        order.sort_by_key(|&i| !self.columns[i].pinned);
        let mut all = String::new();
        for row in self.selected_rows() {
            if !all.is_empty() {
                all.push('\n');
            }
            for (n, &column) in order.iter().enumerate() {
                if n > 0 {
                    all.push('\t');
                }
                let text = cell(row, column);
                if text.contains(['\t', '\n', '\r', '"']) {
                    all.push('"');
                    all.push_str(&text.replace('"', "\"\""));
                    all.push('"');
                } else {
                    all.push_str(&text);
                }
            }
        }
        all
    }
    /// State of the selection in the controls on screen.
    pub(super) fn mark_rows(&mut self, ui: &mut Ui) {
        let cells = self.columns.iter().any(|c| c.editable);
        let w = self.rows.w;
        let pinned = self.fixed > if self.all.is_some() { CHECK } else { 0. };
        let mut active = None;
        for (index, id) in self.list.rows() {
            let key = self.keys.get(index).unwrap_or(u64::MAX);
            let selected = self.selection.contains(key);
            ui.set_kind(id, Kind::Row { selected });
            let mut frame = None;
            if self.current.is_some_and(|c| c.1 == index) {
                active = Some(id);
                let h = self.heights.row(index).1 as f32;
                frame = Some(Rect::new(0., 0., w, h));
                if cells && let Some(c) = self.cells.get(self.column) {
                    let start = if self.columns[self.column].pinned {
                        c.x
                    } else {
                        c.x.max(self.fixed)
                    };
                    let width = (c.x + c.w).min(w) - start;
                    frame = (width > 0.).then(|| Rect::new(start, 0., width, h));
                }
            }
            let marks = Marks {
                check: self.all.map(|_| selected),
                frame,
                edge: (pinned && self.across > 0.).then_some(self.fixed),
            };
            ui.set_marks(id, marks);
        }
        if ui.takes_focus(self.body()) {
            let several = self.mode == SelectionMode::Multiple;
            ui.set_rows_state(self.body(), active, several);
        }
        if let Some(all) = self.all {
            let (chosen, count) = (self.chosen(), self.keys.len());
            let state = match chosen {
                0 => Check::Off,
                n if n == count => Check::On,
                _ => Check::Mixed,
            };
            ui.set_check(all, state);
        }
    }
}
