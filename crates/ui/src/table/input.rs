//! Pointer, keys and the editor of a cell.
use super::*;

/// Changes nobody asks for must not pile up.
const LIMIT: usize = 256;
/// Columns move by this much with an arrow key.
const ACROSS: f64 = 40.;

impl Table {
    fn report(&mut self, change: TableChange) {
        // Only the last width while dragging and the last selection count.
        if let Some(last) = self.changes.back_mut() {
            let again = match (&*last, &change) {
                (TableChange::Selection, TableChange::Selection) => true,
                (
                    TableChange::Resized { column: a, .. },
                    TableChange::Resized { column: b, .. },
                ) => a == b,
                _ => false,
            };
            if again {
                *last = change;
                return;
            }
        }
        if self.changes.len() == LIMIT {
            self.changes.pop_front();
        }
        self.changes.push_back(change);
    }
    /// The oldest change by the user that was not taken yet. Ask after every
    /// method that gets input.
    pub fn next_change(&mut self) -> Option<TableChange> {
        self.changes.pop_front()
    }
    /// Meaning of an activated or right-clicked control. Tables that use
    /// [`control`](Self::control) do not need it.
    pub fn event(&self, id: Id) -> Option<TableEvent> {
        if let Some(row) = self.list.index(id) {
            return Some(TableEvent::Row(row));
        }
        let head = |h: &Option<Head>| h.is_some_and(|h| h.id == id);
        Some(TableEvent::Header(self.heads.iter().position(head)?))
    }
    /// Forward `Application::control`. Returns false for events of other
    /// controls. Takes care of clicks on rows with Ctrl and Shift, headers,
    /// check boxes and the editor.
    pub fn control(&mut self, ui: &mut Ui, event: &Event) -> bool {
        match *event {
            Event::Activated(id) => {
                if let Some(row) = self.list.index(id) {
                    self.click(ui, id, row);
                    return true;
                }
                let own = |h: Head| h.id == id || h.grip == Some(id);
                let Some(column) = self.heads.iter().position(|h| h.is_some_and(own)) else {
                    return false;
                };
                if self.heads[column].is_some_and(|h| h.id == id) {
                    let descending = self.sort == Some((column, false));
                    self.set_sort(ui, Some((column, descending)));
                    self.report(TableChange::Sort { column, descending });
                } else if ui.clicks() == 2 {
                    self.fit_column(ui, column);
                }
            }
            Event::Toggled { id, .. } if self.all == Some(id) => {
                if self.chosen() == self.keys.len() {
                    self.clear_selection();
                } else {
                    self.select_all();
                }
                self.report(TableChange::Selection);
            }
            Event::Left(id) => match &self.editing {
                Some(e) if e.field == id => {
                    if !e.away {
                        self.commit_edit(ui);
                    }
                }
                _ => return false,
            },
            Event::Measured { id, width } if id == self.group => {
                if let Some(column) = self.fitting.take() {
                    self.resize(ui, column, (width + 2. * PAD).ceil() + 1.);
                }
            }
            _ => return false,
        }
        true
    }
    fn resize(&mut self, ui: &mut Ui, column: usize, width: f32) -> bool {
        let changed = self.set_width(ui, column, Some(width));
        if changed && let Some(width) = self.width(column) {
            self.report(TableChange::Resized { column, width });
        }
        changed
    }
    /// Position in reading direction from the start of the table.
    fn along(&self, ui: &Ui, x: f32) -> f32 {
        if ui.mirrored() {
            self.bounds.x + self.bounds.w - x
        } else {
            x - self.bounds.x
        }
    }
    /// Column at a horizontal window position.
    pub fn column_at(&self, ui: &Ui, x: f32) -> Option<usize> {
        let x = self.along(ui, x);
        if x >= self.rows.w {
            return None;
        }
        let holds = |i: &usize| {
            let (c, pinned) = (self.cells[*i], self.columns[*i].pinned);
            pinned == (x < self.fixed) && (c.x..c.x + c.w).contains(&x)
        };
        (0..self.cells.len()).find(holds)
    }
    fn click(&mut self, ui: &mut Ui, id: Id, row: usize) {
        // Assistive technology clicks without a pointer.
        let pointer = ui.pointer().filter(|_| ui.hovered() == Some(id));
        let x = pointer.map(|p| p.0);
        if let Some(x) = x
            && self.all.is_some()
            && self.along(ui, x) < CHECK
        {
            if let Some(key) = self.keys.get(row) {
                self.toggle(key);
                self.current = Some((key, row));
                self.anchor = self.current;
                self.report(TableChange::Selection);
            }
            return;
        }
        let column = x.and_then(|x| self.column_at(ui, x));
        let moved = column.is_some_and(|c| std::mem::replace(&mut self.column, c) != c);
        if self.go(row, ui.modifiers(), false) || moved {
            self.report(TableChange::Selection);
        }
        let held = ui.modifiers();
        if ui.clicks() == 2 && !held.shift && !held.command {
            self.open(column);
        }
    }
    /// A double click or Enter.
    fn open(&mut self, column: Option<usize>) {
        let Some((key, _)) = self.current else { return };
        let editable = |&c: &usize| self.columns.get(c).is_some_and(|c| c.editable);
        self.report(match column.filter(editable) {
            Some(column) => TableChange::Edit { key, column },
            None => TableChange::Open { key },
        });
    }
    /// Forward `Application::context` before opening a menu. Selects the row
    /// unless it is selected already, and returns it.
    pub fn context(&mut self, id: Id) -> Option<Row> {
        let index = self.list.index(id)?;
        let key = self.keys.get(index)?;
        if !self.selection.contains(key) && self.go(index, Modifiers::default(), false) {
            self.report(TableChange::Selection);
        }
        Some(Row { index, key })
    }
    /// Forward `Application::key`. Returns false for keys without a meaning
    /// here, also while something else has the focus.
    ///
    /// Arrows, Page Up and Down, Home and End move. With Shift they extend the
    /// selection and with Ctrl they leave it alone. Space selects, Ctrl+Space
    /// adds or removes a row, Ctrl+A selects all, Ctrl+C copies, F2 edits the
    /// current cell and Enter opens the row.
    pub fn key(&mut self, ui: &mut Ui, key: Press, m: Modifiers) -> bool {
        let focus = ui.focused();
        if let Some(e) = &self.editing {
            let away = e.away && focus == Some(self.body());
            if focus == Some(e.field) || away {
                match key {
                    Press::Enter => {
                        self.commit_edit(ui);
                        self.move_by(ui, Step::Down, Modifiers::default());
                    }
                    Press::Escape => self.cancel_edit(ui),
                    // Moving on would lose sight of an open editor.
                    _ => return away,
                }
                return true;
            }
        }
        if focus != Some(self.body()) {
            return false;
        }
        let cells = self.columns.iter().any(|c| c.editable);
        let (ahead, back) = if ui.mirrored() {
            (Press::Left, Press::Right)
        } else {
            (Press::Right, Press::Left)
        };
        let step = match key {
            Press::Up => Step::Up,
            Press::Down => Step::Down,
            Press::PageUp => Step::PageUp,
            Press::PageDown => Step::PageDown,
            Press::Home | Press::End if cells && !m.command => {
                self.move_across(ui, key == Press::End, true);
                return true;
            }
            Press::Home => Step::First,
            Press::End => Step::Last,
            key if (key == ahead || key == back) && !m.command && !m.alt => {
                if cells {
                    self.move_across(ui, key == ahead, false);
                } else {
                    let way = if key == ahead { ACROSS } else { -ACROSS };
                    self.scroll_across(ui, self.across + way);
                }
                return true;
            }
            Press::Char(' ') => {
                let Some((key, row)) = self.current else {
                    return self.move_by(ui, Step::Down, m);
                };
                let several = self.mode == SelectionMode::Multiple;
                if several && (m.command || self.all.is_some()) {
                    self.toggle(key);
                    self.anchor = self.current;
                    self.report(TableChange::Selection);
                } else if self.go(row, m, false) {
                    self.report(TableChange::Selection);
                }
                return true;
            }
            Press::Char('a' | 'A') if m.command && self.mode == SelectionMode::Multiple => {
                self.select_all();
                self.report(TableChange::Selection);
                return true;
            }
            Press::Char('c' | 'C') if m.command && self.selection.len() > 0 => {
                self.report(TableChange::Copy);
                return true;
            }
            Press::F2 if self.current.is_some() && self.can_edit(self.column) => {
                self.open(Some(self.column));
                return true;
            }
            Press::Enter if self.current.is_some() => {
                self.open(None);
                return true;
            }
            _ => return false,
        };
        self.move_by(ui, step, m)
    }
    fn can_edit(&self, column: usize) -> bool {
        self.columns.get(column).is_some_and(|c| c.editable)
    }
    fn move_by(&mut self, ui: &mut Ui, step: Step, m: Modifiers) -> bool {
        let Some(row) = self.next(step) else {
            return false;
        };
        if self.go(row, m, true) {
            self.report(TableChange::Selection);
        }
        self.reveal(row);
        if self.columns.iter().any(|c| c.editable) {
            self.reveal_column(ui, self.column);
        }
        true
    }
    /// Move the current cell to the next column or the last one.
    fn move_across(&mut self, ui: &mut Ui, ahead: bool, far: bool) {
        let mut order: Vec<usize> = (0..self.columns.len()).collect();
        order.sort_by_key(|&i| !self.columns[i].pinned);
        let Some(last) = order.len().checked_sub(1) else {
            return;
        };
        let at = order.iter().position(|&i| i == self.column).unwrap_or(0);
        let next = match (ahead, far) {
            (true, true) => last,
            (false, true) => 0,
            (true, false) => (at + 1).min(last),
            (false, false) => at.saturating_sub(1),
        };
        if std::mem::replace(&mut self.column, order[next]) != order[next] {
            self.report(TableChange::Selection);
        }
        self.reveal_column(ui, order[next]);
    }

