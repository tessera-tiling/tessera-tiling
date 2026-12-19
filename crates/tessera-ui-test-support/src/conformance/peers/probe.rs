// SPDX-License-Identifier: GPL-3.0-or-later
//! The drawn-values probe over a provider's peers: which kinds draw the drawn values, what a
//! realized peer reports, and that one probe edit reaches every peer it should.

use std::collections::HashMap;
use std::fmt::Debug;

use crate::toolkit::component::{NodeKind, Tree, TreeNode};
use crate::toolkit::id::NodeId;
use crate::toolkit::layout::{Rect, names_itself};
use crate::toolkit::native_exceptions::{ExceptionClass, PEER_TOLERANCE_CEILING};

use super::PeerInventory;

/// What a library realized for one node: where it sits and the drawn values it carries
/// (`D`: the CSS, the QML properties, the AppKit or Win32 values, whatever the library reads
/// back and can compare).
#[derive(Clone, Debug, PartialEq)]
pub struct Realized<D> {
    pub id: NodeId,
    pub rect: Rect,
    pub drawn: D,
    /// Whether the node draws from [`DrawnValues`](crate::toolkit::drawn::DrawnValues)
    /// ([`draws_drawn_values`]); the probe holds such a node to its drawn values alone, so a
    /// value that stays native on a node that moved is still found.
    pub draws: bool,
}

/// Whether a node of `kind` draws from `DrawnValues`: a card, a chip, the diagram, a layout
/// preview or an area board (its picture, thumbnail and screen), a toast and the HUD. Exhaustive
/// on purpose: a new kind says here whether its look is a drawn value.
pub const fn draws_drawn_values(kind: NodeKind) -> bool {
    match kind {
        NodeKind::Card
        | NodeKind::Chip
        | NodeKind::Diagram
        | NodeKind::Preview
        | NodeKind::AreaBoard
        | NodeKind::Toast
        | NodeKind::Hud => true,
        NodeKind::Window
        | NodeKind::Header
        | NodeKind::Footer
        | NodeKind::Sidebar
        | NodeKind::NavItem
        | NodeKind::Search
        | NodeKind::Page
        | NodeKind::Group
        | NodeKind::Fold
        | NodeKind::List
        | NodeKind::ListRow
        | NodeKind::Switch
        | NodeKind::Choice
        | NodeKind::Radio
        | NodeKind::Entry
        | NodeKind::Number
        | NodeKind::Color
        | NodeKind::Button
        | NodeKind::MenuButton
        | NodeKind::Link
        | NodeKind::Note
        | NodeKind::FieldButton
        | NodeKind::Feedback
        | NodeKind::Info
        | NodeKind::Banner
        | NodeKind::Table
        | NodeKind::Dialog
        | NodeKind::Question
        | NodeKind::Sheet
        | NodeKind::SecondarySurface
        | NodeKind::TrayMenu
        | NodeKind::MenuItem
        | NodeKind::Notification
        | NodeKind::ShortcutRecorder
        | NodeKind::SearchPopup
        | NodeKind::TextField
        | NodeKind::Separator => false,
    }
}

/// Whether `node` draws from `DrawnValues`: diagrams without a grid are native symbols,
/// and a board whose cards are flush has no drawn card margins.
pub fn node_draws_drawn_values(node: &TreeNode) -> bool {
    draws_drawn_values(node.kind)
        && !(node.kind == NodeKind::Diagram && node.diagram.is_none())
        && !(node.kind == NodeKind::AreaBoard
            && node.children.iter().all(|child| child.layout.flush))
}

/// The [`Realized`] of every node of `tree` that `inventory` has a peer for, in tree order;
/// `drawn` reads the drawn values of the peer of one node.
pub fn realized_from_inventory<D>(
    tree: &Tree,
    inventory: &impl PeerInventory,
    drawn: impl Fn(&NodeId) -> D,
) -> Vec<Realized<D>> {
    tree.nodes()
        .filter_map(|node| {
            let peer = inventory.peer(&node.id)?;
            Some(Realized {
                id: node.id.clone(),
                rect: peer.rect,
                drawn: drawn(&node.id),
                draws: node_draws_drawn_values(node),
            })
        })
        .collect()
}

