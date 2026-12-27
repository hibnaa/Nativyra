//! Which window opened which, without any native handles.

/// Identifies a window for the lifetime of the process.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct WindowId(pub(crate) u64);

struct Node {
    id: WindowId,
    opener: Option<WindowId>,
    modal: bool,
}
#[derive(Default)]
pub(crate) struct Tree(Vec<Node>);
impl Tree {
    pub(crate) fn insert(&mut self, id: WindowId, opener: Option<WindowId>, modal: bool) {
        self.0.push(Node { id, opener, modal });
    }
    fn modals(&self, id: WindowId) -> impl DoubleEndedIterator<Item = WindowId> + '_ {
        self.0
            .iter()
            .filter(move |n| n.modal && n.opener == Some(id))
            .map(|n| n.id)
    }
    /// The modal window to answer before this one accepts input again.
    pub(crate) fn blocked_by(&self, id: WindowId) -> Option<WindowId> {
        let top = self.modals(id).next_back()?;
        Some(self.blocked_by(top).unwrap_or(top))
    }
    /// The window that waits for this modal one.
    pub(crate) fn owner(&self, id: WindowId) -> Option<WindowId> {
        self.0.iter().find(|n| n.id == id && n.modal)?.opener
    }
    /// Windows to close along with this one, in closing order. Modal windows
    /// go before their opener. Other windows stay open without it.
    pub(crate) fn closing(&self, id: WindowId) -> Vec<WindowId> {
        let mut order: Vec<_> = self
            .modals(id)
            .rev()
            .flat_map(|m| self.closing(m))
            .collect();
        order.push(id);
        order
    }
    /// Forget a closed window. Returns its opener while that is still open.
    pub(crate) fn remove(&mut self, id: WindowId) -> Option<WindowId> {
        let index = self.0.iter().position(|n| n.id == id)?;
        let node = self.0.remove(index);
        for child in &mut self.0 {
            if child.opener == Some(id) {
                child.opener = None;
            }
        }
        node.opener
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const W: [WindowId; 6] = [
        WindowId(0),
        WindowId(1),
        WindowId(2),
        WindowId(3),
        WindowId(4),
        WindowId(5),
    ];
    #[test]
    fn modal_chains_block_and_close_together() {
        let mut t = Tree::default();
        t.insert(W[0], None, false);
        t.insert(W[1], Some(W[0]), false);
        t.insert(W[2], Some(W[0]), true);
        t.insert(W[3], Some(W[2]), true);
        t.insert(W[4], Some(W[1]), true);
        assert_eq!(t.blocked_by(W[0]), Some(W[3]));
        assert_eq!(t.blocked_by(W[2]), Some(W[3]));
        assert_eq!(t.blocked_by(W[1]), Some(W[4]));
        assert_eq!(t.blocked_by(W[3]), None);
        assert_eq!((t.owner(W[2]), t.owner(W[1])), (Some(W[0]), None));
        assert_eq!(t.closing(W[0]), [W[3], W[2], W[0]]);
        assert_eq!(t.remove(W[3]), Some(W[2]));
        assert_eq!(t.blocked_by(W[0]), Some(W[2]));
        assert_eq!(t.remove(W[2]), Some(W[0]));
        assert_eq!(t.blocked_by(W[0]), None);
    }
    #[test]
    fn independent_windows_outlive_their_opener() {
        let mut t = Tree::default();
        t.insert(W[0], None, false);
        t.insert(W[1], Some(W[0]), false);
        assert_eq!(t.closing(W[0]), [W[0]]);
        assert_eq!(t.remove(W[0]), None);
        assert_eq!(t.remove(W[1]), None, "the opener is gone");
        assert_eq!(t.remove(W[1]), None);
    }
}
