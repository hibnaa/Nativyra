//! Control storage: an arena with tree links and one shared order. Slots are
//! reused but identities never are, so a stale or foreign Id finds nothing.
use super::{Control, Id};
use nativyra_core::Rect;
use nativyra_layout::LayoutId;
use std::{
    collections::{HashMap, HashSet},
    hash::{BuildHasherDefault, Hasher},
    ops::Index,
};

/// Identities are counters. Multiplying by an odd constant spreads their bits
/// and keeps neighbors in different buckets.
#[derive(Default)]
pub(super) struct IdHasher(u64);
impl Hasher for IdHasher {
    fn write(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.write_u64(self.0 ^ u64::from(b));
        }
    }
    fn write_u64(&mut self, n: u64) {
        self.0 = n.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    }
    fn finish(&self) -> u64 {
        self.0
    }
}
pub(super) type IdMap<T> = HashMap<Id, T, BuildHasherDefault<IdHasher>>;
pub(super) type IdSet = HashSet<Id, BuildHasherDefault<IdHasher>>;

pub(super) type Slot = u32;
/// Not a control: parent of everything without a parent and both ends of the
/// shared order. As a link it means that there is no neighbor.
pub(super) const ROOT: Slot = 0;

/// Paint, tab and hit order is creation order, independent of the tree. The
/// rows of a virtual list share the number of their group, which keeps them
/// directly behind it without renumbering anything else.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Key(u64, u64);
impl Key {
    const ABOVE: u64 = 1 << 63;
    /// Part of a pop-up, which lies above everything else.
    pub fn above(self) -> bool {
        self.0 & Self::ABOVE != 0
    }
    pub fn row(self, index: usize) -> Self {
        Self(self.0, index as u64 + 1)
    }
}

/// Links and the few fields that are read while visiting many controls.
pub(super) struct Node {
    pub id: Id,
    pub key: Key,
    pub rect: Rect,
    pub parent: Slot,
    first: Slot,
    last: Slot,
    previous: Slot,
    next: Slot,
    /// Neighbors in the shared order.
    pub before: Slot,
    pub after: Slot,
    pub enabled: bool,
    pub group: bool,
    pub panel: bool,
    /// Takes input: a button or a text field.
    pub target: bool,
    pub tab_stop: bool,
    /// Clips content that can be scrolled into view.
    pub scroll: bool,
    /// Neither gets pointer input nor keeps it from what is behind.
    pub pass: bool,
    /// Taken out of the layout, see [`super::Ui::set_hidden`].
    pub hidden: bool,
    pub layout: Option<LayoutId>,
    /// What assistive technology has not been told yet, see `semantics`.
    pub stale: Stale,
}
/// Extent of an unreported accessibility change.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Stale {
    No,
    Own,
    /// Descendants inherit the change, for example bounds or enabled state.
    Tree,
}
impl Node {
    fn new(id: Id, key: Key) -> Self {
        Self {
            id,
            key,
            rect: Rect::default(),
            parent: ROOT,
            first: ROOT,
            last: ROOT,
            previous: ROOT,
            next: ROOT,
            before: ROOT,
            after: ROOT,
            enabled: true,
            group: false,
            panel: false,
            target: false,
            tab_stop: true,
            scroll: false,
            pass: false,
            hidden: false,
            layout: None,
            stale: Stale::No,
        }
    }
    pub fn leaf(&self) -> bool {
        self.first == ROOT
    }
}

pub(super) struct Tree {
    slots: IdMap<Slot>,
    nodes: Vec<Node>,
    contents: Vec<Control>,
    free: Vec<Slot>,
    created: u64,
    /// Last control in the order that is not above the others.
    below: Slot,
}
impl Default for Tree {
    fn default() -> Self {
        Self {
            slots: IdMap::default(),
            nodes: vec![Node::new(Id(0), Key::default())],
            contents: vec![Control::default()],
            free: Vec::new(),
            created: 0,
            below: ROOT,
        }
    }
}
impl Index<&Id> for Tree {
    type Output = Control;
    fn index(&self, id: &Id) -> &Control {
        self.content(self.slots[id])
    }
}
impl Tree {
    pub fn len(&self) -> usize {
        self.slots.len()
    }
    /// One more than the highest slot ever used.
    pub fn capacity(&self) -> usize {
        self.nodes.len()
    }
    pub fn slot(&self, id: Id) -> Option<Slot> {
        self.slots.get(&id).copied()
    }
    pub fn node(&self, slot: Slot) -> &Node {
        &self.nodes[slot as usize]
    }
    pub fn node_mut(&mut self, slot: Slot) -> &mut Node {
        &mut self.nodes[slot as usize]
    }
    pub fn content(&self, slot: Slot) -> &Control {
        &self.contents[slot as usize]
    }
    pub fn content_mut(&mut self, slot: Slot) -> &mut Control {
        &mut self.contents[slot as usize]
    }

