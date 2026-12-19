// SPDX-License-Identifier: GPL-3.0-or-later
//! What changed between two realizations of a surface, by node id: the realizer applies
//! these and never builds the surface again.

use std::collections::{HashMap, HashSet};

use super::factory::ResolvedNode;
use super::id::NodeId;

/// One change to the peers of a surface.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Patch {
    /// The node left the tree.
    Remove(NodeId),
    /// The node is new; it goes at the index its [`ResolvedNode`] says.
    Create(NodeId),
    /// The node is still there and something about it changed.
    Update(NodeId),
    /// The node is still there, in another place among its siblings.
    Move { id: NodeId, index: usize },
}

/// The patches that turn the peers of `old` into those of `new`, both in tree order.
///
/// Removals come first, children before parents. The rest follow the tree order of `new`,
/// parents first, and a `Create` or `Move` index counts the siblings as the patches before it
/// left them, so each patch lands where the next one expects.
pub fn diff(old: &[ResolvedNode], new: &[ResolvedNode]) -> Vec<Patch> {
    let before: HashMap<&NodeId, &ResolvedNode> = old.iter().map(|node| (&node.id, node)).collect();
    let present: HashSet<&NodeId> = new.iter().map(|node| &node.id).collect();

    // A peer cannot become another kind, so a node whose kind changed is replaced with its
    // subtree: the children's peers hang from the old one.
    let mut replaced: HashSet<&NodeId> = HashSet::new();
    for node in new {
        let changed = before
            .get(&node.id)
            .is_some_and(|previous| previous.kind != node.kind);
        if changed
            || node
                .parent
                .as_ref()
                .is_some_and(|parent| replaced.contains(parent))
        {
            replaced.insert(&node.id);
        }
    }
    let mut gone: HashSet<&NodeId> = HashSet::new();
    for node in old {
        if !present.contains(&node.id)
            || replaced.contains(&node.id)
            || node
                .parent
                .as_ref()
                .is_some_and(|parent| gone.contains(parent))
        {
            gone.insert(&node.id);
        }
    }

    let mut patches: Vec<Patch> = old
        .iter()
        .rev()
        .filter(|node| gone.contains(&node.id))
        .map(|node| Patch::Remove(node.id.clone()))
        .collect();

    // The siblings of each parent in the order the peers hold them now.
    let mut order: HashMap<Option<&NodeId>, Vec<&NodeId>> = HashMap::new();
    for node in old.iter().filter(|node| !gone.contains(&node.id)) {
        order
            .entry(node.parent.as_ref())
            .or_default()
            .push(&node.id);
    }

    for node in new {
        let siblings = order.entry(node.parent.as_ref()).or_default();
        let Some(previous) = before.get(&node.id).filter(|_| !gone.contains(&node.id)) else {
            siblings.insert(node.index, &node.id);
            patches.push(Patch::Create(node.id.clone()));
            continue;
        };
        if siblings.get(node.index) != Some(&&node.id) {
            let from = siblings
                .iter()
                .position(|id| **id == node.id)
                .expect("a kept node is among the siblings of its parent");
            siblings.remove(from);
            siblings.insert(node.index, &node.id);
            patches.push(Patch::Move {
                id: node.id.clone(),
                index: node.index,
            });
        }
        if **previous != *node {
            patches.push(Patch::Update(node.id.clone()));
        }
    }
    patches
}
