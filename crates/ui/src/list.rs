use super::{Id, Kind, Stale, Style, Ui};
use nativyra_core::Rect;
use nativyra_layout::visible_rows;
use std::ops::Range;

/// Fixed-height button rows owned by a clipping group. Keep row data in
/// the model. Call remove on the group to dispose of the whole list.
pub struct VirtualList {
    group: Id,
    height: f64,
    overscan: usize,
    first: usize,
    rows: Vec<Id>,
    /// What each row stands for, in the order of `rows`.
    keys: Vec<u64>,
    offset: f64,
    style: Style,
}

impl VirtualList {
    pub fn new(ui: &mut Ui, height: f32, overscan: usize) -> Option<Self> {
        if !height.is_finite() || height < 1. || overscan > 1024 {
            return None;
        }
        Some(Self {
            group: ui.group(Rect::default()),
            height: height.into(),
            overscan,
            first: 0,
            rows: Vec::new(),
            keys: Vec::new(),
            offset: 0.,
            style: Style::Normal,
        })
    }
    /// What the row of a control stands for, see `realize`.
    pub(super) fn key(&self, id: Id) -> Option<u64> {
        let i = self.rows.iter().position(|&r| r == id)?;
        self.keys.get(i).copied()
    }
    /// Takes effect with the next [`show`](Self::show).
    pub(super) fn set_height(&mut self, height: f64) {
        self.height = height;
    }
    /// Style of rows created from now on. Flat rows are announced as list
    /// items and skipped by Tab.
    pub fn with_style(mut self, style: Style) -> Self {
        self.style = style;
        self
    }
    /// Rows that currently exist, including overscan.
    pub fn rows(&self) -> impl Iterator<Item = (usize, Id)> + '_ {
        self.rows
            .iter()
            .enumerate()
            .map(|(i, &id)| (self.first + i, id))
    }
    pub fn group(&self) -> Id {
        self.group
    }
    pub fn offset(&self) -> f64 {
        self.offset
    }
    pub fn index(&self, id: Id) -> Option<usize> {
        self.rows
            .iter()
            .position(|&r| r == id)
            .map(|i| self.first + i)
    }
    pub fn row(&self, index: usize) -> Option<Id> {
        self.rows.get(index.checked_sub(self.first)?).copied()
    }

    /// Populate newly visible rows only. For model changes use refresh.
    /// Invalid geometry, excessive viewport sizes or detached rows fail before mutation.
    pub fn show(
        &mut self,
        ui: &mut Ui,
        bounds: Rect,
        count: usize,
        offset: f64,
        mut format: impl FnMut(usize, &mut String),
    ) -> Option<Range<usize>> {
        let viewport = f64::from(bounds.h);
        if !bounds.valid() || !offset.is_finite() {
            return None;
        }
        let offset = offset.clamp(0., (count as f64 * self.height - viewport).max(0.));
        let range = visible_rows(count, self.height, offset, viewport, self.overscan);
        let height = self.height;
        let place = |i: usize| ((i as f64 * height - offset) as f32, height as f32);
        let added = self.realize(ui, bounds, count, range.clone(), place, |i| i as u64)?;
        self.offset = offset;
        // The full tree is restored before invoking any application code.
        for index in added {
            let id = self.rows[index - self.first];
            format(index, &mut ui.control_mut(id)?.text);
        }
        Some(range)
    }
    /// Make controls for exactly these rows. `place` gives the top edge below
    /// the bounds and the height, `key` what tells a row apart. A row keeps its
    /// control, and with it hover, capture and content, while its key stays in
    /// the range, wherever it moves. Returns the rows that are new.
    pub(super) fn realize(
        &mut self,
        ui: &mut Ui,
        bounds: Rect,
        count: usize,
        range: Range<usize>,
        place: impl Fn(usize) -> (f32, f32),
        key: impl Fn(usize) -> u64,
    ) -> Option<Vec<usize>> {
        let group = ui.slot(self.group)?;
        let mine = |id: &Id| {
            ui.slot(*id)
                .is_some_and(|s| ui.controls.node(s).parent == group)
        };
        if !bounds.valid() || !self.rows.iter().all(mine) || range.len() > 16384 {
            return None;
        }
        ui.set_bounds(self.group, bounds);
        if self.style == Style::Flat && ui.controls.content(group).kind.is_none() {
            ui.set_kind(self.group, Kind::List);
        }
        ui.set_size_of_set(self.group, count);
        let keys: Vec<u64> = range.clone().map(key).collect();
        let (kept, mut pool) = self.keep(range.start, &keys);
        for &id in &pool {
            // Disabling marks damage only for rows that were enabled.
            ui.mark(id);
            ui.set_enabled(id, false);
            ui.unbind_text(id);
            ui.tokens.remove(&id);
        }
        let mut next = Vec::with_capacity(range.len());
        let mut added = Vec::new();
        // Rows stay directly behind their group in the shared order, whatever
        // the scroll direction. Other controls are never visited.
        let key = ui.controls.node(group).key;
        let mut before = group;
        for (index, kept) in range.clone().zip(kept) {
            let slot = if let Some(slot) = kept.and_then(|id| ui.slot(id)) {
                if ui.controls.node(slot).key != key.row(index) {
                    // It has another position now.
                    ui.controls.place(slot, key.row(index), before);
                    ui.touch(group, Stale::Own);
                }
                slot
            } else if let Some(slot) = pool.pop().and_then(|old| ui.slot(old)) {
                added.push(index);
                // Whatever the application put inside belonged to the old row.
                for child in ui.controls.children(slot) {
                    ui.remove(ui.id(child));
                }
                ui.controls.renew(slot, key.row(index), before);
                ui.touch(slot, Stale::Tree);
                ui.touch(group, Stale::Own);
                let node = ui.controls.node_mut(slot);
                node.enabled = true;
                node.rect = Rect::default();
                let c = ui.controls.content_mut(slot);
                c.text.clear();
                c.name = None;
                c.live = false;
                c.button = Some(self.style);
                c.pieces.clear();
                c.kind = None;
                c.cells = None;
                c.widget = None;
                c.tooltip = None;
                c.look = None;
                c.icon = None;
                slot
            } else {
                added.push(index);
                let id = ui.button("", self.style);
                ui.set_tab_stop(id, self.style != Style::Flat);
                let slot = ui.slot(id)?;
                ui.controls.place(slot, key.row(index), before);
                ui.controls.set_parent(slot, group);
                ui.touch(group, Stale::Own);
                slot
            };
            before = slot;
            let id = ui.id(slot);
            ui.set_position_in_set(id, index);
            if self.style == Style::Flat && ui.controls.content(slot).kind.is_none() {
                ui.set_kind(id, Kind::Row { selected: false });
            }
            let (y, height) = place(index);
            ui.set_bounds(id, Rect::new(bounds.x, bounds.y + y, bounds.w, height));
            next.push(id);
        }
        for old in pool {
            ui.remove(old);
        }
        self.first = range.start;
        self.rows = next;
        self.keys = keys;
        Some(added)
    }
    /// Existing controls for new keys that start at a row, and those left over.
    fn keep(&self, start: usize, keys: &[u64]) -> (Vec<Option<Id>>, Vec<Id>) {
        let mut old: Vec<Option<Id>> = self.rows.iter().copied().map(Some).collect();
        // Scrolling moves the range and leaves all rows at their positions.
        let mut kept: Vec<Option<Id>> = (start..)
            .zip(keys)
            .map(|(row, key)| {
                let i = row.checked_sub(self.first)?;
                (self.keys.get(i) == Some(key)).then(|| old[i].take())?
            })
            .collect();
        let left = old.iter().flatten().count();
        if left > 0 && kept.iter().any(Option::is_none) {
            // Others may have moved with a new order.
            let mut moved: std::collections::HashMap<u64, usize> = (0..old.len())
                .filter(|&i| old[i].is_some())
                .map(|i| (self.keys[i], i))
                .collect();
            for (slot, key) in kept.iter_mut().zip(keys) {
                if slot.is_none()
                    && let Some(i) = moved.remove(key)
                {
                    *slot = old[i].take();
                }
            }
        }
        (kept, old.into_iter().flatten().collect())
    }
    pub fn refresh(&self, ui: &mut Ui, mut format: impl FnMut(usize, &mut String)) {
        let mut text = String::new();
        for (i, &id) in self.rows.iter().enumerate() {
            text.clear();
            format(self.first + i, &mut text);
            ui.set_text(id, &text);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Input, Viewport};
    use std::fmt::Write;
    #[test]
    fn scroll_reuses_storage_without_retargeting_input() {
        let mut ui = Ui::default();
        let mut list = VirtualList::new(&mut ui, 20., 1).unwrap();
        let bounds = Rect::new(0., 0., 220., 100.);
        let label = |i: usize, s: &mut String| write!(s, "Row {i:07}").unwrap();
        assert_eq!(
            list.show(&mut ui, bounds, 1_000_000, 100., label),
            Some(4..11)
        );
        let first = list.row(4).unwrap();
        let survivor = list.row(6).unwrap();
        ui.set_tokens(
            first,
            crate::Tokens {
                surface: Some(1),
                ..Default::default()
            },
        );
        let ptr = ui.text(first).unwrap().as_ptr();
        let mut calls = 0;
        list.show(&mut ui, bounds, 1_000_000, 120., |i, s| {
            calls += 1;
            label(i, s);
        })
        .unwrap();
        assert_eq!(calls, 1);
        assert!(ui.tokens.is_empty());
        assert_eq!(list.row(6), Some(survivor));
        assert!(ui.resolve(first.raw()).is_none());
        assert_eq!(ui.text(list.row(11).unwrap()).unwrap().as_ptr(), ptr);
        ui.input(Input::Move(5., 5.));
        ui.input(Input::Down);
        assert_eq!(ui.focused(), Some(survivor));
        for jump in 1..=1000 {
            list.show(&mut ui, bounds, 1_000_000, jump as f64 * 20_000., label)
                .unwrap();
            assert!(ui.controls.len() <= 8);
        }
        assert_eq!(ui.input(Input::Up).activated, None);
        assert_eq!(ui.input(Input::Click(survivor)).activated, None);
        assert_eq!(ui.text(list.row(999999).unwrap()), Some("Row 0999999"));
        let tree = ui.semantics(Viewport::new(220, 100, 1.).unwrap(), "Rows");
        assert_eq!(tree.nodes.len(), 8);
        list.show(&mut ui, bounds, 0, 0., label).unwrap();
        assert_eq!(ui.controls.len(), 1);
        ui.remove(list.group());
        assert!(list.show(&mut ui, bounds, 5, 0., label).is_none());
    }
    #[test]
    fn rows_know_their_place_among_all() {
        let mut ui = Ui::default();
        let mut list = VirtualList::new(&mut ui, 20., 0)
            .unwrap()
            .with_style(Style::Flat);
        let bounds = Rect::new(0., 0., 100., 100.);
        list.show(&mut ui, bounds, 900, 0., |_, _| {}).unwrap();
        list.show(&mut ui, bounds, 900, 2000., |_, _| {}).unwrap();
        let tree = ui.semantics(Viewport::new(100, 100, 1.).unwrap(), "");
        let (group, rows) = (&tree.nodes[0].1, &tree.nodes[1..6]);
        assert_eq!(
            (group.role(), group.size_of_set()),
            (accesskit::Role::List, Some(900))
        );
        for (i, (_, row)) in rows.iter().enumerate() {
            assert_eq!(row.role(), accesskit::Role::ListItem);
            assert_eq!(row.position_in_set(), Some(100 + i));
        }
    }
    #[test]
    fn recycled_rows_drop_their_content_and_repaint() {
        let mut ui = Ui::default();
        let v = Viewport::new(100, 100, 1.).unwrap();
        let mut list = VirtualList::new(&mut ui, 20., 0).unwrap();
        let bounds = Rect::new(0., 0., 100., 100.);
        list.show(&mut ui, bounds, 100, 0., |_, _| {}).unwrap();
        let row = list.row(1).unwrap();
        let inner = ui.group(bounds);
        ui.controls
            .set_parent(ui.slot(inner).unwrap(), ui.slot(row).unwrap());
        ui.set_enabled(row, false);
        ui.take_damage(v);
        // Nothing replaces the disabled row, so its pixels must be damaged.
        list.show(&mut ui, bounds, 1, 0., |_, _| {}).unwrap();
        assert_eq!(ui.take_damage(v), Some(Rect::new(0., 20., 100., 80.)));
        assert_eq!(
            (ui.resolve(row.raw()), ui.resolve(inner.raw())),
            (None, None)
        );
        list.show(&mut ui, bounds, 100, 400., |_, _| {}).unwrap();
        assert_eq!(ui.controls.len(), 6);
        let order: Vec<Id> = ui.children(list.group()).collect();
        assert_eq!(order, list.rows().map(|r| r.1).collect::<Vec<_>>());
    }
}
