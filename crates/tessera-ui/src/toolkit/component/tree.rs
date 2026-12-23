// SPDX-License-Identifier: GPL-3.0-or-later
//! Tree: the declared tree, its validation and queries.

use super::*;

/// Why a set of nodes is not a tree.
#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error)]
pub enum TreeError {
    #[error("{0}")]
    DuplicateId(NodeId),
    #[error("{parent} -> {child}")]
    Detached { parent: NodeId, child: NodeId },
}

/// A surface's nodes with unique ids, each child exactly one segment below its parent.
#[derive(Clone, Debug, PartialEq)]
pub struct Tree {
    pub(super) root: TreeNode,
}

impl Tree {
    pub fn new(mut root: TreeNode) -> Result<Self, TreeError> {
        let mut seen = HashSet::new();
        let mut pending = vec![&root];
        while let Some(node) = pending.pop() {
            if !seen.insert(&node.id) {
                return Err(TreeError::DuplicateId(node.id.clone()));
            }
            for child in &node.children {
                if !child.id.is_child_of(&node.id) {
                    return Err(TreeError::Detached {
                        parent: node.id.clone(),
                        child: child.id.clone(),
                    });
                }
            }
            pending.extend(&node.children);
        }
        Self::declare_frames(&mut root, None);
        Ok(Self { root })
    }

    /// The tree of `root` for a surface that is on screen: production code builds every tree here
    /// or in [`Self::whole`], because a page with a wrong node must never end the program that
    /// manages the windows.
    pub fn of(root: TreeNode) -> Self {
        Self::without_refused(root).0
    }

    /// The tree of a question, a sheet or a dialog: `None` when a node of it is refused, because
    /// nobody can answer a question with a part missing.
    pub fn whole(root: TreeNode) -> Option<Self> {
        Some(Self::without_refused(root).0)
    }

    /// The tree of `root` without the nodes that [`Self::new`] refuses, and the ids of those.
    fn without_refused(root: TreeNode) -> (Self, Vec<NodeId>) {
        let tree = Self::new(root).expect("the ids of a tree are unique and nested");
        (tree, Vec::new())
    }

    /// Sets [`TreeNode::frame`] on `node` and everything under it, `parent` being the kind of
    /// the node above.
    pub(super) fn declare_frames(node: &mut TreeNode, parent: Option<NodeKind>) {
        node.frame = if node.kind == NodeKind::Group {
            GroupFrame::of(node, parent)
        } else {
            GroupFrame::Bare
        };
        let kind = node.kind;
        for child in &mut node.children {
            Self::declare_frames(child, Some(kind));
        }
    }

    pub const fn root(&self) -> &TreeNode {
        &self.root
    }

    /// Every node, parents before children, siblings in display order.
    pub fn nodes(&self) -> impl Iterator<Item = &TreeNode> {
        self.root.nodes()
    }

    /// The nodes a form (`compact` or wide) gives a peer, in tree order: what [`Self::nodes`]
    /// holds less the nodes the form hides and the body of a closed fold, with all that is
    /// under them.
    pub fn realized_nodes(&self, compact: bool) -> impl Iterator<Item = &TreeNode> {
        let mut pending = vec![&self.root];
        std::iter::from_fn(move || {
            let node = pending.pop()?;
            if body_shown(node) {
                pending.extend(
                    node.children
                        .iter()
                        .rev()
                        .filter(|child| shown(child, compact)),
                );
            }
            Some(node)
        })
    }

    pub fn get(&self, id: &NodeId) -> Option<&TreeNode> {
        self.nodes().find(|node| &node.id == id)
    }

    /// The node a search anchor names: the one that carries the anchor, or `None` for an
    /// anchor no node of this tree answers to.
    ///
    /// The anchor of a search entry is the id the page gave the node, so no library keeps a
    /// table of its own.
    pub fn node_of_anchor(&self, anchor: &str) -> Option<&TreeNode> {
        self.nodes()
            .find(|node| node.anchor.as_deref() == Some(anchor))
    }
}

#[cfg(test)]
mod tests;