/// The nodes of `after` that did not change from `before`: same place and same drawn values, or
/// (a node that [`draws`](Realized::draws) from `DrawnValues`) the same drawn values wherever it
/// sits, and not named in `exempt` (a node whose value is one of the closed native exceptions
/// E1-E5, each with its class). A node `before` has no peer for counts as changed.
///
/// A library reads `before` from the reference tree with `DrawnValues::DEFAULT` and `after`
/// from the restructured one (`test_support::restructured`) with `DrawnValues::PROBE`.
pub fn unchanged_by_probe<D: PartialEq + Clone>(
    before: &[Realized<D>],
    after: &[Realized<D>],
    exempt: &[(NodeId, ExceptionClass)],
) -> Vec<Realized<D>> {
    let before: HashMap<&NodeId, &Realized<D>> = before.iter().map(|r| (&r.id, r)).collect();
    after
        .iter()
        .filter(|now| !exempt.iter().any(|(id, _)| *id == now.id))
        .filter(|now| {
            before
                .get(&now.id)
                .is_some_and(|then| then.drawn == now.drawn && (now.draws || then.rect == now.rect))
        })
        .cloned()
        .collect()
}

/// Panics, naming every node [`unchanged_by_probe`] returns, so the library that keeps a
/// native value (or a native position) is found by node.
pub fn assert_probe_follows<D: PartialEq + Clone + Debug>(
    before: &[Realized<D>],
    after: &[Realized<D>],
    exempt: &[(NodeId, ExceptionClass)],
) {
    assert!(
        !before.is_empty() && !after.is_empty(),
        "the probe read back no node"
    );
    let kept = unchanged_by_probe(before, after, exempt);
    assert!(
        kept.is_empty(),
        "the probe changed neither place nor drawn values (a drawing node: its drawn values) of:\n{}",
        kept.iter()
            .map(|r| format!("{}: {:?}, {:?}", r.id, r.rect, r.drawn))
            .collect::<Vec<_>>()
            .join("\n")
    );
}

/// Panics when `inventory` lets a position drift further from the resolver than
/// [`PEER_TOLERANCE_CEILING`] allows `provider`, or when `provider` has no ceiling. The ceiling
/// only falls: a library that needs room has a native position of its own.
pub fn assert_tolerance_ratchet(provider: &str, inventory: &impl PeerInventory) {
    let ceiling = PEER_TOLERANCE_CEILING
        .iter()
        .find(|(name, _)| *name == provider)
        .map(|(_, ceiling)| *ceiling)
        .unwrap_or_else(|| panic!("{provider} has no tolerance ceiling"));
    assert!(
        inventory.tolerance() <= ceiling,
        "{provider}: tolerance {} is past its ceiling {ceiling}",
        inventory.tolerance()
    );
}

/// Panics when a peer of `inventory` carries a name other than the one `tree` declares, or when
/// no named node of `tree` has a peer. `tree` is a `poisoned` one the library realized: every
/// text and every domain key in it exists nowhere else, so a library that repeats a fixed name
/// or reads one off its own table cannot match.
pub fn assert_names_follow_tree(provider: &str, tree: &Tree, inventory: &impl PeerInventory) {
    let localizer = inventory.localizer();
    let mut matched = 0;
    for node in tree.nodes() {
        let name = node
            .accessible_name
            .as_ref()
            .or(node.text.as_ref().filter(|_| names_itself(node.kind)));
        let (Some(name), Some(peer)) = (name, inventory.peer(&node.id)) else {
            continue;
        };
        let expected = name.resolve(&localizer);
        assert_eq!(
            peer.accessible_name, expected,
            "{provider}: {:?} is named {:?}, the tree declares {expected:?}",
            node.id, peer.accessible_name
        );
        matched += 1;
    }
    assert!(
        matched > 0,
        "{provider}: no peer carries a name of the tree it realized"
    );
}

pub(super) fn within(actual: Rect, expected: Rect, tolerance: u32) -> bool {
    [
        (actual.x, expected.x),
        (actual.y, expected.y),
        (actual.width, expected.width),
        (actual.height, expected.height),
    ]
    .iter()
    .all(|(a, e)| a.abs_diff(*e) <= tolerance)
}
