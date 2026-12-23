// SPDX-License-Identifier: GPL-3.0-or-later
//! The peer conformance check fails on a missing peer, a wrong role and a position outside
//! the resolver's, and passes on an inventory that matches.

use std::collections::HashMap;

use tessera_i18n::Localizer;
use tessera_ui::preferences::PreferencesWindowPolicy;
use tessera_ui::toolkit::component::{NodeKind, NodeState, NumberState, TextRef, Tree, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::id::NodeId;
use tessera_ui::toolkit::layout::{
    Direction, Rect, Resize, Size, Viewport, WindowSpec, names_itself, solve,
};
use tessera_ui::toolkit::profile::Profile;
use tessera_ui::toolkit::reference::reference_trees;
use tessera_ui_test_support::conformance::{
    PeerFacts, PeerInventory, assert_names_follow_tree, assert_peers_conform,
    assert_preferences_window_policy, assert_tolerance_ratchet, peer_violations,
};

use tessera_ui_test_support::test_support::{TestTable as Table, poisoned};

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

/// An inventory a perfect library would report for `tree`.
fn faithful(tree: &Tree) -> Inventory {
    let localizer = Localizer::with_locale("en");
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
                let facts = PeerFacts {
                    role: Fake::role(node.kind),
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

fn tree() -> Tree {
    reference_trees().swap_remove(0)
}

/// The first node with a text, which is not the root.
fn target(tree: &Tree) -> NodeId {
    tree.nodes()
        .skip(1)
        .find(|node| node.text.is_some())
        .expect("the reference tree has texts")
        .id
        .clone()
}

#[test]
fn a_faithful_inventory_conforms() {
    let tree = tree();
    assert_peers_conform::<Fake>(&tree, &Table, &faithful(&tree));
}

/// The first node of `tree` whose peer must carry its text or accessible name.
fn named(tree: &Tree) -> NodeId {
    tree.nodes()
        .find(|node| {
            node.accessible_name.is_some() || node.text.is_some() && names_itself(node.kind)
        })
        .expect("the reference tree names a node")
        .id
        .clone()
}

#[test]
fn a_library_that_reads_the_poisoned_tree_follows_its_names() {
    let poisoned = poisoned(&tree());
    assert_names_follow_tree("fake", &poisoned, &faithful(&poisoned));
}

#[test]
#[should_panic(expected = "is named")]
fn a_library_that_repeats_the_names_of_the_tree_it_knows_differs_from_the_poisoned_one() {
    let original = tree();
    assert_names_follow_tree("fake", &poisoned(&original), &faithful(&original));
}

#[test]
#[should_panic(expected = "is named")]
fn a_library_that_repeats_a_name_it_knows_differs_from_the_poisoned_tree() {
    let poisoned = poisoned(&tree());
    let mut inventory = faithful(&poisoned);
    let id = named(&poisoned);
    inventory.0.get_mut(&id).unwrap().accessible_name = "Quit".into();
    assert_names_follow_tree("fake", &poisoned, &inventory);
}

#[test]
fn a_missing_pair_fails() {
    let tree = tree();
    let mut inventory = faithful(&tree);
    let id = target(&tree);
    inventory.0.remove(&id);
    let violations = peer_violations::<Fake>(&tree, &Table, &inventory);
    assert_eq!(violations.len(), 1, "{violations:?}");
    assert!(violations[0].contains("no native peer"));
}

#[test]
fn a_wrong_role_fails() {
    let tree = tree();
    let mut inventory = faithful(&tree);
    let id = target(&tree);
    inventory.0.get_mut(&id).unwrap().role = "Nothing".into();
    let violations = peer_violations::<Fake>(&tree, &Table, &inventory);
    assert_eq!(violations.len(), 1, "{violations:?}");
    assert!(violations[0].contains("role is"));
}

#[test]
fn a_wrong_accessible_name_fails() {
    let tree = tree();
    let mut inventory = faithful(&tree);
    let id = target(&tree);
    inventory.0.get_mut(&id).unwrap().accessible_name = "other".into();
    let violations = peer_violations::<Fake>(&tree, &Table, &inventory);
    assert_eq!(violations.len(), 1, "{violations:?}");
    assert!(violations[0].contains("accessible name"));
}

#[test]
fn a_position_outside_the_tolerance_fails_and_inside_passes() {
    let tree = tree();
    let id = target(&tree);

    let mut inside = faithful(&tree);
    inside.0.get_mut(&id).unwrap().rect.x += 1;
    assert_peers_conform::<Fake>(&tree, &Table, &inside);

    let mut outside = faithful(&tree);
    outside.0.get_mut(&id).unwrap().rect.x += 2;
    let violations = peer_violations::<Fake>(&tree, &Table, &outside);
    assert_eq!(violations.len(), 1, "{violations:?}");
    assert!(violations[0].contains("placed at"));
}

/// A page with the parts every library repeats: a fold, a switch, the "Here" mark and a list
/// that says why it is empty.
fn page() -> Tree {
    let window = NodeId::root(tessera_ui::toolkit::id::Surface::Preferences).child("window");
    let text = |id: &NodeId, kind| {
        TreeNode::new(id.clone(), kind)
            .with_text(TextRef::new(tessera_i18n::ids::UI_NAV_SEARCH_LABEL))
    };
    let list = window.child("list");
    let root = TreeNode::new(window.clone(), NodeKind::Window)
        .with_child(
            text(&window.child("fold"), NodeKind::Fold).with_state(NodeState::Checked(true)),
        )
        .with_child(
            text(&window.child("follow"), NodeKind::Switch).with_state(NodeState::Checked(true)),
        )
        .with_child(
            text(&window.child("here"), NodeKind::Chip).with_state(NodeState::Checked(true)),
        )
        .with_child(
            TreeNode::new(list.clone(), NodeKind::List)
                .with_child(text(&list.child("empty"), NodeKind::Note)),
        );
    Tree::new(root).expect("a page of unique ids")
}

#[test]
fn a_provider_that_omits_a_page_part_fails_by_name() {
    let tree = page();
    assert_peers_conform::<Fake>(&tree, &Table, &faithful(&tree));
    for part in ["fold", "follow", "here", "empty"] {
        let mut inventory = faithful(&tree);
        let id = tree
            .nodes()
            .find(|node| format!("{:?}", node.id).contains(part))
            .expect("the page has the part")
            .id
            .clone();
        inventory.0.remove(&id);
        let violations = peer_violations::<Fake>(&tree, &Table, &inventory);
        assert!(
            violations.iter().any(|v| v.contains("no native peer")),
            "{part}: {violations:?}"
        );
    }
}

#[test]
fn a_fold_a_switch_or_the_here_mark_showing_the_wrong_value_fails() {
    let tree = page();
    for part in ["fold", "follow", "here"] {
        let mut inventory = faithful(&tree);
        let id = tree
            .nodes()
            .find(|node| format!("{:?}", node.id).contains(part))
            .expect("the page has the part")
            .id
            .clone();
        inventory.0.get_mut(&id).unwrap().state = NodeState::Checked(false);
        let violations = peer_violations::<Fake>(&tree, &Table, &inventory);
        assert_eq!(violations.len(), 1, "{part}: {violations:?}");
        assert!(violations[0].contains("shows"));
    }
}

fn kind_of(tree: &Tree, kind: NodeKind) -> NodeId {
    tree.nodes()
        .find(|node| node.kind == kind)
        .unwrap_or_else(|| panic!("the reference tree has a {kind:?}"))
        .id
        .clone()
}

#[test]
fn a_footer_that_only_hosts_buttons_needs_no_name_but_a_button_does() {
    let tree = tree();
    let footer = kind_of(&tree, NodeKind::Footer);
    let button = kind_of(&tree, NodeKind::Button);

    let mut inventory = faithful(&tree);
    inventory.0.get_mut(&footer).unwrap().accessible_name = String::new();
    assert_peers_conform::<Fake>(&tree, &Table, &inventory);

    inventory.0.get_mut(&button).unwrap().accessible_name = String::new();
    let violations = peer_violations::<Fake>(&tree, &Table, &inventory);
    assert_eq!(violations.len(), 1, "{violations:?}");
    assert!(violations[0].contains("accessible name"));
}

#[test]
fn a_surface_that_opens_on_demand_has_no_place_to_check_until_shown() {
    let tree = tree();
    let mut inventory = faithful(&tree);
    // The search popup, the dialog with its question and footer, the sheet and the toast: each
    // declares itself over its parent, so a library that has not opened it reports no place.
    let hidden: Vec<NodeId> = [
        NodeKind::SearchPopup,
        NodeKind::Dialog,
        NodeKind::Question,
        NodeKind::Footer,
        NodeKind::Sheet,
        NodeKind::Toast,
    ]
    .into_iter()
    .map(|kind| kind_of(&tree, kind))
    .collect();
    for id in &hidden {
        inventory.0.get_mut(id).unwrap().rect = Rect {
            x: 0,
            y: 0,
            width: 0,
            height: 0,
        };
    }
    assert_peers_conform::<Fake>(&tree, &Table, &inventory);

    // Its role is still held: only the place is skipped.
    inventory.0.get_mut(&hidden[1]).unwrap().role = "Nothing".into();
    let violations = peer_violations::<Fake>(&tree, &Table, &inventory);
    assert_eq!(violations.len(), 1, "{violations:?}");
    assert!(violations[0].contains("role is"));
}

#[test]
fn a_node_in_the_flow_still_has_its_place_checked() {
    let tree = tree();
    let id = kind_of(&tree, NodeKind::Switch);
    let mut inventory = faithful(&tree);
    inventory.0.get_mut(&id).unwrap().rect = Rect {
        x: 0,
        y: 0,
        width: 0,
        height: 0,
    };
    let violations = peer_violations::<Fake>(&tree, &Table, &inventory);
    assert_eq!(violations.len(), 1, "{violations:?}");
    assert!(violations[0].contains("placed at"));
}

/// A page with a number shown as a box alone and a number with its knob, both over `0..=50`
/// in steps of 5 at 20.
fn numbers() -> Tree {
    let window = NodeId::root(tessera_ui::toolkit::id::Surface::Preferences).child("window");
    let number = |name| {
        TreeNode::new(window.child(name), NodeKind::Number)
            .with_text(TextRef::new(tessera_i18n::ids::UI_NAV_SEARCH_LABEL))
            .with_state(NodeState::Number(NumberState {
                value: 20,
                low: 0,
                high: 50,
                step: 5,
                draft: None,
            }))
    };
    let root = TreeNode::new(window.clone(), NodeKind::Window)
        .with_child(number("box").with_box_only(true))
        .with_child(number("knob"));
    Tree::new(root).expect("a page of unique ids")
}

/// The number the peer of `name` reports in `inventory`.
fn number_of<'a>(inventory: &'a mut Inventory, tree: &Tree, name: &str) -> &'a mut NumberState {
    let id = tree
        .nodes()
        .find(|node| format!("{:?}", node.id).contains(name))
        .expect("the page has the number")
        .id
        .clone();
    let NodeState::Number(number) = &mut inventory.0.get_mut(&id).unwrap().state else {
        panic!("{name} is a number");
    };
    number
}

/// The violations when the peer of the number `name` reports its number changed by `change`,
/// from what a faithful library reports: the box-only number with step 0.
fn number_violations(name: &str, change: impl FnOnce(&mut NumberState)) -> Vec<String> {
    let tree = numbers();
    let mut inventory = faithful(&tree);
    number_of(&mut inventory, &tree, "box").step = 0;
    change(number_of(&mut inventory, &tree, name));
    peer_violations::<Fake>(&tree, &Table, &inventory)
}

#[test]
fn a_box_only_number_shows_step_zero_and_not_the_declared_step() {
    let violations = number_violations("box", |_| {});
    assert!(violations.is_empty(), "{violations:?}");
    let declared_step = number_violations("box", |number| number.step = 5);
    assert_eq!(declared_step.len(), 1, "{declared_step:?}");
    assert!(declared_step[0].contains("shows"));
}

#[test]
fn a_box_only_number_with_a_wrong_value_or_a_wrong_high_fails() {
    let wrong_value = number_violations("box", |number| number.value = 21);
    assert_eq!(wrong_value.len(), 1, "{wrong_value:?}");
    assert!(wrong_value[0].contains("shows"));
    let wrong_high = number_violations("box", |number| number.high = 60);
    assert_eq!(wrong_high.len(), 1, "{wrong_high:?}");
    assert!(wrong_high[0].contains("shows"));
}

#[test]
fn a_number_with_a_knob_and_a_wrong_step_fails() {
    let violations = number_violations("knob", |number| number.step = 0);
    assert_eq!(violations.len(), 1, "{violations:?}");
    assert!(violations[0].contains("shows"));
}

#[test]
fn a_tolerance_within_the_ceiling_of_its_library_passes() {
    let inventory = faithful(&tree());
    assert_tolerance_ratchet("tessera-ui-gtk", &inventory);
}

#[test]
#[should_panic(expected = "is past its ceiling 0")]
fn a_tolerance_past_the_ceiling_of_its_library_fails() {
    let inventory = faithful(&tree());
    assert_tolerance_ratchet("tessera-ui-qt", &inventory);
}

#[test]
#[should_panic(expected = "has no tolerance ceiling")]
fn a_library_with_no_ceiling_fails() {
    let inventory = faithful(&tree());
    assert_tolerance_ratchet("tessera-ui-unknown", &inventory);
}

#[test]
fn preferences_window_policy_conforms_across_work_areas() {
    let nominal = WindowSpec::PREFERENCES.width();
    for work_area in [
        Size {
            width: 2560,
            height: 1440,
        },
        Size {
            width: nominal,
            height: 780,
        },
        Size {
            width: 900,
            height: 700,
        },
        Size {
            width: 600,
            height: 700,
        },
    ] {
        let policy = PreferencesWindowPolicy::for_work_area(work_area);
        assert!(policy.fixed_width <= nominal);
        assert_preferences_window_policy(policy, work_area);
    }
}

#[test]
#[should_panic(expected = "preferences window must not be maximizable")]
fn preferences_window_policy_rejects_maximizable() {
    let work_area = Size {
        width: 1920,
        height: 1080,
    };
    let mut policy = PreferencesWindowPolicy::for_work_area(work_area);
    policy.maximizable = true;
    assert_preferences_window_policy(policy, work_area);
}

#[test]
#[should_panic(expected = "preferences window must not be fullscreenable")]
fn preferences_window_policy_rejects_fullscreenable() {
    let work_area = Size {
        width: 1920,
        height: 1080,
    };
    let mut policy = PreferencesWindowPolicy::for_work_area(work_area);
    policy.fullscreenable = true;
    assert_preferences_window_policy(policy, work_area);
}

#[test]
#[should_panic(expected = "preferences window must only resize vertically")]
fn preferences_window_policy_rejects_horizontal_resize() {
    let work_area = Size {
        width: 1920,
        height: 1080,
    };
    let mut policy = PreferencesWindowPolicy::for_work_area(work_area);
    policy.resize = Resize::Both;
    assert_preferences_window_policy(policy, work_area);
}

#[test]
#[should_panic(
    expected = "preferences window width must be locked to WindowSpec::fit(work_area).width"
)]
fn preferences_window_policy_rejects_expanded_width() {
    let work_area = Size {
        width: 1920,
        height: 1080,
    };
    let mut policy = PreferencesWindowPolicy::for_work_area(work_area);
    policy.fixed_width = WindowSpec::PREFERENCES.width() + 1;
    assert_preferences_window_policy(policy, work_area);
}
