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
        // A child is one segment below its parent, so only a sibling can have the same id.
        let mut pending = vec![(&root, false)];
        while let Some((node, repeated)) = pending.pop() {
            if repeated {
                return Err(TreeError::DuplicateId(node.id.clone()));
            }
            let mut seen = HashMap::with_capacity(node.children.len());
            for child in &node.children {
                let Some(segment) = child.id.relative_to(&node.id) else {
                    return Err(TreeError::Detached {
                        parent: node.id.clone(),
                        child: child.id.clone(),
                    });
                };
                if let Some(twin) = seen.insert(segment, pending.len()) {
                    pending[twin].1 = true;
                }
                pending.push((child, false));
            }
        }
        Self::declare_frames(&mut root, None);
        Ok(Self { root })
    }

    /// The tree of `root` for a surface that is on screen: production code builds every tree here
    /// or in [`Self::whole`], because a page with a wrong node must never end the program that
    /// manages the windows.
    ///
    /// A node that [`Self::new`] refuses is left out, and the log names it. A build with debug
    /// assertions stops instead, so a test finds the wrong node.
    pub fn of(root: TreeNode) -> Self {
        debug_assert!(!answered(root.kind), "{} needs Tree::whole", root.id);
        let (tree, refused) = Self::reported(root);
        debug_assert!(refused.is_empty(), "wrong ids in the tree: {refused:?}");
        tree
    }

    /// The tree of a question, a sheet or a dialog: `None` when a node of it is refused, because
    /// nobody can answer a question with a part missing. The log names the node.
    pub fn whole(root: TreeNode) -> Option<Self> {
        let (tree, refused) = Self::reported(root);
        refused.is_empty().then_some(tree)
    }

    fn reported(root: TreeNode) -> (Self, Vec<NodeId>) {
        let (tree, refused) = Self::without_refused(root);
        // A key can be a name that the person wrote, so the log gets the path without the keys.
        let path = |id: &NodeId| id.rekeyed(|_| "*".into()).to_string();
        for node in &refused {
            tracing::error!(
                root = path(&tree.root.id),
                node = path(node),
                "a node with a wrong id is left out"
            );
        }
        (tree, refused)
    }

    /// The tree of `root` without the nodes that [`Self::new`] refuses, and the ids of those. Of
    /// nodes with one id none stays: a press on one could run the action of the other. A control
    /// goes with a text that stands with it or describes it, because the text can be its label or
    /// its warning.
    fn without_refused(mut root: TreeNode) -> (Self, Vec<NodeId>) {
        let (mut refused, mut gone) = (Vec::new(), HashSet::new());
        loop {
            let (_, changed) = leave_out(&mut root, &mut refused, &mut gone);
            if !changed {
                break;
            }
        }
        Self::declare_frames(&mut root, None);
        (Self { root }, refused)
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

/// What becomes of a node when nodes under it are left out.
#[derive(PartialEq)]
enum Left {
    /// It stays as it is.
    Whole,
    /// It stays, but a text went and the control that it may belong to is further up.
    LostText,
    /// It goes too.
    Nothing,
}

/// For each child of `node`, whether it is refused: it is not one segment below `node`, or a
/// sibling has its id. Two nodes of one id always have one parent, once every child is one segment
/// below its own.
fn refused_children(node: &TreeNode) -> Vec<bool> {
    let mut wrong = vec![false; node.children.len()];
    let mut seen = HashMap::with_capacity(node.children.len());
    for (at, child) in node.children.iter().enumerate() {
        match child.id.relative_to(&node.id) {
            Some(segment) => {
                if let Some(twin) = seen.insert(segment, at) {
                    wrong[twin] = true;
                    wrong[at] = true;
                }
            }
            None => wrong[at] = true,
        }
    }
    wrong
}

/// Takes the refused nodes out from under `node`, and the nodes that a line in `gone` describes.
fn leave_out(
    node: &mut TreeNode,
    refused: &mut Vec<NodeId>,
    gone: &mut HashSet<NodeId>,
) -> (Left, bool) {
    let mut wrong = refused_children(node).into_iter();
    let had_control = holds_control(node);
    let mut changed = false;
    let mut lost_text = false;
    node.children.retain_mut(|child| {
        let wrong = wrong.next() == Some(true);
        if wrong {
            refused.push(child.id.clone());
        }
        let goes = if wrong || child.described_by.iter().any(|line| gone.contains(line)) {
            lost_text |= !child.decorative && !holds_control(child);
            true
        } else {
            let (left, removed) = leave_out(child, refused, gone);
            changed |= removed;
            lost_text |= left == Left::LostText;
            left == Left::Nothing
        };
        if goes {
            changed = true;
            gone.extend(child.nodes().map(|node| node.id.clone()));
        }
        !goes
    });
    let left = if answered(node.kind) && changed {
        Left::Nothing
    } else if !lost_text || holds_parts(node.kind) {
        Left::Whole
    } else if had_control
        || matches!(
            node.kind,
            NodeKind::Card | NodeKind::ListRow | NodeKind::Fold | NodeKind::AreaBoard
        )
    {
        Left::Nothing
    } else {
        Left::LostText
    };
    (left, changed)
}

/// Whether a person answers a node of `kind` as a whole.
const fn answered(kind: NodeKind) -> bool {
    matches!(
        kind,
        NodeKind::Question | NodeKind::Sheet | NodeKind::Dialog
    )
}

/// Whether the parts of a node of `kind` say the same without each other.
const fn holds_parts(kind: NodeKind) -> bool {
    matches!(
        kind,
        NodeKind::Window | NodeKind::Sidebar | NodeKind::Page | NodeKind::List
    )
}

fn holds_control(node: &TreeNode) -> bool {
    node.nodes().any(|node| {
        matches!(
            node.role,
            Role::Button
                | Role::Switch
                | Role::ComboBox
                | Role::RadioButton
                | Role::TextField
                | Role::SpinButton
                | Role::Link
                | Role::Search
                | Role::NavigationItem
                | Role::MenuItem
        )
    })
}

#[cfg(test)]
mod tests;