    /// Add a control without a parent at the end of the order.
    pub fn insert(&mut self, control: Control) -> Slot {
        self.created += 1;
        let node = Node::new(Id::fresh(), Key(self.created, 0));
        let id = node.id;
        let slot = if let Some(slot) = self.free.pop() {
            self.nodes[slot as usize] = node;
            self.contents[slot as usize] = control;
            slot
        } else {
            let slot = Slot::try_from(self.nodes.len()).expect("too many controls");
            self.nodes.push(node);
            self.contents.push(control);
            slot
        };
        self.slots.insert(id, slot);
        self.enter_order(slot, self.below);
        self.attach(slot, ROOT);
        slot
    }
    /// Remove one control. Its children must be gone already.
    fn delete(&mut self, slot: Slot) {
        debug_assert!(self.node(slot).leaf());
        self.detach(slot);
        self.leave_order(slot);
        self.node_mut(slot).stale = Stale::No;
        self.slots.remove(&self.nodes[slot as usize].id);
        self.contents[slot as usize] = Control::default();
        self.free.push(slot);
    }
    /// Remove a control with everything below it, children first.
    pub fn remove(&mut self, slot: Slot, mut removed: impl FnMut(&mut Node)) {
        let mut at = slot;
        loop {
            while !self.node(at).leaf() {
                at = self.node(at).last;
            }
            let parent = self.node(at).parent;
            self.delete(at);
            removed(self.node_mut(at));
            if at == slot {
                return;
            }
            at = parent;
        }
    }
    /// Give a row a new identity and place in the order, keeping its content.
    pub fn renew(&mut self, slot: Slot, key: Key, before: Slot) {
        let old = std::mem::replace(&mut self.node_mut(slot).id, Id::fresh());
        self.slots.remove(&old);
        self.slots.insert(self.nodes[slot as usize].id, slot);
        self.place(slot, key, before);
    }
    /// Move a control directly behind another one in the shared order.
    pub fn place(&mut self, slot: Slot, key: Key, before: Slot) {
        self.leave_order(slot);
        self.node_mut(slot).key = key;
        self.enter_order(slot, before);
        let parent = self.node(slot).parent;
        self.set_parent(slot, parent);
    }
    /// Move a control with everything below it to the end of the pop-ups or of
    /// the page, unless it is there already. Keeps their order.
    pub fn raise(&mut self, slot: Slot, above: bool) {
        if self.node(slot).key.above() != above {
            self.move_to_end(slot, above);
        }
    }
    /// Whether nothing comes after this control in its part of the order.
    pub fn is_last(&self, slot: Slot) -> bool {
        slot == self.below || slot == self.nodes[0].before
    }
    pub fn move_to_end(&mut self, slot: Slot, above: bool) {
        let mut moved = vec![slot];
        self.walk(slot, (), |s, _, ()| {
            moved.push(s);
            Some(())
        });
        moved.sort_unstable_by_key(|&s| self.node(s).key);
        let mut old = None;
        for slot in moved {
            let key = self.node(slot).key;
            // Rows of a list keep sharing the number of their group.
            if old != Some(key.0) {
                self.created += 1;
                old = Some(key.0);
            }
            let layer = if above { Key::ABOVE } else { 0 };
            // Out first, as it may be the last one itself.
            self.leave_order(slot);
            let end = if above {
                self.nodes[0].before
            } else {
                self.below
            };
            self.node_mut(slot).key = Key(self.created | layer, key.1);
            self.enter_order(slot, end);
            let parent = self.node(slot).parent;
            self.set_parent(slot, parent);
        }
    }
    /// Put everything below `top` directly behind it in the shared order, so
    /// that it is painted and focused there whenever it was created. Direct
    /// children come as listed, others after them. Returns false when they are
    /// in place already.
    pub fn gather(&mut self, top: Slot, first: &[Slot]) -> bool {
        let listed: HashSet<Slot> = first.iter().copied().collect();
        let others = self.children(top).into_iter();
        let others = others.filter(|s| !listed.contains(s));
        let mut wanted = Vec::new();
        for child in first.iter().copied().chain(others) {
            let start = wanted.len();
            wanted.push(child);
            self.walk(child, (), |s, _, ()| {
                wanted.push(s);
                Some(())
            });
            wanted[start..].sort_unstable_by_key(|&s| self.node(s).key);
        }
        let Key(number, _) = self.node(top).key;
        let key = |i: usize| Key(number, i as u64 + 1);
        let mut at = top;
        let mut placed = |(i, &s): (usize, &Slot)| {
            at = self.node(at).after;
            at == s && self.node(s).key == key(i)
        };
        if wanted.iter().enumerate().all(&mut placed) {
            return false;
        }
        for (i, &slot) in wanted.iter().enumerate() {
            self.node_mut(slot).key = key(i);
        }
        let mut before = top;
        for slot in wanted {
            self.leave_order(slot);
            self.enter_order(slot, before);
            let parent = self.node(slot).parent;
            self.set_parent(slot, parent);
            before = slot;
        }
        true
    }
    pub fn set_parent(&mut self, slot: Slot, parent: Slot) {
        self.detach(slot);
        self.attach(slot, parent);
    }

