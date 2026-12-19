// SPDX-License-Identifier: GPL-3.0-or-later
//! Folds: a header (a title, a short note and a disclosure arrow) over a body that shows or
//! hides. The open state is the core's: a fold is a [`NodeKind::Fold`] node whose
//! [`NodeState::Checked`] says whether it is open, and the page that holds it keeps the value
//! in a [`FoldState`], so it survives the rebuild of the tree.
//!
//! A peer draws the header and reports a press on the fold; the core flips the state and
//! builds the tree again. A closed fold has no body in any form: the realizer and the solver
//! leave the children of a closed fold without a peer and without a frame. The search rule is the core's too: a
//! match inside a closed fold opens it ([`open_for_anchor`]).

use std::collections::HashMap;

use super::component::{NodeKind, NodeState, TextRef, Tree, TreeNode};
use super::id::NodeId;

/// A fold of a page: the header of a body that shows or hides.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Fold {
    /// The id of the header: the node a peer presses and the tree holds.
    pub id: NodeId,
    /// The title the header shows.
    pub title: TextRef,
    /// The note the header shows beside the title: what the body holds.
    pub summary: TextRef,
    /// Whether the fold is open until the reader says otherwise.
    pub open: bool,
}

impl Fold {
    /// A fold with the header `id`, the title and the note beside it, open or closed until
    /// the reader says otherwise.
    pub fn new(id: NodeId, title: TextRef, summary: TextRef, open: bool) -> Self {
        Self {
            id,
            title,
            summary,
            open,
        }
    }

    /// The node of the fold: the header with its title, its note and its open state. The body
    /// is the children of the node; the realizer gives them no peer while the fold is closed.
    pub fn node(&self, state: &FoldState, body: Vec<TreeNode>) -> TreeNode {
        let open = state.is_open(&self.id, self.open);
        TreeNode::new(self.id.clone(), NodeKind::Fold)
            .with_text(self.title.clone())
            .with_summary(self.summary.clone())
            .with_state(NodeState::Checked(open))
            .with_children(body)
    }
}

/// The open state of the folds of a page, by the id of their header. The value is the
/// core's: it survives the rebuild of the tree, and no peer keeps one of its own.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct FoldState {
    /// The folds the reader opened or closed. A fold that is not here is open or closed as
    /// the page declares it.
    open: HashMap<NodeId, bool>,
}

impl FoldState {
    /// Whether the fold `id` is open: what the reader set, or what the page declares.
    pub fn is_open(&self, id: &NodeId, open: bool) -> bool {
        self.open.get(id).copied().unwrap_or(open)
    }

    /// Opens or closes the fold `id`.
    pub fn set(&mut self, id: &NodeId, open: bool) {
        self.open.insert(id.clone(), open);
    }

    /// Flips the fold `id` and says whether it is open now. The page says whether the fold
    /// starts open.
    pub fn toggle(&mut self, id: &NodeId, open: bool) -> bool {
        let now = !self.is_open(id, open);
        self.set(id, now);
        now
    }

    /// The fold that holds the node the anchor `anchor` names: the nearest fold above it.
    /// `None` when the anchor names no node, or a node no fold holds.
    pub fn fold_of_anchor(tree: &Tree, anchor: &str) -> Option<NodeId> {
        let node = tree.node_of_anchor(anchor)?;
        tree.nodes()
            .filter(|candidate| candidate.kind == NodeKind::Fold && node.id.is_under(&candidate.id))
            .max_by(|a, b| a.id.cmp(&b.id))
            .map(|candidate| candidate.id.clone())
    }

    /// The search rule of a fold, and the one reveal path of every page: a match inside a
    /// closed fold opens it. Every closed fold above the node the anchor names opens, not only
    /// the nearest, because a body under a closed outer fold has no peer either. The caller
    /// builds the tree again when this says `true`, realizes it, and then finds the peer and
    /// focuses it. `false` when the anchor names no node, or no closed fold holds it.
    pub fn open_for_anchor(&mut self, tree: &Tree, anchor: &str) -> bool {
        let Some(node) = tree.node_of_anchor(anchor) else {
            return false;
        };
        let mut opened = false;
        for fold in tree.nodes() {
            let closed = fold.kind == NodeKind::Fold && fold.state != NodeState::Checked(true);
            if closed && node.id.is_under(&fold.id) {
                self.set(&fold.id, true);
                opened = true;
            }
        }
        opened
    }
}