    /// Forward `Application::drag`. Returns true when rows moved. Only knows
    /// the vertical scroll bar, see [`drag_to`](Self::drag_to).
    pub fn drag(&mut self, ui: &Ui, id: Id, y: f32) -> bool {
        id == self.bar.id()
            && self
                .bar
                .drag(ui, y)
                .is_some_and(|offset| self.scroll_to(offset))
    }
    /// Forward `Application::drag` for the scroll bars and widths of columns.
    /// Returns true when anything moved.
    pub fn drag_to(&mut self, ui: &mut Ui, id: Id, x: f32, y: f32) -> bool {
        if id == self.side.id() {
            let across = self.side.drag(ui, x);
            return across.is_some_and(|across| self.scroll_across(ui, across));
        }
        let grip = |h: &Option<Head>| h.is_some_and(|h| h.grip == Some(id));
        let Some(column) = self.heads.iter().position(grip) else {
            return self.drag(ui, id, y);
        };
        let (at, cell) = (self.along(ui, x), self.cells[column]);
        let (_, off) = *self.grab.get_or_insert((column, at - cell.x - cell.w));
        self.resize(ui, column, at - off - cell.x)
    }
    /// Forward `Application::drag_end`.
    pub fn release(&mut self) {
        self.bar.release();
        self.side.release();
        self.grab = None;
    }