    fn enter_order(&mut self, slot: Slot, before: Slot) {
        let after = std::mem::replace(&mut self.node_mut(before).after, slot);
        self.node_mut(after).before = slot;
        let node = self.node_mut(slot);
        (node.before, node.after) = (before, after);
        let above = node.key.above();
        if before == self.below && !above {
            self.below = slot;
        }
    }
    fn leave_order(&mut self, slot: Slot) {
        let Node { before, after, .. } = *self.node(slot);
        if self.below == slot {
            self.below = before;
        }
        self.node_mut(before).after = after;
        self.node_mut(after).before = before;
    }
    /// Child lists are in arrival order, which nearly always is the shared
    /// order as well. Whoever depends on that order compares keys.
    fn attach(&mut self, slot: Slot, parent: Slot) {
        let Node { first, last, .. } = *self.node(parent);
        // Rows scrolled in at the top come before their siblings.
        let front = first != ROOT && self.node(slot).key < self.node(first).key;
        let (previous, next) = if front { (ROOT, first) } else { (last, ROOT) };
        self.link(parent, previous, slot);
        self.link(parent, slot, next);
        self.node_mut(slot).parent = parent;
    }
    fn detach(&mut self, slot: Slot) {
        let Node {
            parent,
            previous,
            next,
            ..
        } = *self.node(slot);
        self.link(parent, previous, next);
    }
    fn link(&mut self, parent: Slot, left: Slot, right: Slot) {
        if left == ROOT {
            self.node_mut(parent).first = right;
        } else {
            self.node_mut(left).next = right;
        }
        if right == ROOT {
            self.node_mut(parent).last = left;
        } else {
            self.node_mut(right).previous = left;
        }
    }

    /// Forget all pending accessibility changes.
    pub fn settle(&mut self) {
        for node in &mut self.nodes {
            node.stale = Stale::No;
        }
    }

