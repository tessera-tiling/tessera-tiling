// SPDX-License-Identifier: GPL-3.0-or-later
//! The mirror of the neutral tree: one entry per live node, keyed by node id.
//!
//! Peers hold only their node id and a shared handle to this store, so the iced `view()`
//! reads the whole surface without touching a widget. `update` stores the resolved node,
//! `move_to` changes its index, `remove` drops the entry and a second `remove` is a no-op.

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::rc::Rc;

use tessera_ui::toolkit::factory::ResolvedNode;
use tessera_ui::toolkit::id::NodeId;
use tessera_ui::toolkit::peers::Peer;

/// What the iced `view()` reads: the resolved node of every live peer, by node id.
#[derive(Clone, Debug)]
pub struct MirrorStore {
    inner: Rc<RefCell<BTreeMap<NodeId, ResolvedNode>>>,
    design: Rc<Cell<tessera_ui::Design>>,
    rtl: Rc<Cell<bool>>,
}

impl MirrorStore {
    /// An empty mirror.
    #[must_use]
    pub fn new() -> Self {
        Self {
            inner: Rc::new(RefCell::new(BTreeMap::new())),
            design: Rc::new(Cell::new(tessera_ui::Design::of(
                crate::platform::HERE,
                tessera_ui::UiProviderId::ICED,
                None,
            ))),
            rtl: Rc::new(Cell::new(false)),
        }
    }

    pub(crate) fn set_design(&self, design: tessera_ui::Design) {
        self.design.set(design);
    }

    pub(crate) fn set_direction(&self, rtl: bool) {
        self.rtl.set(rtl);
    }

    pub(crate) fn context(&self) -> (tessera_ui::Design, bool) {
        (self.design.get(), self.rtl.get())
    }

    /// The stored node of `id`, if its peer is still alive.
    #[must_use]
    pub fn get(&self, id: &NodeId) -> Option<ResolvedNode> {
        self.inner.borrow().get(id).cloned()
    }

    /// Every live node, in id order.
    #[must_use]
    pub fn nodes(&self) -> Vec<ResolvedNode> {
        self.inner.borrow().values().cloned().collect()
    }

    /// Whether any peer is still alive.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.inner.borrow().is_empty()
    }

    /// How many peers are still alive.
    #[must_use]
    pub fn len(&self) -> usize {
        self.inner.borrow().len()
    }

    fn insert(&self, node: &ResolvedNode) {
        self.inner
            .borrow_mut()
            .insert(node.id.clone(), node.clone());
    }

    fn set_index(&self, id: &NodeId, index: usize) {
        if let Some(stored) = self.inner.borrow_mut().get_mut(id) {
            stored.index = index;
        }
    }

    fn drop(&self, id: &NodeId) {
        self.inner.borrow_mut().remove(id);
    }
}

impl Default for MirrorStore {
    fn default() -> Self {
        Self::new()
    }
}

/// The peer of a node: its id and the shared mirror. Every [`Peer`] call touches only the
/// store, never a widget.
#[derive(Clone, Debug)]
pub struct IcedPeer {
    id: NodeId,
    store: MirrorStore,
}

impl IcedPeer {
    /// A peer of `node`, already stored in `store`.
    #[must_use]
    pub fn new(node: &ResolvedNode, store: &MirrorStore) -> Self {
        store.insert(node);
        Self {
            id: node.id.clone(),
            store: store.clone(),
        }
    }
}

impl Peer for IcedPeer {
    fn update(&mut self, node: &ResolvedNode) {
        self.store.insert(node);
    }

    fn move_to(&mut self, index: usize) {
        self.store.set_index(&self.id, index);
    }

    fn remove(&mut self) {
        self.store.drop(&self.id);
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use tessera_i18n::Localizer;
    use tessera_ui::toolkit::component::{NodeKind, TreeNode};
    use tessera_ui::toolkit::drawn::DrawnValues;
    use tessera_ui::toolkit::factory::{Position, ResolvedNode};
    use tessera_ui::toolkit::id::{NodeId, Surface};
    use tessera_ui::toolkit::layout::Rect;
    use tessera_ui::toolkit::peers::Peer;

    use super::{IcedPeer, MirrorStore};

    fn resolved(id: NodeId, index: usize) -> ResolvedNode {
        let node = TreeNode::new(id, NodeKind::Button);
        ResolvedNode::of(
            &node,
            None,
            index,
            Position::Frame(Rect {
                x: 0,
                y: 0,
                width: 1,
                height: 1,
            }),
            &Localizer::with_locale("en"),
            Rc::new(DrawnValues::DEFAULT),
        )
    }

    #[test]
    fn mirror_follows_peer_calls() {
        let store = MirrorStore::new();
        let id = NodeId::root(Surface::Preferences).child("button");
        let node = resolved(id.clone(), 0);
        let mut peer = IcedPeer::new(&node, &store);
        assert_eq!(store.len(), 1);
        assert_eq!(store.get(&id).expect("stored by new").index, 0);

        let moved = resolved(id.clone(), 2);
        peer.update(&moved);
        assert_eq!(store.get(&id).expect("stored by update").index, 2);

        peer.move_to(5);
        assert_eq!(store.get(&id).expect("kept by move").index, 5);

        peer.remove();
        assert!(store.get(&id).is_none());
        assert!(store.is_empty());

        peer.remove();
        assert!(store.is_empty());
    }
}
