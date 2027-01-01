//! Accessibility tree, sent whole or as changes, and requests from assistive
//! technology. Changes are tracked apart from pixels, because a name or live
//! region is invisible and a hover highlight means nothing to a listener.
use super::*;
use accesskit::{
    Action, ActionData, Live, Node, NodeId, Role, SortDirection, TextDirection, TextPosition,
    TextSelection, TreeId, TreeInfo, TreeUpdate,
};
use std::sync::Arc;

const WINDOW: NodeId = NodeId(0);
/// Nodes inside a control carry their number above the bits of its Id.
const PART: u32 = 48;

impl Id {
    pub(super) fn node(self) -> NodeId {
        NodeId(self.0)
    }
    /// The nth node inside this control.
    fn part(self, n: usize) -> NodeId {
        NodeId(self.0 | (n as u64 + 1) << PART)
    }
}

/// Text area of a column that exists in the rows, relative to them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Area {
    pub column: usize,
    pub rect: Rect,
}
/// Columns of a table row, for assistive technology and drawing.
pub(super) struct Cells {
    areas: Arc<[Area]>,
    /// In the order of `areas`.
    texts: Vec<String>,
    /// Where pieces up to an index are cut off.
    pub clips: Vec<(u32, Rect)>,
    pub marks: Marks,
}
/// What a table draws on top of the content of a row.
#[derive(Clone, Copy, Default, PartialEq)]
pub(super) struct Marks {
    /// State of the check box at the start.
    pub check: Option<bool>,
    /// The current row or cell, shown while the table has the focus.
    pub frame: Option<Rect>,
    /// Line behind columns that stay while others scroll below them.
    pub edge: Option<f32>,
}
impl Cells {
    /// The table draws this row even without any pieces.
    pub fn drawn(&self) -> bool {
        !self.clips.is_empty() || self.marks != Marks::default()
    }
}

/// Outcome of a request from assistive technology.
#[derive(Default, Debug, PartialEq)]
pub struct Access {
    /// Handle it like the response to [`Ui::input`].
    pub response: Response,
    /// Text field with a new value.
    pub edited: Option<Id>,
}

/// Changes since the last update. Without assistive technology nobody asks
/// for updates, so the list gives way to a flag before it can grow.
pub(super) struct Pending {
    /// The next update is a full tree.
    all: bool,
    slots: Vec<Slot>,
    changed: bool,
    /// Focus at the last call of `take_semantics_change`.
    reported: Option<Id>,
    /// Scale, title and focus of the last update.
    sent: Option<(f32, String, NodeId)>,
}
impl Default for Pending {
    fn default() -> Self {
        Self {
            all: true,
            slots: Vec::new(),
            changed: true,
            reported: None,
            sent: None,
        }
    }
}
impl Pending {
    /// Whether anybody ever asked for updates.
    pub fn listening(&self) -> bool {
        self.sent.is_some()
    }
    /// Give up on details, for changes that reach every control.
    pub fn restart(&mut self) {
        self.all = true;
        self.changed = true;
        self.slots.clear();
    }
}

fn physical(r: Rect) -> accesskit::Rect {
    accesskit::Rect::new(
        r.x as f64,
        r.y as f64,
        (r.x + r.w) as f64,
        (r.y + r.h) as f64,
    )
}
impl Cells {
    fn text(&self, column: usize, pieces: &[Piece]) -> String {
        if let Some(text) = self.texts.get(column).filter(|t| !t.is_empty()) {
            return text.clone();
        }
        let area = self.areas[column].rect;
        let mut all = String::new();
        for piece in pieces {
            if let Piece::Text { rect, text, .. } = piece
                && (area.x..area.x + area.w).contains(&(rect.x + rect.w * 0.5))
            {
                if !all.is_empty() {
                    all.push(' ');
                }
                all.push_str(text);
            }
        }
        all
    }
}

