//! Accessibility tree, sent whole or as changes, and requests from assistive
//! technology. Changes are tracked apart from pixels, because a name or live
//! region is invisible and a hover highlight means nothing to a listener.
use super::*;
use accesskit::{Action, ActionData, Live, Node, NodeId, Role, TreeId, TreeInfo, TreeUpdate};

const WINDOW: NodeId = NodeId(0);

impl Id {
    pub(super) fn node(self) -> NodeId {
        NodeId(self.0)
    }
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
    /// Give up on details, for changes that reach every control.
    pub fn restart(&mut self) {
        self.all = true;
        self.changed = true;
        self.slots.clear();
    }
}

impl Ui {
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
        let moved = self.semantics.reported != self.focus;
        self.semantics.reported = self.focus;
        std::mem::take(&mut self.semantics.changed) || moved
    }
    /// Nodes that changed since the last update, or None without a change. The
    /// first update and those after changes to the modal group or scale are
    /// complete trees. Every update must reach the platform adapter.
    pub fn semantics_update(&mut self, v: Viewport, title: &str) -> Option<TreeUpdate> {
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
                let (clip, inner) = outer.enter(node, self.modal);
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
                    outer = outer.enter(self.controls.node(ancestor), self.modal).1;
                }
                let (clip, inner) = outer.enter(node, self.modal);
                found.push((slot, clip, inner));
                if node.stale == Stale::Tree {
                    self.controls.walk(slot, inner, |slot, node, outer| {
                        let (clip, inner) = outer.enter(node, self.modal);
                        found.push((slot, clip, inner));
                        Some(inner)
                    });
                }
            }
            // A control may be reached on its own and through an ancestor.
            found.sort_unstable_by_key(|f| f.0);
            found.dedup_by_key(|f| f.0);
        }
        let mut nodes: Vec<_> = found
            .into_iter()
            .map(|(slot, clip, state)| self.semantic_node(slot, clip, state, scale))
            .collect();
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
                let (clip, inner) = outer.enter(node, self.modal);
                states[slot as usize] = Some((clip, inner));
                Some(inner)
            });
        let mut nodes = Vec::with_capacity(self.controls.len() + 1);
        let mut at = self.controls.node(ROOT).after;
        while at != ROOT {
            let (clip, state) = states[at as usize].expect("every control is in the tree");
            nodes.push(self.semantic_node(at, clip, state, v.scale()));
            at = self.controls.node(at).after;
        }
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
    ) -> (NodeId, Node) {
        let entry = self.controls.node(slot);
        let c = self.controls.content(slot);
        let interactive = entry.target && state.enabled && state.reachable && clip.is_some();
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
            Some(Kind::Separator) => node.set_role(Role::Splitter),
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
        } else if c.kind.is_some() && c.editor.is_none() && !entry.group {
            // Only plain labels are read through their value.
            node.set_label(c.name.as_deref().unwrap_or(&c.text));
        } else {
            match &c.editor {
                None => node.set_value(c.text.as_str()),
                Some(editor) => {
                    if editor.masked {
                        node.set_role(Role::PasswordInput);
                    }
                    node.set_value(editor.shown(&c.text));
                    if editor.read_only {
                        node.set_read_only();
                    }
                    if interactive {
                        node.add_action(Action::Focus);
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
        match clip.map(|r| r.scale(scale)).filter(|r| r.valid()) {
            None => node.set_hidden(),
            Some(r) => node.set_bounds(accesskit::Rect::new(
                r.x as f64,
                r.y as f64,
                (r.x + r.w) as f64,
                (r.y + r.h) as f64,
            )),
        }
        if !entry.leaf() {
            node.set_children(self.child_nodes(slot));
        }
        (entry.id.node(), node)
    }
    pub fn access(&mut self, target: NodeId, action: Action) -> Response {
        let Some(id) = self.resolve(target.0) else {
            return Response::default();
        };
        match action {
            Action::Click => self.input(Input::Click(id)),
            Action::Focus => self.input(Input::Focus(id)),
            _ => Response::default(),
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
        (field && self.set_text(id, &text)).then_some(id)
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
