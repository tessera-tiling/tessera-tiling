// SPDX-License-Identifier: GPL-3.0-or-later
//! The peer conformance check compares no frame and no position for a node the operating
//! system places (the tray menu, the desktop notification): the library realizes the node but
//! sets no frame for it. Its role is still compared, and a node the library places is still
//! compared for both.

use std::collections::HashMap;

use tessera_i18n::Localizer;
use tessera_ui::toolkit::component::{NodeKind, Tree, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::id::NodeId;
use tessera_ui::toolkit::layout::{Direction, Rect, Size, Viewport, solve};
use tessera_ui::toolkit::profile::{Profile, RoleSite};
use tessera_ui::toolkit::tray::notification_of;
use tessera_ui_test_support::conformance::{PeerFacts, PeerInventory, peer_violations};

/// A library that hands the tray menu and the desktop notification to the system, like the
/// real ones do.
struct Fake;

impl Profile for Fake {
    fn accent_uptake(_: tessera_ui::accent::AccentPart) -> tessera_ui::accent::AccentUptake {
        tessera_ui::accent::AccentUptake::SystemAccent
    }
    type Role = String;
    const FEW_OPTIONS: usize = 3;

    fn role(kind: NodeKind) -> String {
        format!("{kind:?}")
    }

    fn placed_by_system(site: &RoleSite) -> bool {
        matches!(
            site.kind,
            NodeKind::TrayMenu | NodeKind::MenuItem | NodeKind::Notification
        )
    }

    fn sidebar_role() -> String {
        Self::role(NodeKind::Sidebar)
    }
}

use tessera_ui_test_support::test_support::TestTable as Table;

const VIEWPORT: Viewport = Viewport {
    size: Size {
        width: 800,
        height: 600,
    },
    compact: false,
};

fn measure(_: &TreeNode, width: u32) -> Size {
    Size { width, height: 20 }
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
        0
    }

    fn localizer(&self) -> Localizer {
        Localizer::with_locale("en")
    }
}

/// The desktop notification the app announces: the card the system shows and the body under it.
fn tree() -> Tree {
    notification_of(
        "Tessera",
        tessera_ui::hud::HudNotice::told(tessera_ui::toolkit::component::Level::Info, "one"),
    )
}

/// An inventory that matches `tree` except for the peers `break_peer` changes.
fn inventory(tree: &Tree, break_peer: impl Fn(&NodeId, &mut PeerFacts<String>)) -> Inventory {
    let localizer = Localizer::with_locale("en");
    let mut peers = HashMap::new();
    for frame in solve(
        tree,
        &Table,
        VIEWPORT,
        Direction::Ltr,
        &DrawnValues::DEFAULT,
        measure,
    ) {
        let node = tree.get(&frame.id).expect("a frame has a node");
        let name = node
            .accessible_name
            .as_ref()
            .or(node.text.as_ref())
            .expect("every node of the notification names itself")
            .resolve(&localizer);
        let mut facts = PeerFacts {
            role: Fake::role(node.kind),
            accessible_name: name,
            rect: frame.rect,
            state: node.state.clone(),
            selected: node.selected,
            enabled: node.enabled,
        };
        break_peer(&frame.id, &mut facts);
        peers.insert(frame.id, facts);
    }
    Inventory(peers)
}

/// The card the system shows: the node placed by the system.
fn card(tree: &Tree) -> NodeId {
    tree.root().id.clone()
}

/// The body under it: the node the library places itself.
fn body(tree: &Tree) -> NodeId {
    tree.root().children[0].id.clone()
}

/// Off the resolver's frame by far more than any rounding.
const ELSEWHERE: Rect = Rect {
    x: 4_000,
    y: 4_000,
    width: 1,
    height: 1,
};

#[test]
fn a_frame_mismatch_on_a_node_the_system_places_is_not_a_violation() {
    let tree = tree();
    let card = card(&tree);
    let violations = peer_violations::<Fake>(
        &tree,
        &Table,
        &inventory(&tree, |id, peer| {
            if *id == card {
                peer.rect = ELSEWHERE;
            }
        }),
    );
    assert!(violations.is_empty(), "{violations:?}");
}

#[test]
fn a_frame_mismatch_on_a_node_the_library_places_is_still_a_violation() {
    let tree = tree();
    let body = body(&tree);
    let violations = peer_violations::<Fake>(
        &tree,
        &Table,
        &inventory(&tree, |id, peer| {
            if *id == body {
                peer.rect = ELSEWHERE;
            }
        }),
    );
    assert_eq!(violations.len(), 1, "{violations:?}");
    assert!(violations[0].contains("placed at"), "{violations:?}");
}

#[test]
fn a_role_mismatch_on_a_node_the_system_places_is_still_a_violation() {
    let tree = tree();
    let card = card(&tree);
    let violations = peer_violations::<Fake>(
        &tree,
        &Table,
        &inventory(&tree, |id, peer| {
            if *id == card {
                peer.role = String::from("not the profile's component");
            }
        }),
    );
    assert_eq!(violations.len(), 1, "{violations:?}");
    assert!(violations[0].contains("role is"), "{violations:?}");
}