impl Ui {
    pub(super) fn touch_id(&mut self, id: Id) {
        if let Some(slot) = self.slot(id) {
            self.touch(slot, Stale::Own);
        }
    }
    pub(super) fn touch(&mut self, slot: Slot, extent: Stale) {
        self.semantics.changed = true;
        if self.semantics.all {
            return;
        }
        let node = self.controls.node_mut(slot);
        if node.stale == Stale::No {
            self.semantics.slots.push(slot);
        }
        node.stale = node.stale.max(extent);
        // Slots of removed controls stay listed, which this bounds as well.
        if self.semantics.slots.len() > self.controls.len() + 64 {
            self.semantics.restart();
        }
    }
    /// Whether anything visible to assistive technology changed since the last
    /// call, including names and live regions that leave no damage. Resizing
    /// changes the tree too, but only the host knows about it.
    pub fn take_semantics_change(&mut self) -> bool {
        self.follow_targets();
        let moved = self.semantics.reported != self.focus;
        self.semantics.reported = self.focus;
        std::mem::take(&mut self.semantics.changed) || moved
    }
    /// Nodes that changed since the last update, or None without a change. The
    /// first update and those after changes to the modal group or scale are
    /// complete trees. Every update must reach the platform adapter.
    pub fn semantics_update(&mut self, v: Viewport, title: &str) -> Option<TreeUpdate> {
        self.follow_targets();
        let focus = self.focused_node();
        let scale = v.scale();
        let sent = self
            .semantics
            .sent
            .replace((scale, title.to_owned(), focus));
        let whole = self.semantics.all || sent.as_ref().is_none_or(|s| s.0 != scale);
        if whole {
            self.semantics.all = false;
            self.semantics.slots.clear();
            self.controls.settle();
            return Some(self.semantics(v, title));
        }
        let (_, old_title, old_focus) = sent?;
        if old_title != title {
            self.touch(ROOT, Stale::Own);
        }
        let mut slots = std::mem::take(&mut self.semantics.slots);
        if slots.is_empty() && old_focus == focus {
            return None;
        }
        let mut found = Vec::new();
        let window = self.controls.node(ROOT).stale != Stale::No;
        if slots.len() > self.controls.len() / 8 {
            // Cheaper than climbing to the root for every single change.
            let start = (self.outermost(), false);
            self.controls.walk(ROOT, start, |slot, node, (outer, all)| {
                let (clip, inner) = outer.enter(node, &self.modal);
                if all || node.stale != Stale::No {
                    found.push((slot, clip, inner));
                }
                Some((inner, all || node.stale == Stale::Tree))
            });
        } else {
            for &slot in &slots {
                let node = self.controls.node(slot);
                if slot == ROOT || node.stale == Stale::No {
                    continue;
                }
                let mut path: Vec<Slot> = self.controls.path(slot).skip(1).collect();
                let mut outer = self.outermost();
                while let Some(ancestor) = path.pop() {
                    outer = outer.enter(self.controls.node(ancestor), &self.modal).1;
                }
                let (clip, inner) = outer.enter(node, &self.modal);
                found.push((slot, clip, inner));
                if node.stale == Stale::Tree {
                    self.controls.walk(slot, inner, |slot, node, outer| {
                        let (clip, inner) = outer.enter(node, &self.modal);
                        found.push((slot, clip, inner));
                        Some(inner)
                    });
                }
            }
            // A control may be reached on its own and through an ancestor.
            found.sort_unstable_by_key(|f| f.0);
            found.dedup_by_key(|f| f.0);
        }
        let (mut nodes, mut parts) = (Vec::with_capacity(found.len()), Vec::new());
        for (slot, clip, state) in found {
            nodes.push(self.semantic_node(slot, clip, state, scale, &mut parts));
        }
        nodes.append(&mut parts);
        if window {
            nodes.push(self.window_node(title));
        }
        for slot in slots.drain(..) {
            self.controls.node_mut(slot).stale = Stale::No;
        }
        self.semantics.slots = slots;
        Some(TreeUpdate {
            tree: None,
            tree_id: TreeId::ROOT,
            nodes,
            focus,
        })
    }
    /// The complete accessibility tree. Does not affect
    /// [`semantics_update`](Self::semantics_update).
    pub fn semantics(&self, v: Viewport, title: &str) -> TreeUpdate {
        let mut states = vec![None; self.controls.capacity()];
        self.controls
            .walk(ROOT, self.outermost(), |slot, node, outer| {
                let (clip, inner) = outer.enter(node, &self.modal);
                states[slot as usize] = Some((clip, inner));
                Some(inner)
            });
        let mut nodes = Vec::with_capacity(self.controls.len() + 1);
        let mut parts = Vec::new();
        let mut at = self.controls.node(ROOT).after;
        while at != ROOT {
            let (clip, state) = states[at as usize].expect("every control is in the tree");
            nodes.push(self.semantic_node(at, clip, state, v.scale(), &mut parts));
            at = self.controls.node(at).after;
        }
        // Controls come first, in the shared order.
        nodes.append(&mut parts);
        nodes.push(self.window_node(title));
        TreeUpdate {
            tree: Some(TreeInfo::new(WINDOW)),
            tree_id: TreeId::ROOT,
            nodes,
            focus: self.focused_node(),
        }
    }
    fn window_node(&self, title: &str) -> (NodeId, Node) {
        let mut node = Node::new(Role::Window);
        node.set_label(title);
        node.set_children(self.child_nodes(ROOT));
        (WINDOW, node)
    }
    fn focused_node(&self) -> NodeId {
        self.focus.map_or(WINDOW, Id::node)
    }
    pub(super) fn outermost(&self) -> Inherited {
        Inherited {
            clip: None,
            enabled: true,
            reachable: self.modal.is_none(),
            reach: None,
            present: true,
            scrolls: false,
        }
    }
    fn child_nodes(&self, slot: Slot) -> Vec<NodeId> {
        let children = self.controls.children(slot);
        children.into_iter().map(|s| self.id(s).node()).collect()
    }
    fn semantic_node(
        &self,
        slot: Slot,
        clip: Option<Rect>,
        state: Inherited,
        scale: f32,
        parts: &mut Vec<(NodeId, Node)>,
    ) -> (NodeId, Node) {
        let entry = self.controls.node(slot);
        let c = self.controls.content(slot);
        let interactive = entry.target && state.enabled && state.reachable && state.present;
        let mut node = Node::new(if entry.group {
            Role::Group
        } else if c.editor.is_some() {
            Role::TextInput
        } else if c.button.is_some() {
            Role::Button
        } else {
            Role::Label
        });
        match c.kind {
            None => {}
            Some(Kind::Heading) => node.set_role(Role::Heading),
            Some(Kind::Menu) => node.set_role(Role::Menu),
            Some(Kind::MenuItem) => node.set_role(Role::MenuItem),
            Some(Kind::MenuCheck(on)) => {
                node.set_role(Role::MenuItemCheckBox);
                node.set_toggled(on.into());
            }
            Some(Kind::Submenu(open)) => {
                node.set_role(Role::MenuItem);
                node.set_has_popup(accesskit::HasPopup::Menu);
                node.set_expanded(open);
                if interactive {
                    node.add_action(if open {
                        Action::Collapse
                    } else {
                        Action::Expand
                    });
                }
            }
            Some(Kind::ListBox) => node.set_role(Role::ListBox),
            Some(Kind::ListOption { selected }) => {
                node.set_role(Role::ListBoxOption);
                node.set_selected(selected);
            }
            Some(Kind::Dialog) => {
                node.set_role(Role::Dialog);
                node.set_modal();
            }
            Some(Kind::Tooltip) => node.set_role(Role::Tooltip),
            Some(Kind::Plain) => node.set_role(Role::GenericContainer),
            Some(Kind::Separator) => node.set_role(Role::Splitter),
            Some(Kind::List) => node.set_role(Role::List),
            Some(Kind::Table { rows, columns }) => {
                node.set_role(Role::Table);
                node.set_row_count(rows);
                node.set_column_count(columns);
            }
            Some(Kind::TableRows) => node.set_role(Role::RowGroup),
            Some(Kind::ColumnHeader { sorted }) => {
                node.set_role(Role::ColumnHeader);
                if let Some(descending) = sorted {
                    node.set_sort_direction(if descending {
                        SortDirection::Descending
                    } else {
                        SortDirection::Ascending
                    });
                }
            }
            Some(Kind::Image) => node.set_role(Role::Image),
            Some(Kind::Tab { selected }) => {
                node.set_role(Role::Tab);
                node.set_selected(selected);
            }
            Some(Kind::Row { selected }) => {
                node.set_role(Role::ListItem);
                node.set_selected(selected);
            }
            Some(Kind::Toggle(on)) => {
                node.set_role(Role::CheckBox);
                node.set_toggled(on.into());
            }
            Some(Kind::Progress(v) | Kind::ScrollBar(v)) => {
                node.set_role(if matches!(c.kind, Some(Kind::Progress(_))) {
                    Role::ProgressIndicator
                } else {
                    Role::ScrollBar
                });
                node.set_min_numeric_value(0.);
                node.set_max_numeric_value(100.);
                node.set_numeric_value(v * 100.);
            }
        }
        if c.button.is_some() {
            node.set_label(c.name.as_deref().unwrap_or(&c.text));
            if interactive {
                node.add_action(Action::Click);
                node.add_action(Action::Focus);
            }
        } else if (c.kind.is_some() || c.widget.is_some()) && c.editor.is_none() && !entry.group {
            // Only plain labels are read through their value.
            node.set_label(c.name.as_deref().unwrap_or(&c.text));
        } else {
            match &c.editor {
                None => node.set_value(c.text.as_str()),
                Some(editor) => {
                    if editor.masked {
                        node.set_role(Role::PasswordInput);
                    }
                    if let Some(area) = editor.area.as_ref().filter(|_| c.kind.is_none()) {
                        node.set_role(if area.framed {
                            Role::MultilineTextInput
                        } else {
                            Role::Document
                        });
                    }
                    self.text_runs(slot, editor, scale, &mut node, parts);
                    if self.is_text_area(entry.id) {
                        node.set_scroll_y(self.area_offset(entry.id).unwrap_or(0.));
                        node.set_scroll_y_min(0.);
                        node.set_scroll_y_max(self.area_limit(entry.id));
                    }
                    if editor.read_only {
                        node.set_read_only();
                    }
                    if interactive {
                        node.add_action(Action::Focus);
                        node.add_action(Action::SetTextSelection);
                    }
                    if interactive && !editor.read_only {
                        node.add_action(Action::SetValue);
                    }
                }
            }
            if let Some(name) = &c.name {
                node.set_label(name.as_str())
            }
        }
        if matches!(c.kind, Some(Kind::ScrollBar(_))) && c.name.is_none() {
            node.set_label(self.strings.scroll_bar.as_str());
        }
        self.describe_widget(entry.id, interactive, &mut node);
        // Icon buttons would be announced twice.
        if let Some(tip) = &c.tooltip
            && c.name.as_ref() != Some(tip)
        {
            node.set_description(tip.as_str());
        }
        if let Some(size) = c.set_size {
            node.set_size_of_set(size)
        }
        if let Some(position) = c.set_position {
            node.set_position_in_set(position)
        }
        if c.live {
            node.set_live(Live::Polite)
        }
        if !state.enabled {
            node.set_disabled()
        }
        // Content that is scrolled out keeps its real place, so that it can be
        // found and asked for.
        let shown = clip.or(state.present.then_some(entry.rect));
        match shown.map(|r| r.scale(scale)).filter(|r| r.valid()) {
            None => node.set_hidden(),
            Some(r) => node.set_bounds(physical(r)),
        }
        if state.scrolls && state.present {
            node.add_action(Action::ScrollIntoView);
        }
        if entry.scroll {
            if c.kind.is_none() {
                node.set_role(Role::ScrollView);
            }
            node.set_clips_children();
            self.describe_scroll(slot, &mut node);
        }
        for child in self.controls.children(slot) {
            node.push_child(self.id(child).node());
        }
        if let Some(cells) = &c.cells {
            node.set_role(Role::Row);
            if let Some(row) = c.set_position {
                node.set_row_index(row);
            }
            for (i, area) in cells.areas.iter().enumerate() {
                let mut cell = Node::new(Role::Cell);
                cell.set_label(cells.text(i, &c.pieces));
                cell.set_column_index(area.column);
                if let Some(row) = c.set_position {
                    cell.set_row_index(row);
                }
                let r = self.inside(entry.rect, area.rect);
                match clip.and_then(|clip| r.intersect(clip)) {
                    None => cell.set_hidden(),
                    Some(r) => cell.set_bounds(physical(r.scale(scale))),
                }
                let id = entry.id.part(area.column);
                node.push_child(id);
                parts.push((id, cell));
            }
        }
        (entry.id.node(), node)
    }
    /// Describe the value and selection of a text field.
    fn text_runs(
        &self,
        slot: Slot,
        editor: &edit::Editor,
        scale: f32,
        node: &mut Node,
        parts: &mut Vec<(NodeId, Node)>,
    ) {
        let id = self.id(slot);
        let value = &self.controls.content(slot).text;
        let shown = editor.shown(value);
        let (runs, whole) = self.text_layout(slot, &shown, scale);
        for (n, r) in runs.iter().enumerate() {
            let mut run = Node::new(Role::TextRun);
            let line = &shown[r.range.clone()];
            run.set_value(line);
            // A word that goes on from the previous run does not start here.
            let before = shown[..r.range.start].chars().next_back();
            let inside = before.is_some_and(char::is_alphanumeric)
                && line.starts_with(char::is_alphanumeric);
            let words = editor.word_starts(line);
            let (mut starts, mut at) = (Vec::new(), 0);
            let mut words = words.into_iter().filter(|&w| w > 0 || !inside).peekable();
            for (i, &length) in r.lengths.iter().enumerate() {
                if words.next_if_eq(&at).is_some() {
                    starts.push(i as u8);
                }
                at += usize::from(length);
            }
            run.set_character_lengths(r.lengths.as_slice());
            run.set_word_starts(starts);
            if let Some(place) = &r.place {
                run.set_bounds(physical(place.rect));
                run.set_text_direction(if place.rtl {
                    TextDirection::RightToLeft
                } else {
                    TextDirection::LeftToRight
                });
                run.set_character_positions(place.positions.as_slice());
                run.set_character_widths(place.widths.as_slice());
            }
            let same = |other: usize| runs.get(other).is_some_and(|o| o.line == r.line);
            if n > 0 && same(n - 1) {
                run.set_previous_on_line(id.part(n - 1));
            }
            if same(n + 1) {
                run.set_next_on_line(id.part(n + 1));
            }
            node.push_child(id.part(n));
            parts.push((id.part(n), run));
        }
        let position = |offset: usize| {
            let run = runs.partition_point(|r| r.range.start <= offset).max(1) - 1;
            let mut left = offset.saturating_sub(runs[run].range.start);
            let index = runs[run].lengths.iter().take_while(|&&length| {
                let inside = left >= usize::from(length);
                left = left.saturating_sub(length.into());
                inside
            });
            TextPosition {
                node: id.part(run),
                character_index: index.count(),
            }
        };
        let (anchor, caret) = editor.shown_selection(value);
        node.set_text_selection(TextSelection {
            anchor: position(anchor),
            focus: position(caret),
        });
        // Of a very long text only the lines around the caret are told.
        if whole {
            node.set_value(shown);
        }
    }
    /// Columns of a table row. Empty texts are taken from the row's pieces.
    pub(super) fn set_cells(
        &mut self,
        id: Id,
        areas: &Arc<[Area]>,
        texts: Vec<String>,
        clips: Vec<(u32, Rect)>,
    ) {
        let Some(slot) = self.slot(id) else { return };
        let c = self.controls.content_mut(slot);
        let Some(old) = &mut c.cells else {
            let (areas, marks) = (areas.clone(), Marks::default());
            c.cells = Some(Box::new(Cells {
                areas,
                texts,
                clips,
                marks,
            }));
            self.touch(slot, Stale::Own);
            return;
        };
        let cut = std::mem::replace(&mut old.clips, clips) != old.clips;
        let same = Arc::ptr_eq(&old.areas, areas) || old.areas == *areas;
        if !same || old.texts != texts {
            (old.areas, old.texts) = (areas.clone(), texts);
            self.touch(slot, Stale::Own);
        }
        if cut {
            self.mark(id);
        }
    }
    /// Name a row after its cells.
    pub(super) fn name_row(&mut self, id: Id) {
        let Some(slot) = self.slot(id) else { return };
        let c = self.controls.content(slot);
        let Some(cells) = &c.cells else { return };
        let mut name = String::new();
        for i in 0..cells.areas.len() {
            let text = cells.text(i, &c.pieces);
            if !text.is_empty() {
                if !name.is_empty() {
                    name.push_str(", ");
                }
                name.push_str(&text);
            }
        }
        self.set_text(id, &name);
    }
    /// Let a group of table rows take the focus, and tell its current row.
    pub(super) fn set_rows_state(&mut self, id: Id, current: Option<Id>, multiple: bool) {
        let Some(slot) = self.slot(id) else { return };
        self.controls.node_mut(slot).target = true;
        let c = self.controls.content_mut(slot);
        if let Some(widget::Widget::Rows {
            current: old,
            multiple: several,
        }) = c.widget.as_deref_mut()
        {
            if (*old, *several) == (current, multiple) {
                return;
            }
            (*old, *several) = (current, multiple);
        } else {
            c.widget = Some(Box::new(widget::Widget::Rows { current, multiple }));
        }
        self.touch(slot, Stale::Own);
    }
    pub(super) fn takes_focus(&self, id: Id) -> bool {
        self.slot(id).is_some_and(|s| self.controls.node(s).target)
    }
    pub(super) fn set_marks(&mut self, id: Id, marks: Marks) {
        if let Some(cells) = self.control_mut(id).and_then(|c| c.cells.as_mut())
            && std::mem::replace(&mut cells.marks, marks) != marks
        {
            self.mark(id);
        }
    }
    /// Control that a node belongs to.
    fn owner(&self, node: NodeId) -> Option<Id> {
        self.resolve(node.0 & ((1 << PART) - 1))
    }
    /// Carry out any request from assistive technology. Covers
    /// [`access`](Self::access), [`access_value`](Self::access_value) and
    /// text selection.
    pub fn perform(&mut self, action: Action, target: NodeId, data: Option<ActionData>) -> Access {
        match (action, data) {
            (Action::SetTextSelection, Some(ActionData::SetTextSelection(selection))) => Access {
                response: Response {
                    changed: self.select_text(target, selection),
                    ..Default::default()
                },
                edited: None,
            },
            (Action::SetValue, Some(ActionData::NumericValue(value))) => Access {
                response: Response {
                    changed: self
                        .owner(target)
                        .is_some_and(|id| self.set_by_user(id, value)),
                    ..Default::default()
                },
                edited: None,
            },
            (Action::SetValue, data) => {
                let edited = self.access_value(target, data);
                Access {
                    response: Response {
                        changed: edited.is_some(),
                        ..Default::default()
                    },
                    edited,
                }
            }
            (action, _) => Access {
                response: self.access(target, action),
                edited: None,
            },
        }
    }
    fn select_text(&mut self, target: NodeId, selection: TextSelection) -> bool {
        let Some(id) = self.resolve(target.0).filter(|&id| self.interactive(id)) else {
            return false;
        };
        let Some(slot) = self.slot(id) else {
            return false;
        };
        let c = self.controls.content(slot);
        let Some(editor) = &c.editor else {
            return false;
        };
        let runs = self.text_layout(slot, &editor.shown(&c.text), 1.).0;
        let index = |p: TextPosition| {
            let run = (p.node.0 >> PART).checked_sub(1)? as usize;
            let run = runs.get(run).filter(|_| self.owner(p.node) == Some(id))?;
            let before = run.lengths.get(..p.character_index)?;
            let before: usize = before.iter().map(|&l| usize::from(l)).sum();
            Some(run.range.start + before)
        };
        let (Some(anchor), Some(focus)) = (index(selection.anchor), index(selection.focus)) else {
            return false;
        };
        self.select_shown(id, anchor, focus)
    }
    pub fn access(&mut self, target: NodeId, action: Action) -> Response {
        let Some(id) = self.owner(target) else {
            return Response::default();
        };
        match action {
            Action::Click => self.input(Input::Click(id)),
            Action::Focus => self.input(Input::Focus(id)),
            Action::ScrollIntoView => Response {
                changed: self.reveal(id),
                ..Default::default()
            },
            action => Response {
                changed: self.widget_action(id, action),
                ..Default::default()
            },
        }
    }
    /// Apply a text value set by assistive technology. Returns the field when
    /// its text changed.
    pub fn access_value(&mut self, target: NodeId, data: Option<ActionData>) -> Option<Id> {
        let id = self.resolve(target.0)?;
        let Some(ActionData::Value(text)) = data else {
            return None;
        };
        let editor = self.control(id).editor.as_ref();
        let field = editor.is_some_and(|e| !e.read_only) && self.interactive(id);
        if !field || !self.set_text(id, &text) {
            return None;
        }
        if !self.commit_number(id) {
            self.events.push(Event::Edited(id));
        }
        Some(id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn ids(update: Option<TreeUpdate>) -> Vec<u64> {
        let mut ids: Vec<u64> = update.unwrap().nodes.iter().map(|n| n.0.0).collect();
        ids.sort_unstable();
        ids
    }
    #[test]
    fn invisible_changes_are_reported_and_only_changed_nodes_sent() {
        let mut u = Ui::default();
        let v = Viewport::new(100, 100, 1.).unwrap();
        let group = u.group(v.bounds());
        let rows: Vec<Id> = (0..100)
            .map(|_| {
                let id = u.button("Row", Style::Normal);
                u.set_bounds(id, Rect::new(0., 0., 10., 10.));
                u.set_parent(id, Some(group));
                id
            })
            .collect();
        assert!(u.take_semantics_change() && !u.take_semantics_change());
        assert_eq!(u.semantics_update(v, "A").unwrap().nodes.len(), 102);
        assert_eq!(u.semantics_update(v, "A"), None);
        u.take_damage(v);

        u.set_name(rows[3], "Third");
        assert!(u.take_semantics_change());
        assert_eq!(u.take_damage(v), None, "a name is not drawn");
        assert_eq!(ids(u.semantics_update(v, "A")), [rows[3].raw()]);
        u.set_name(rows[3], "Third");
        u.set_live(rows[4], false);
        u.input(Input::Move(5., 5.));
        assert!(!u.take_semantics_change(), "nothing new to announce");
        u.set_live(rows[4], true);
        assert_eq!(ids(u.semantics_update(v, "A")), [rows[4].raw()]);

        // Focus travels without nodes and the title only with the window.
        u.input(Input::Focus(rows[5]));
        assert!(u.take_semantics_change());
        let update = u.semantics_update(v, "A").unwrap();
        assert_eq!((update.nodes.len(), update.focus), (0, rows[5].node()));
        assert_eq!(ids(u.semantics_update(v, "B")), [0]);

        u.remove(rows[6]);
        assert_eq!(ids(u.semantics_update(v, "B")), [group.raw()]);
        u.set_enabled(group, false);
        assert_eq!(ids(u.semantics_update(v, "B")).len(), 100);
        let zoomed = Viewport::new(100, 100, 2.).unwrap();
        assert_eq!(ids(u.semantics_update(zoomed, "B")).len(), 101);
    }
    #[test]
    fn text_fields_expose_and_accept_a_selection() {
        let mut u = Ui::default();
        let v = Viewport::new(100, 100, 1.).unwrap();
        let id = u.text_input("ab  c\u{301}d 👩‍💻").unwrap();
        u.set_bounds(id, v.bounds());
        u.input(Input::Focus(id));
        u.edit(Edit::Left, true);
        let tree = u.semantics(v, "");
        let (field, run) = (&tree.nodes[0].1, &tree.nodes[1]);
        assert_eq!(field.children(), [run.0]);
        assert_eq!(run.1.role(), Role::TextRun);
        assert_eq!(run.1.character_lengths(), [1, 1, 1, 1, 3, 1, 1, 11]);
        assert_eq!(run.1.word_starts(), [0, 4, 7]);
        let at = |node, character_index| TextPosition {
            node,
            character_index,
        };
        let selection = |a, b| TextSelection {
            anchor: a,
            focus: b,
        };
        assert_eq!(
            field.text_selection(),
            Some(&selection(at(run.0, 8), at(run.0, 7)))
        );
        let request = |u: &mut Ui, s| {
            let data = Some(ActionData::SetTextSelection(s));
            let done = u.perform(Action::SetTextSelection, id.node(), data);
            assert_eq!(done.edited, None);
            done.response.changed
        };
        assert!(request(&mut u, selection(at(run.0, 6), at(run.0, 4))));
        assert_eq!(u.selected_text(), Some("c\u{301}d"));
        assert!(!request(&mut u, selection(at(run.0, 6), at(run.0, 4))));
        for wrong in [at(run.0, 9), at(id.node(), 0), at(NodeId(9 << PART), 0)] {
            assert!(!request(&mut u, selection(wrong, wrong)));
        }
        let data = Some(ActionData::Value("new".into()));
        let done = u.perform(Action::SetValue, id.node(), data);
        assert!(done.edited == Some(id) && done.response.changed);

        // Long values need several runs, and masked ones reveal nothing.
        u.set_text(id, &"word ".repeat(153));
        let tree = u.semantics(v, "");
        let runs = &tree.nodes[1..4];
        assert_eq!(tree.nodes.len(), 5);
        assert_eq!(runs[1].1.next_on_line(), Some(runs[2].0));
        assert_eq!(runs[2].1.previous_on_line(), Some(runs[1].0));
        let end = at(runs[2].0, 255);
        assert_eq!(tree.nodes[0].1.text_selection(), Some(&selection(end, end)));
        assert!(request(
            &mut u,
            selection(at(runs[1].0, 0), at(runs[1].0, 4))
        ));
        assert_eq!(u.selected_text(), Some("word"));
        u.set_text(id, "né");
        u.set_masked(id, true);
        let tree = u.semantics(v, "");
        assert_eq!(tree.nodes[1].1.value(), Some("••"));
        assert!(tree.nodes[1].1.word_starts().is_empty());
        let end = at(run.0, 2);
        assert_eq!(tree.nodes[0].1.text_selection(), Some(&selection(end, end)));

        // The consumer behind every platform adapter agrees.
        u.set_masked(id, false);
        u.set_text(id, "two words");
        let mut tree = u.semantics(v, "");
        tree.focus = id.node();
        let tree = accesskit_consumer::Tree::new(tree, true);
        let field = tree.state().focus().unwrap();
        assert!(field.supports_text_ranges() && field.has_text_selection());
        assert_eq!(field.document_range().text(), "two words");
    }
    #[test]
    fn unread_changes_stay_bounded() {
        let mut u = Ui::default();
        let v = Viewport::new(100, 100, 1.).unwrap();
        u.semantics_update(v, "");
        for _ in 0..1000 {
            let id = u.label("x", 10., Align::Start);
            u.remove(id);
        }
        assert!(u.semantics.slots.len() <= 65);
        assert_eq!(u.semantics_update(v, "").unwrap().nodes.len(), 1);
    }
}