    /// Put a text field over a cell, usually after [`TableChange::Edit`]. Enter
    /// and leaving the field report [`TableChange::Edited`], Escape gives up.
    /// The field stays with its row while that is sorted or scrolled away.
    /// Returns false without such a cell or for a text that no field takes.
    pub fn edit(&mut self, ui: &mut Ui, key: u64, column: usize, text: &str) -> bool {
        self.cancel_edit(ui);
        let (Some(c), Some(row)) = (self.columns.get(column), self.keys.position(key)) else {
            return false;
        };
        let Some(field) = ui.text_input(text) else {
            return false;
        };
        ui.set_font(field, SIZE, c.align, true);
        ui.set_name(field, c.title.as_str());
        ui.set_parent(field, Some(self.body()));
        self.current = Some((key, row));
        self.column = column;
        self.editing = Some(Editing {
            key,
            column,
            field,
            away: true,
            enter: true,
        });
        self.reveal(row);
        self.reveal_column(ui, column);
        true
    }
    /// Key, column and text field of the cell being edited.
    pub fn editing(&self) -> Option<(u64, usize, Id)> {
        self.editing.as_ref().map(|e| (e.key, e.column, e.field))
    }
    /// Take over what was typed, as Enter does.
    pub fn commit_edit(&mut self, ui: &mut Ui) {
        if let Some(e) = &self.editing
            && let Some(text) = ui.text(e.field).map(str::to_owned)
        {
            let (key, column) = (e.key, e.column);
            self.report(TableChange::Edited { key, column, text });
        }
        self.cancel_edit(ui);
    }
    /// Close the editor without a change.
    pub fn cancel_edit(&mut self, ui: &mut Ui) {
        let Some(e) = self.editing.take() else { return };
        if ui.focused() == Some(e.field) {
            ui.input(Input::Focus(self.body()));
        }
        ui.remove(e.field);
    }
    pub(super) fn place_editor(&mut self, ui: &mut Ui) {
        let Some(mut e) = self.editing.take() else {
            return;
        };
        if ui.bounds(e.field).is_none() {
            // Removed by the application.
            return;
        }
        let row = self.list.rows().find(|r| self.list.key(r.1) == Some(e.key));
        let row = row.and_then(|(_, id)| ui.bounds(id));
        let place = row.zip(self.cells.get(e.column)).and_then(|(row, cell)| {
            let pinned = self.columns[e.column].pinned;
            let start = if pinned {
                cell.x
            } else {
                cell.x.max(self.fixed)
            };
            let width = (cell.x + cell.w).min(self.rows.w) - start;
            let place = ui.inside(row, Rect::new(start, 0., width, row.h));
            // A field that barely shows would only confuse.
            (width >= 16. && place.intersect(self.rows).is_some()).then_some(place)
        });
        let body = self.body();
        match place {
            Some(place) => {
                ui.set_bounds(e.field, place);
                let back = e.away && ui.focused() == Some(body);
                e.away = false;
                if e.enter || back {
                    ui.input(Input::Focus(e.field));
                }
                if std::mem::take(&mut e.enter) {
                    ui.edit(Edit::SelectAll, false);
                }
            }
            None => {
                // The focus waits in the table instead of going elsewhere.
                e.away = true;
                if ui.focused() == Some(e.field) {
                    ui.input(Input::Focus(body));
                }
                ui.set_bounds(e.field, Rect::default());
            }
        }
        self.editing = Some(e);
    }
}