    /// The control and its ancestors, nearest first.
    pub fn path(&self, slot: Slot) -> impl Iterator<Item = Slot> + '_ {
        std::iter::successors((slot != ROOT).then_some(slot), |&s| {
            let parent = self.node(s).parent;
            (parent != ROOT).then_some(parent)
        })
    }
    /// Direct children in the shared order.
    pub fn children(&self, slot: Slot) -> Vec<Slot> {
        let mut list = Vec::new();
        let mut at = self.node(slot).first;
        while at != ROOT {
            list.push(at);
            at = self.node(at).next;
        }
        if !list.is_sorted_by_key(|&s| self.node(s).key) {
            list.sort_unstable_by_key(|&s| self.node(s).key);
        }
        list
    }
    /// Visit everything below `top`, parents before children. State passes
    /// from each control to its children, and None leaves them out. Uses no
    /// recursion, so nesting depth is limited by memory only.
    pub fn walk<T: Copy>(
        &self,
        top: Slot,
        state: T,
        mut enter: impl FnMut(Slot, &Node, T) -> Option<T>,
    ) {
        let mut state = state;
        let mut outer = Vec::new();
        let mut at = self.node(top).first;
        while at != ROOT {
            let node = self.node(at);
            if let Some(inner) = enter(at, node, state)
                && !node.leaf()
            {
                outer.push(state);
                state = inner;
                at = node.first;
                continue;
            }
            let mut node = node;
            while node.next == ROOT {
                let Some(back) = outer.pop() else { return };
                state = back;
                node = self.node(node.parent);
            }
            at = node.next;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn order(t: &Tree) -> Vec<Slot> {
        std::iter::successors(Some(t.node(ROOT).after), |&s| Some(t.node(s).after))
            .take_while(|&s| s != ROOT)
            .collect()
    }
    #[test]
    fn links_order_and_reuse() {
        let mut t = Tree::default();
        let [a, b, c, d] = [(); 4].map(|_| t.insert(Control::default()));
        t.set_parent(d, a);
        t.set_parent(c, a);
        t.set_parent(b, c);
        assert_eq!(t.children(a), [c, d]);
        assert_eq!(t.path(b).collect::<Vec<_>>(), [b, c, a]);
        assert_eq!(order(&t), [a, b, c, d]);
        let mut seen = Vec::new();
        t.walk(ROOT, 0, |slot, _, depth| {
            seen.push((slot, depth));
            (slot != c).then_some(depth + 1)
        });
        assert_eq!(seen, [(a, 0), (c, 1), (d, 1)]);

        // A row goes behind its group and before everything created later.
        let row = t.insert(Control::default());
        t.set_parent(row, a);
        let key = t.node(a).key;
        t.renew(row, key.row(7), a);
        assert_eq!(order(&t), [a, row, b, c, d]);
        assert_eq!(t.children(a), [row, c, d]);
        assert!(t.node(row).key > key && t.node(row).key < t.node(b).key);

        let stale = t.node(b).id;
        let mut removed = 0;
        t.remove(c, |_| removed += 1);
        assert_eq!((removed, t.len(), t.slot(stale)), (2, 3, None));
        assert_eq!(order(&t), [a, row, d]);
        assert_eq!(t.children(a), [row, d]);
        let fresh = t.insert(Control::default());
        assert!([b, c].contains(&fresh) && t.node(fresh).id != stale);
        assert_eq!(t.slot(stale), None);
        t.remove(a, |_| {});
        assert_eq!((order(&t), t.children(ROOT)), (vec![fresh], vec![fresh]));
    }
    #[test]
    fn raised_controls_stay_behind_all_others() {
        let mut t = Tree::default();
        let [a, b, c] = [(); 3].map(|_| t.insert(Control::default()));
        t.set_parent(b, a);
        let row = t.insert(Control::default());
        t.set_parent(row, b);
        let key = t.node(b).key;
        t.renew(row, key.row(0), b);
        // Also when it is the last one already.
        t.raise(c, true);
        assert_eq!(order(&t), [a, b, row, c]);
        t.raise(a, true);
        let d = t.insert(Control::default());
        assert_eq!(order(&t), [d, c, a, b, row]);
        assert_eq!(t.node(row).key, t.node(b).key.row(0));
        t.raise(a, false);
        let e = t.insert(Control::default());
        assert_eq!(order(&t), [d, a, b, row, e, c]);
        assert_eq!(t.children(a), [b]);
        let sorted = |t: &Tree| order(t).is_sorted_by_key(|&s| t.node(s).key);
        assert!(sorted(&t));
        t.remove(e, |_| {});
        t.remove(a, |_| {});
        let f = t.insert(Control::default());
        assert_eq!(order(&t), [d, f, c]);
        assert!(sorted(&t));
    }
}
