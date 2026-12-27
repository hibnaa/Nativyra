//! Tree view: a virtual list of the rows whose ancestors are open. Only rows
//! on screen exist as controls.
use super::{widget::Widget, *};
use accesskit::{Action, Node, Role};
use std::collections::{HashMap, HashSet};

/// One entry of a tree, directly behind its parent or a previous sibling with
/// everything below it.
#[derive(Clone, Debug, PartialEq)]
pub struct TreeItem {
    /// Tells items apart when they are replaced, so that the selection and
    /// open branches stay.
    pub key: u64,
    /// Zero for the outermost items.
    pub depth: usize,
    pub label: String,
    /// Can be opened although it has no children yet.
    pub branch: bool,
}
impl TreeItem {
    pub fn new(key: u64, depth: usize, label: impl Into<String>) -> Self {
        Self {
            key,
            depth,
            label: label.into(),
            branch: false,
        }
    }
    /// Load its children when [`Event::Expanded`] arrives.
    pub fn branch(mut self) -> Self {
        self.branch = true;
        self
    }
}
/// Facts about an item that follow from the others.
#[derive(Clone, Copy)]
struct Place {
    /// Index behind its last descendant.
    end: usize,
    parent: Option<usize>,
    position: usize,
    siblings: usize,
}
pub(super) struct Outline {
    list: VirtualList,
    bar: Scrollbar,
    items: Vec<TreeItem>,
    places: Vec<Place>,
    open: HashSet<u64>,
    selected: Option<usize>,
    /// Items that are not inside a closed one.
    rows: Vec<usize>,
    offset: f64,
    /// Of a row, now and with a text scale of one.
    height: f64,
    base: f64,
}
const INDENT: f32 = 16.;
const BAR: f32 = 12.;

fn places(items: &[TreeItem]) -> Vec<Place> {
    let mut places: Vec<Place> = Vec::with_capacity(items.len());
    // Open ancestors, and how many children each has so far.
    let mut above: Vec<(usize, usize)> = Vec::new();
    let mut roots = 0;
    let mut children: HashMap<Option<usize>, usize> = HashMap::new();
    for (i, item) in items.iter().enumerate() {
        while above.last().is_some_and(|a| items[a.0].depth >= item.depth) {
            if let Some((closed, _)) = above.pop() {
                places[closed].end = i;
            }
        }
        let parent = above.last().map(|a| a.0);
        let count = above.last_mut().map_or(&mut roots, |a| &mut a.1);
        places.push(Place {
            end: items.len(),
            parent,
            position: *count,
            siblings: 0,
        });
        *count += 1;
        children.insert(parent, *count);
        above.push((i, 0));
    }
    for place in &mut places {
        place.siblings = children[&place.parent];
    }
    places
}
impl Outline {
    pub fn selected(&self) -> Option<usize> {
        self.selected
    }
    fn can_open(&self, i: usize) -> bool {
        self.items[i].branch || self.places[i].end > i + 1
    }
    fn is_open(&self, i: usize) -> bool {
        self.can_open(i) && self.open.contains(&self.items[i].key)
    }
    fn update_rows(&mut self) {
        self.rows.clear();
        let mut i = 0;
        while i < self.items.len() {
            self.rows.push(i);
            i = if self.is_open(i) {
                i + 1
            } else {
                self.places[i].end
            };
        }
    }
    /// Row of an item, or of the closed one around it.
    fn row_of(&self, item: usize) -> usize {
        self.rows.partition_point(|&r| r <= item).saturating_sub(1)
    }
    fn limit(&self, view: f64) -> f64 {
        (self.rows.len() as f64 * self.height - view).max(0.)
    }
}

