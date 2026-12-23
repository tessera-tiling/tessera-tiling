// SPDX-License-Identifier: GPL-3.0-or-later
//! The conformance check asks the profile for the role of a node where it sits
//! ([`Profile::role_at`]), not for the role of its kind alone: a profile whose component
//! depends on the parent is not reported as a mismatch when its peers follow that rule.

use std::collections::HashMap;

use tessera_i18n::Localizer;
use tessera_ui::toolkit::component::{NodeKind, Tree, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::id::NodeId;
use tessera_ui::toolkit::layout::{Direction, Size, Viewport, solve};
use tessera_ui::toolkit::profile::{Profile, RoleSite};
use tessera_ui::toolkit::reference::reference_trees;
use tessera_ui_test_support::conformance::{
    PeerFacts, PeerInventory, assert_peers_conform, peer_violations,
};

use tessera_ui_test_support::test_support::TestTable as Table;

/// A profile whose role names the kind alone, except that `role_at` adds the parent.
struct Contextual;

impl Profile for Contextual {
    fn accent_uptake(_: tessera_ui::accent::AccentPart) -> tessera_ui::accent::AccentUptake {
        tessera_ui::accent::AccentUptake::SystemAccent
    }
    type Role = String;
    const FEW_OPTIONS: usize = 3;
    fn role(kind: NodeKind) -> String {
        format!("{kind:?}")
    }
    fn role_at(site: &RoleSite) -> String {
        format!("{:?} in {:?}", site.kind, site.parent)
    }
    fn sidebar_role() -> String {
        Self::role(NodeKind::Sidebar)
    }
}

const VIEWPORT: Viewport = Viewport {
    size: Size {
        width: 800,
        height: 600,
    },
    compact: false,
};

fn measure(_: &TreeNode, width: u32) -> Size {
    Size {
        width: width.min(120),
        height: 20,
    }
}

struct Inventory(HashMap<NodeId, PeerFacts<String>>);

impl PeerInventory for Inventory {
    type Role = String;
    fn peer(&self, id: &NodeId) -> Option<PeerFacts<String>> {
        self.0.get(id).cloned()
    }
    fn viewport(&self) -> Viewport {
        VIEWPORT
    }
    fn drawn(&self) -> &DrawnValues {
        &DrawnValues::DEFAULT
    }
    fn measure(&self, node: &TreeNode, width: u32) -> Size {
        measure(node, width)
    }
    fn tolerance(&self) -> u32 {
        1
    }
    fn localizer(&self) -> Localizer {
        Localizer::with_locale("en")
    }
}

/// What a library that follows `role_at` reports for `tree`, or the plain `role` of the kind.
fn inventory(tree: &Tree, contextual: bool) -> Inventory {
    let localizer = Localizer::with_locale("en");
    let parents: HashMap<NodeId, NodeKind> = tree
        .nodes()
        .flat_map(|node| {
            node.children
                .iter()
                .map(move |child| (child.id.clone(), node.kind))
        })
        .collect();
    let frames = solve(
        tree,
        &Table,
        VIEWPORT,
        Direction::Ltr,
        &DrawnValues::DEFAULT,
        measure,
    );
    Inventory(
        frames
            .into_iter()
            .map(|frame| {
                let node = tree.get(&frame.id).expect("a frame has a node");
                let name = node.accessible_name.as_ref().or(node.text.as_ref());
                let role = if contextual {
                    Contextual::role_at(&RoleSite::of_tree(node, parents.get(&node.id).copied()))
                } else {
                    Contextual::role(node.kind)
                };
                let facts = PeerFacts {
                    role,
                    accessible_name: name.map(|n| n.resolve(&localizer)).unwrap_or_default(),
                    rect: frame.rect,
                    state: node.state.clone(),
                    selected: node.selected,
                    enabled: node.enabled,
                };
                (frame.id, facts)
            })
            .collect(),
    )
}

#[test]
fn peers_that_follow_the_role_at_the_parent_conform() {
    let tree = reference_trees().swap_remove(0);
    assert_peers_conform::<Contextual>(&tree, &Table, &inventory(&tree, true));
}

#[test]
fn peers_that_ignore_the_parent_are_reported() {
    let tree = reference_trees().swap_remove(0);
    let violations = peer_violations::<Contextual>(&tree, &Table, &inventory(&tree, false));
    assert!(
        violations
            .iter()
            .any(|line| line.contains("the profile says")),
        "{violations:?}"
    );
}