impl Ui {
    /// Items inside each other with rows of a fixed height. Up and Down move
    /// the selection, Left and Right close, open and change levels, and
    /// letters search. Reports [`Event::Selected`], [`Event::Expanded`] and,
    /// for Enter, [`Event::Chosen`]. None when `height` is no sensible number.
    ///
    /// ```
    /// # use nativyra_ui::*;
    /// # let mut ui = Ui::default();
    /// let files = ui.tree_view(24.).unwrap();
    /// ui.set_name(files, "Files");
    /// ui.set_items(files, vec![
    ///     TreeItem::new(1, 0, "src"),
    ///     TreeItem::new(2, 1, "main.rs"),
    ///     TreeItem::new(3, 0, "target").branch(),
    /// ]);
    /// ui.set_open(files, 0, true);
    /// ui.select(files, Some(1));
    /// ```
    pub fn tree_view(&mut self, height: f32) -> Option<Id> {
        if !height.is_finite() || height < 1. {
            return None;
        }
        let id = self.panel(Rect::default(), Paint(Ink::Surface, 255), 4.);
        let scaled = height * self.text_scale;
        let list = VirtualList::new(self, scaled.max(1.), 1)?.with_style(Style::Flat);
        self.set_parent(list.group(), Some(id));
        // The tree itself speaks for its rows.
        self.set_kind(list.group(), Kind::Plain);
        let bar = Scrollbar::new(self);
        self.set_parent(bar.id(), Some(id));
        if let Some(c) = self.control_mut(bar.id()) {
            c.bar_of = Some(id);
        }
        let slot = self.slot(id)?;
        self.controls.content_mut(slot).widget = Some(Box::new(Widget::Tree(Box::new(Outline {
            list,
            bar,
            items: Vec::new(),
            places: Vec::new(),
            open: HashSet::new(),
            selected: None,
            rows: Vec::new(),
            offset: 0.,
            height: scaled.max(1.).into(),
            base: height.into(),
        }))));
        self.controls.node_mut(slot).target = true;
        Some(id)
    }
    /// Rows grow with their text.
    pub(super) fn rescale_trees(&mut self) {
        let mut trees = Vec::new();
        self.controls.walk(tree::ROOT, (), |slot, node, ()| {
            let c = self.controls.content(slot);
            if matches!(c.widget.as_deref(), Some(Widget::Tree(_))) {
                trees.push(node.id);
            }
            Some(())
        });
        let scale = f64::from(self.text_scale);
        for id in trees {
            if let Some(tree) = self.outline_mut(id) {
                let height = (tree.base * scale).max(1.);
                tree.offset *= height / tree.height;
                tree.height = height;
                tree.list.set_height(height);
            }
            self.refresh_tree(id);
        }
    }
    fn outline(&self, id: Id) -> Option<&Outline> {
        match self.state(id)? {
            Widget::Tree(tree) => Some(tree),
            _ => None,
        }
    }
    fn outline_mut(&mut self, id: Id) -> Option<&mut Outline> {
        match self.state_mut(id)? {
            Widget::Tree(tree) => Some(tree),
            _ => None,
        }
    }
    /// Replace all items of a tree. Those with the same key stay open and
    /// selected.
    pub fn set_items(&mut self, id: Id, items: Vec<TreeItem>) -> bool {
        let Some(tree) = self.outline_mut(id) else {
            return false;
        };
        let selected = tree.selected.map(|i| tree.items[i].key);
        tree.items = items;
        tree.places = places(&tree.items);
        tree.selected = selected.and_then(|key| tree.items.iter().position(|i| i.key == key));
        tree.update_rows();
        self.refresh_tree(id);
        true
    }
    /// Open or close an item. Returns false when nothing changed.
    pub fn set_open(&mut self, id: Id, index: usize, open: bool) -> bool {
        let Some(tree) = self.outline_mut(id) else {
            return false;
        };
        if index >= tree.items.len() || !tree.can_open(index) || tree.is_open(index) == open {
            return false;
        }
        let key = tree.items[index].key;
        if open {
            tree.open.insert(key);
        } else {
            tree.open.remove(&key);
        }
        tree.update_rows();
        self.refresh_tree(id);
        true
    }
    pub fn is_open(&self, id: Id, index: usize) -> bool {
        self.outline(id)
            .is_some_and(|t| index < t.items.len() && t.is_open(index))
    }
    pub(super) fn select_branch(&mut self, id: Id, index: Option<usize>) -> bool {
        let Some(tree) = self.outline_mut(id) else {
            return false;
        };
        if tree.selected == index || index.is_some_and(|i| i >= tree.items.len()) {
            return false;
        }
        tree.selected = index;
        if let Some(index) = index {
            // Show it, also inside closed items.
            let mut above = tree.places[index].parent;
            let mut opened = false;
            while let Some(i) = above {
                opened |= tree.open.insert(tree.items[i].key);
                above = tree.places[i].parent;
            }
            if opened {
                tree.update_rows();
            }
        }
        if let Some(index) = index {
            self.reveal_row(id, index);
        }
        self.refresh_tree(id);
        true
    }
    fn reveal_row(&mut self, id: Id, index: usize) {
        let view = f64::from(self.bounds(id).unwrap_or_default().h);
        if let Some(tree) = self.outline_mut(id) {
            let top = tree.row_of(index) as f64 * tree.height;
            tree.offset = tree.offset.min(top).max(top + tree.height - view);
        }
    }
    /// Scroll a tree. Returns whether rows moved.
    pub(super) fn scroll_tree(&mut self, id: Id, offset: f64) -> bool {
        let view = f64::from(self.bounds(id).unwrap_or_default().h);
        let Some(tree) = self.outline_mut(id) else {
            return false;
        };
        let offset = offset.clamp(0., tree.limit(view));
        if tree.offset == offset {
            return false;
        }
        tree.offset = offset;
        self.refresh_tree(id);
        true
    }
    pub(super) fn tree_offset(&self, id: Id) -> Option<f64> {
        self.outline(id).map(|t| t.offset)
    }
    pub(super) fn drag_tree(&mut self, id: Id, y: f32) -> bool {
        let Some(mut widget) = self.control_mut(id).and_then(|c| c.widget.take()) else {
            return false;
        };
        let offset = match &mut *widget {
            Widget::Tree(tree) => tree.bar.drag(self, y),
            _ => None,
        };
        if let Some(c) = self.control_mut(id) {
            c.widget = Some(widget);
        }
        offset.is_some_and(|offset| self.scroll_tree(id, offset))
    }
    pub(super) fn release_tree(&mut self, id: Id) {
        if let Some(tree) = self.outline_mut(id) {
            tree.bar.release();
        }
    }
    /// Bring the rows on screen up to date.
    pub(super) fn refresh_tree(&mut self, id: Id) {
        let bounds = self.bounds(id).unwrap_or_default();
        // The tree lies outside the control while its rows change.
        let Some(mut widget) = self.control_mut(id).and_then(|c| c.widget.take()) else {
            return;
        };
        if let Widget::Tree(tree) = &mut *widget {
            self.show_rows(tree, bounds);
        }
        if let Some(c) = self.control_mut(id) {
            c.widget = Some(widget);
        }
        if let Some(slot) = self.slot(id) {
            self.touch(slot, Stale::Own);
        }
    }
    fn show_rows(&mut self, tree: &mut Outline, bounds: Rect) {
        let view = f64::from(bounds.h);
        tree.offset = tree.offset.clamp(0., tree.limit(view));
        let content = tree.rows.len() as f64 * tree.height;
        let bar = if content > view { BAR } else { 0. };
        let r = Rect::new(0., 0., (bounds.w - bar).max(0.), bounds.h);
        let place = self.inside(bounds, r);
        let count = tree.rows.len();
        let offset = tree.offset;
        let shown = tree.list.show(self, place, count, offset, |_, _| {});
        if shown.is_none() {
            // No room for any row.
            self.set_bounds(tree.list.group(), Rect::default());
        }
        let strip = self.inside(bounds, Rect::new(r.w, 0., bar, r.h));
        tree.bar.layout(self, strip, content, offset);
        if shown.is_none() {
            return;
        }
        let size = widget::TEXT * self.text_scale;
        for (row, control) in tree.list.rows().collect::<Vec<_>>() {
            let i = tree.rows[row];
            let (item, facts) = (&tree.items[i], tree.places[i]);
            let selected = tree.selected == Some(i);
            let open = tree.can_open(i).then(|| tree.is_open(i));
            self.set_text(control, &item.label);
            let height = tree.height as f32;
            let left = 4. + item.depth as f32 * INDENT;
            let mut pieces = Vec::new();
            if let Some(open) = open {
                let (x, y) = (left + INDENT * 0.5, height * 0.5);
                let points = if open {
                    [(x - 5., y - 2.5), (x + 5., y - 2.5), (x, y + 3.)]
                } else {
                    [(x - 2.5, y - 5.), (x + 3., y), (x - 2.5, y + 5.)]
                };
                pieces.push(Piece::polygon(points, Paint(Ink::Foreground, 190)));
            }
            let at = left + INDENT + 4.;
            let r = Rect::new(at, 0., (place.w - at - 4.).max(0.), height);
            pieces.push(Piece::text(r, item.label.as_str(), size, Paint::TEXT));
            self.set_pieces(control, pieces);
            self.set_kind(control, Kind::Row { selected });
            self.set_branch(
                control,
                Widget::Branch {
                    level: item.depth,
                    position: facts.position,
                    siblings: facts.siblings,
                    open,
                    selected,
                },
            );
        }
    }
    fn set_branch(&mut self, row: Id, new: Widget) {
        let facts = |w: &Widget| match *w {
            Widget::Branch {
                level,
                position,
                siblings,
                open,
                selected,
            } => Some((level, position, siblings, open, selected)),
            _ => None,
        };
        let Some(slot) = self.slot(row) else { return };
        let c = self.controls.content_mut(slot);
        if c.widget.as_deref().and_then(facts) != facts(&new) {
            c.widget = Some(Box::new(new));
            self.touch(slot, Stale::Own);
        }
    }
    /// Tree and item that a row belongs to.
    fn branch(&self, row: Id) -> Option<(Id, usize)> {
        let id = self.path(row).nth(2)?;
        let tree = self.outline(id)?;
        Some((id, *tree.rows.get(tree.list.index(row)?)?))
    }
    pub(super) fn press_branch(&mut self, row: Id, pointer: bool) {
        let Some((id, index)) = self.branch(row) else {
            return;
        };
        if pointer
            && let (Some((x, y)), Some(r), Some(tree)) =
                (self.pointer, self.bounds(row), self.outline(id))
        {
            let left = tree.items[index].depth as f32 * INDENT;
            let sign = Rect::new(left, 0., INDENT + 8., r.h);
            if tree.can_open(index) && self.inside(r, sign).contains(x, y) {
                let open = !tree.is_open(index);
                self.open_branch(row, open);
                return;
            }
        }
        self.pick(id, index);
    }
    pub(super) fn open_branch(&mut self, row: Id, open: bool) -> bool {
        let found = self.branch(row);
        found.is_some_and(|(id, index)| self.open_item(id, index, open))
    }
    fn open_item(&mut self, id: Id, index: usize, open: bool) -> bool {
        let changed = self.set_open(id, index, open);
        if changed {
            self.events.push(Event::Expanded { id, index, open });
            // A selection never hides inside a closed item.
            if let Some(tree) = self.outline(id)
                && !open
                && let Some(s) = tree.selected
                && s > index
                && s < tree.places[index].end
            {
                self.pick(id, index);
            }
        }
        changed
    }
    pub(super) fn tree_key(&mut self, id: Id, key: Press, across: Option<f64>) -> bool {
        let page = self.bounds(id).unwrap_or_default().h;
        let Some(tree) = self.outline(id) else {
            return false;
        };
        let Some(last) = tree.rows.len().checked_sub(1) else {
            return false;
        };
        let page = ((f64::from(page) / tree.height) as usize)
            .saturating_sub(1)
            .max(1);
        let selected = tree.selected;
        let row = selected.map(|s| tree.row_of(s));
        let target = match key {
            Press::Down => row.map_or(0, |r| (r + 1).min(last)),
            Press::Up => row.map_or(last, |r| r.saturating_sub(1)),
            Press::PageDown => row.map_or(0, |r| (r + page).min(last)),
            Press::PageUp => row.map_or(last, |r| r.saturating_sub(page)),
            Press::Home => 0,
            Press::End => last,
            Press::Enter => {
                let Some(index) = selected else { return false };
                let path = vec![index];
                self.events.push(Event::Chosen { id, path });
                return true;
            }
            Press::Char(c) => {
                let labels: Vec<String> = tree
                    .rows
                    .iter()
                    .map(|&i| tree.items[i].label.clone())
                    .collect();
                match self.type_ahead(c, row, &labels) {
                    Some(row) => row,
                    None => return true,
                }
            }
            _ => {
                let (Some(across), Some(index)) = (across, selected) else {
                    return false;
                };
                let open = tree.is_open(index);
                if across > 0. {
                    if !open {
                        if tree.can_open(index) {
                            self.open_item(id, index, true);
                        }
                        return true;
                    }
                    // Into the first child, if there is one already.
                    if tree.places[index].end == index + 1 {
                        return true;
                    }
                    tree.row_of(index) + 1
                } else if open {
                    self.open_item(id, index, false);
                    return true;
                } else {
                    match tree.places[index].parent {
                        Some(parent) => tree.row_of(parent),
                        None => return true,
                    }
                }
            }
        };
        if let Some(index) = self.outline(id).map(|t| t.rows[target]) {
            self.pick(id, index);
        }
        true
    }
    pub(super) fn describe_tree(&self, tree: &Outline, active: bool, node: &mut Node) {
        node.set_role(Role::Tree);
        if active {
            node.add_action(Action::Focus);
        }
        let row = tree.selected.map(|s| tree.row_of(s));
        if let Some(id) = row.and_then(|r| tree.list.row(r)) {
            node.set_active_descendant(id.node());
        }
    }
}
