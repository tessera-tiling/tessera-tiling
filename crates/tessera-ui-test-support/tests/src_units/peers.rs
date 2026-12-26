// SPDX-License-Identifier: GPL-3.0-or-later
use std::collections::{HashMap, HashSet};
use tessera_i18n::Localizer;
use tessera_ui::toolkit::component::{NodeKind, NodeState, Tree, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::id::NodeId;
use tessera_ui::toolkit::layout::{
    Direction, Rect, Size, TranslationTable, Viewport, names_itself, solve,
};
use tessera_ui::toolkit::profile::{Profile, RoleSite};
use tessera_ui::toolkit::realize::{Placement, Realizer};
use tessera_ui_test_support::conformance::{
    PeerFacts, PeerInventory, PositionOwner, SweptPage, assert_patched_equals_fresh,
    assert_peers_conform, layout_violations, peer_violations, transitions,
};
use tessera_ui_test_support::test_support::{Call, RecordingFactory};

use tessera_ui::toolkit::component::{Look, NumberState, TextRef};
use tessera_ui::toolkit::id::Surface;
use tessera_ui::toolkit::names::{ControlSize, Measure, Spacing, Text};

struct Table;

impl TranslationTable for Table {
    fn spacing(&self, _: Spacing) -> u32 {
        4
    }
    fn control_size(&self, _: ControlSize) -> u32 {
        20
    }
    fn text(&self, _: Text) -> u32 {
        10
    }
    fn metric(&self, _: Measure) -> u32 {
        10
    }

    fn rule_row_step(&self) -> u32 {
        self.metric(tessera_ui::toolkit::names::Measure::RuleRowMinHeight)
            + self.metric(tessera_ui::toolkit::names::Measure::Hairline)
    }
    fn one_control(&self, _look: tessera_ui::toolkit::component::Look) -> bool {
        false
    }
    fn row_cards(&self) -> bool {
        false
    }
    fn page_head_in_list(&self) -> bool {
        true
    }
    fn shell_frame(&self, role: tessera_ui::toolkit::layout::ShellFrame) -> u32 {
        match role {
            tessera_ui::toolkit::layout::ShellFrame::PageBlock => 22,
            tessera_ui::toolkit::layout::ShellFrame::TreeGap => {
                self.spacing(tessera_ui::toolkit::names::Spacing::Tight)
            }
            tessera_ui::toolkit::layout::ShellFrame::SelectorMargin
            | tessera_ui::toolkit::layout::ShellFrame::SelectorHeight => 0,
        }
    }
}

/// A profile whose role is the kind itself, so a wrong role is any other kind.
struct Kinds;

impl Profile for Kinds {
    fn accent_uptake(_: tessera_ui::accent::AccentPart) -> tessera_ui::accent::AccentUptake {
        tessera_ui::accent::AccentUptake::SystemAccent
    }
    type Role = NodeKind;
    const FEW_OPTIONS: usize = 3;
    fn role(kind: NodeKind) -> NodeKind {
        kind
    }
    fn sidebar_role() -> NodeKind {
        NodeKind::Sidebar
    }
}

/// What a library realized: one set of facts per node id.
struct Fake(
    HashMap<NodeId, PeerFacts<NodeKind>>,
    Option<NodeId>,
    HashSet<NodeId>,
);

impl PeerInventory for Fake {
    fn known_gap(&self, id: &NodeId) -> Option<&'static str> {
        (self.1.as_ref() == Some(id)).then_some("fixture omits the save button")
    }

    type Role = NodeKind;
    fn peer(&self, id: &NodeId) -> Option<PeerFacts<NodeKind>> {
        self.0.get(id).cloned()
    }
    fn viewport(&self) -> Viewport {
        viewport()
    }
    fn drawn(&self) -> &DrawnValues {
        &DrawnValues::DEFAULT
    }
    fn measure(&self, _: &TreeNode, _: u32) -> Size {
        measured()
    }
    fn tolerance(&self) -> u32 {
        1
    }
    fn position_owner(&self, id: &NodeId) -> PositionOwner {
        if self.2.contains(id) {
            PositionOwner::NativeLayout
        } else {
            PositionOwner::Resolver
        }
    }
    fn localizer(&self) -> Localizer {
        Localizer::with_locale("en")
    }
}

const fn viewport() -> Viewport {
    Viewport {
        size: Size {
            width: 300,
            height: 300,
        },
        compact: false,
    }
}

const fn measured() -> Size {
    Size {
        width: 20,
        height: 20,
    }
}

fn root() -> NodeId {
    NodeId::root(Surface::Preferences)
}

/// A group holding a named button, a switch that is on, and a choice with option 1 chosen.
fn tree() -> Tree {
    let mut choice = TreeNode::new(root().child("pick"), NodeKind::Choice);
    choice.selected = Some(1);
    let button =
        TreeNode::new(root().child("save"), NodeKind::Button).with_text(TextRef::verbatim("Save"));
    let switch = TreeNode::new(root().child("dark"), NodeKind::Switch)
        .with_text(TextRef::verbatim("Dark"))
        .with_state(NodeState::Checked(true));
    Tree::new(TreeNode::new(root(), NodeKind::Group).with_children([button, switch, choice]))
        .expect("tree of unique ids")
}

/// The inventory a library would give if it realized `tree` exactly as the resolver and the
/// tree say: the resolver's frame, the profile's role, the declared name and values.
fn conforming(tree: &Tree) -> Fake {
    conforming_with(tree, &Table)
}

/// [`conforming`], with the frames `table` solves.
fn conforming_with(tree: &Tree, table: &impl TranslationTable) -> Fake {
    let localizer = Localizer::with_locale("en");
    let frames = solve(
        tree,
        table,
        viewport(),
        Direction::Ltr,
        &DrawnValues::DEFAULT,
        |_, _| measured(),
    );
    let parents: HashMap<&NodeId, NodeKind> = tree
        .nodes()
        .flat_map(|node| node.children.iter().map(move |c| (&c.id, node.kind)))
        .collect();
    Fake(
        frames
            .into_iter()
            .map(|frame| {
                let node = tree.get(&frame.id).expect("a frame is for a node");
                let site = RoleSite::of_tree(node, parents.get(&node.id).copied());
                let name = node
                    .accessible_name
                    .as_ref()
                    .or(node.text.as_ref().filter(|_| names_itself(node.kind)))
                    .map(|name| name.resolve(&localizer))
                    .unwrap_or_default();
                let facts = PeerFacts {
                    role: Kinds::role_at(&site),
                    accessible_name: name,
                    rect: frame.rect,
                    state: node.state.clone(),
                    selected: node.selected,
                    enabled: node.enabled,
                };
                (frame.id, facts)
            })
            .collect(),
        None,
        HashSet::new(),
    )
}

fn violations(tree: &Tree, inventory: &Fake) -> Vec<String> {
    peer_violations::<Kinds>(tree, &Table, inventory)
}

/// The one violation `change` to the peer of `name` causes, which must mention `needle`.
fn only_violation(name: &'static str, change: impl FnOnce(&mut PeerFacts<NodeKind>), needle: &str) {
    let tree = tree();
    let mut inventory = conforming(&tree);
    change(inventory.0.get_mut(&root().child(name)).expect("peer"));
    let found = violations(&tree, &inventory);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].contains(needle), "{found:?}");
    assert!(found[0].contains(name), "{found:?}");
}
#[test]
fn a_native_layout_owned_peer_is_not_checked_against_solver_geometry() {
    let tree = tree();
    let mut inventory = conforming(&tree);
    let id = root().child("save");
    inventory.0.get_mut(&id).expect("save peer").rect.x = 10_000;
    inventory.2.insert(id.clone());
    assert!(violations(&tree, &inventory).is_empty());
    assert!(layout_violations::<Kinds>(&tree, &Table, &inventory).is_empty());
    inventory.2.remove(&id);
    assert_eq!(violations(&tree, &inventory).len(), 1);
    assert!(!layout_violations::<Kinds>(&tree, &Table, &inventory).is_empty());
}

#[test]
fn a_tree_realized_as_the_resolver_says_conforms() {
    let tree = tree();
    let inventory = conforming(&tree);
    assert!(violations(&tree, &inventory).is_empty());
    assert_peers_conform::<Kinds>(&tree, &Table, &inventory);
}

#[test]
fn a_missing_peer_is_reported() {
    let tree = tree();
    let mut inventory = conforming(&tree);
    inventory.0.remove(&root().child("save"));
    let found = violations(&tree, &inventory);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(
        found[0].contains("no native peer") && found[0].contains("save"),
        "{found:?}"
    );
}

#[test]
fn a_wrong_role_is_reported() {
    only_violation("save", |peer| peer.role = NodeKind::Switch, "role is");
}

#[test]
fn a_frame_outside_the_tolerance_is_reported_and_one_pixel_is_not() {
    only_violation("save", |peer| peer.rect.x += 2, "placed at");
    let tree = tree();
    let mut inventory = conforming(&tree);
    let peer = inventory.0.get_mut(&root().child("save")).expect("peer");
    peer.rect.x += 1;
    peer.rect.height -= 1;
    assert!(violations(&tree, &inventory).is_empty());
}

#[test]
fn a_missing_checked_state_is_reported() {
    only_violation("dark", |peer| peer.state = NodeState::None, "shows");
    only_violation(
        "dark",
        |peer| peer.state = NodeState::Checked(false),
        "shows",
    );
}

#[test]
fn a_missing_selected_option_is_reported() {
    only_violation("pick", |peer| peer.selected = None, "chosen option");
}

#[test]
fn an_empty_accessible_name_is_reported_where_the_tree_has_one() {
    only_violation(
        "save",
        |peer| peer.accessible_name = String::new(),
        "accessible name",
    );
}

#[test]
fn a_disabled_peer_is_reported() {
    only_violation("save", |peer| peer.enabled = false, "enabled is");
}

/// A tree with one box-only number of `0..=100` that holds `value` and `draft`.
fn box_only(value: u32, draft: Option<&str>) -> Tree {
    let number = TreeNode::new(root().child("size"), NodeKind::Number)
        .with_box_only(true)
        .with_state(NodeState::Number(shown(value, draft)));
    Tree::new(TreeNode::new(root(), NodeKind::Group).with_child(number))
        .expect("tree of unique ids")
}

/// What a box of `0..=100` with no step reports: `value` and `draft`.
fn shown(value: u32, draft: Option<&str>) -> NumberState {
    NumberState {
        value,
        low: 0,
        high: 100,
        step: 0,
        draft: draft.map(str::to_owned),
    }
}

/// How many violations a box that reports `peer` gives against `tree`.
fn box_violations(tree: &Tree, peer: NumberState) -> usize {
    let mut inventory = conforming(tree);
    inventory
        .0
        .get_mut(&root().child("size"))
        .expect("peer")
        .state = NodeState::Number(peer);
    violations(tree, &inventory).len()
}

#[test]
fn a_box_only_number_shows_its_draft_in_place_of_the_value() {
    // A text that is no number, and a number past the range.
    for draft in ["abc", "500"] {
        let tree = box_only(40, Some(draft));
        // Beside a draft the box shows no value, so any value conforms.
        assert_eq!(box_violations(&tree, shown(0, Some(draft))), 0, "{draft}");
        assert_eq!(box_violations(&tree, shown(40, Some(draft))), 0, "{draft}");
        assert_eq!(box_violations(&tree, shown(40, None)), 1, "{draft}");
        assert_eq!(box_violations(&tree, shown(0, Some("other"))), 1, "{draft}");
    }
    let tree = box_only(40, None);
    assert_eq!(box_violations(&tree, shown(40, None)), 0);
    assert_eq!(box_violations(&tree, shown(41, None)), 1);
    assert_eq!(box_violations(&tree, shown(0, Some("abc"))), 1);
    // A box shows no step.
    let stepped = NumberState {
        step: 1,
        ..shown(40, None)
    };
    assert_eq!(box_violations(&tree, stepped), 1);
}

/// A table that realizes a segmented group as one control.
struct Segmented;

impl TranslationTable for Segmented {
    fn spacing(&self, name: Spacing) -> u32 {
        Table.spacing(name)
    }
    fn control_size(&self, name: ControlSize) -> u32 {
        Table.control_size(name)
    }
    fn text(&self, name: Text) -> u32 {
        Table.text(name)
    }
    fn metric(&self, name: Measure) -> u32 {
        Table.metric(name)
    }
    fn one_control(&self, look: Look) -> bool {
        look == Look::Segmented
    }

    fn rule_row_step(&self) -> u32 {
        self.metric(tessera_ui::toolkit::names::Measure::RuleRowMinHeight)
            + self.metric(tessera_ui::toolkit::names::Measure::Hairline)
    }
    fn row_cards(&self) -> bool {
        false
    }
    fn page_head_in_list(&self) -> bool {
        true
    }
    fn shell_frame(&self, role: tessera_ui::toolkit::layout::ShellFrame) -> u32 {
        match role {
            tessera_ui::toolkit::layout::ShellFrame::PageBlock => 22,
            tessera_ui::toolkit::layout::ShellFrame::TreeGap => {
                self.spacing(tessera_ui::toolkit::names::Spacing::Tight)
            }
            tessera_ui::toolkit::layout::ShellFrame::SelectorMargin
            | tessera_ui::toolkit::layout::ShellFrame::SelectorHeight => 0,
        }
    }
}

/// A segmented group of two chips, the second on.
fn segments() -> Tree {
    let filters = root().child("filters");
    let chip = |key: &'static str, on: bool| {
        TreeNode::new(filters.keyed("chip", key), NodeKind::Chip)
            .with_text(TextRef::verbatim(key))
            .with_state(NodeState::Checked(on))
    };
    let group = TreeNode::new(filters.clone(), NodeKind::Group)
        .with_look(Look::Segmented)
        .with_children([chip("all", false), chip("conflicts", true)]);
    Tree::new(TreeNode::new(root(), NodeKind::Group).with_child(group)).expect("tree of unique ids")
}

/// The inventory of a library that realizes the segmented group as one control: the
/// resolver's frames, and a chip peer with its role, name and state but no place.
fn one_control(tree: &Tree) -> Fake {
    let mut inventory = conforming_with(tree, &Segmented);
    let localizer = Localizer::with_locale("en");
    for chip in &tree
        .get(&root().child("filters"))
        .expect("filters")
        .children
    {
        let facts = PeerFacts {
            role: NodeKind::Chip,
            accessible_name: chip
                .text
                .as_ref()
                .map(|text| text.resolve(&localizer))
                .unwrap_or_default(),
            // A segment is no view of its own: it sits nowhere.
            rect: Rect {
                x: 0,
                y: 0,
                width: 0,
                height: 0,
            },
            state: chip.state.clone(),
            selected: None,
            enabled: true,
        };
        inventory.0.insert(chip.id.clone(), facts);
    }
    inventory
}

#[test]
fn the_parts_of_one_control_are_checked_but_not_placed() {
    let tree = segments();
    let frames = solve(
        &tree,
        &Segmented,
        viewport(),
        Direction::Ltr,
        &DrawnValues::DEFAULT,
        |_, _| measured(),
    );
    let filters = root().child("filters");
    assert!(
        frames.iter().any(|frame| frame.id == filters)
            && frames.iter().all(|frame| !frame.id.is_child_of(&filters)),
        "the group has a frame, a segment none: {frames:?}"
    );
    let mut inventory = one_control(&tree);
    assert_eq!(
        peer_violations::<Kinds>(&tree, &Segmented, &inventory),
        Vec::<String>::new()
    );

    let on = filters.keyed("chip", "conflicts");
    inventory.0.get_mut(&on).expect("chip").state = NodeState::Checked(false);
    let found = peer_violations::<Kinds>(&tree, &Segmented, &inventory);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(
        found[0].contains("shows") && found[0].contains("conflicts"),
        "{found:?}"
    );

    inventory.0.remove(&on);
    let found = peer_violations::<Kinds>(&tree, &Segmented, &inventory);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].contains("no native peer"), "{found:?}");
}

/// A library built on the realizer whose peers show what the recording log says they were
/// given; `update` writes the state only when `update_writes_state`.
fn logged(calls: &[Call], update_writes_state: bool) -> Fake {
    let mut peers = HashMap::new();
    for call in calls {
        match call {
            Call::Create {
                id,
                kind,
                text,
                selected,
                state,
                ..
            } => {
                let facts = PeerFacts {
                    role: *kind,
                    accessible_name: text.clone().unwrap_or_default(),
                    rect: Rect {
                        x: 0,
                        y: 0,
                        width: 0,
                        height: 0,
                    },
                    state: state.clone(),
                    selected: *selected,
                    enabled: true,
                };
                peers.insert(id.clone(), facts);
            }
            Call::Update {
                id,
                text,
                selected,
                state,
                ..
            } => {
                let facts = peers.get_mut(id).expect("an updated peer was created");
                facts.accessible_name = text.clone().unwrap_or_default();
                facts.selected = *selected;
                if update_writes_state {
                    facts.state = state.clone();
                }
            }
            Call::Move { .. } => {}
            Call::Remove { id, .. } => {
                peers.remove(id);
            }
        }
    }
    Fake(peers, None, HashSet::new())
}

/// The calls a realizer makes for `pages`, realized in order in one window at their frames.
fn realized(pages: &[&SweptPage]) -> Vec<Call> {
    let localizer = Localizer::with_locale("en");
    let mut realizer = Realizer::new(RecordingFactory::default());
    for page in pages {
        let frames = solve(
            &page.tree,
            &Table,
            page.viewport,
            Direction::Ltr,
            &DrawnValues::DEFAULT,
            |_, limit| Size {
                width: limit,
                height: 20,
            },
        );
        realizer
            .realize(
                &page.tree,
                &DrawnValues::DEFAULT,
                &localizer,
                Placement::Frames(&frames),
            )
            .expect("a swept page realizes");
    }
    realizer.factory().calls()
}

#[test]
fn the_transitions_make_the_realizer_create_update_move_and_remove() {
    let mut kinds = HashSet::new();
    for transition in transitions::<Kinds>() {
        for (from, to) in [
            (&transition.before, &transition.after),
            (&transition.after, &transition.before),
        ] {
            let first = realized(&[from]).len();
            let patched = realized(&[from, to]);
            let patches = &patched[first..];
            assert!(
                !patches.is_empty(),
                "{} changes no peer: the pages are the same",
                transition.name
            );
            kinds.extend(patches.iter().map(|call| match call {
                Call::Create { .. } => "create",
                Call::Update { .. } => "update",
                Call::Move { .. } => "move",
                Call::Remove { .. } => "remove",
            }));
        }
    }
    assert_eq!(
        kinds,
        HashSet::from(["create", "update", "move", "remove"]),
        "the transitions reach every kind of patch"
    );
}

#[test]
fn a_library_whose_update_writes_every_value_patches_as_it_builds() {
    assert_patched_equals_fresh(&transitions::<Kinds>(), |pages| {
        logged(&realized(pages), true)
    });
}

#[test]
fn a_library_whose_update_skips_the_state_is_caught_at_the_node() {
    let caught = std::panic::catch_unwind(|| {
        assert_patched_equals_fresh(&transitions::<Kinds>(), |pages| {
            logged(&realized(pages), false)
        });
    })
    .expect_err("an update that skips the state differs from a fresh build");
    let message = caught.downcast_ref::<String>().expect("the check says why");
    assert!(message.contains("a choice hides rows"), "{message}");
    assert!(message.contains("patched state"), "{message}");
    assert!(message.contains("notification-style"), "{message}");
}

/// A table of one titled row of twelve cells, each led by a name only the compact form shows,
/// under a head only the wide form shows. Twelve cells of the measured width do not fit the
/// viewport side by side.
fn crowded_table() -> Tree {
    use tessera_ui::toolkit::layout::{Columns, Compact};
    let table = root().child("table");
    let mut head = TreeNode::new(table.child("head"), NodeKind::ListRow).with_child(TreeNode::new(
        table.child("head").child("name"),
        NodeKind::Info,
    ));
    head.layout.compact = Compact::Hide;
    let row_id = table.child("row");
    let mut row = TreeNode::new(row_id.clone(), NodeKind::ListRow)
        .with_text(TextRef::verbatim("Row"))
        .with_children((0..12).map(|cell| {
            let cell = row_id.keyed("cell", cell.to_string());
            let mut name = TreeNode::new(cell.child("name"), NodeKind::Info)
                .with_text(TextRef::verbatim("Name"));
            name.layout.compact = Compact::Only;
            TreeNode::new(cell.clone(), NodeKind::Group)
                .with_children([name, TreeNode::new(cell.child("pick"), NodeKind::Choice)])
        }));
    row.layout.columns = Some(Columns {
        least: 10,
        title: 10,
        part: 10,
    });
    Tree::new(
        TreeNode::new(root(), NodeKind::Group)
            .with_child(TreeNode::new(table, NodeKind::Table).with_children([head, row])),
    )
    .expect("tree of unique ids")
}

/// The core answers that a table whose cells do not fit takes the compact form: a library
/// that ignores the answer and keeps the head and the cells without their names breaks the
/// conformance, one that obeys keeps it.
#[test]
fn a_library_that_keeps_a_crowded_table_wide_is_reported() {
    let tree = crowded_table();
    let obeys = conforming(&tree);
    let head = root().child("table").child("head");
    let names: Vec<NodeId> = tree
        .nodes()
        .filter(|node| node.id.to_string().ends_with("/name") && !node.id.is_under(&head))
        .map(|node| node.id.clone())
        .collect();
    assert_eq!(names.len(), 12);
    assert!(obeys.peer(&head).is_none(), "the compact form has no head");
    assert!(names.iter().all(|name| obeys.peer(name).is_some()));
    assert_eq!(violations(&tree, &obeys), Vec::<String>::new());

    let mut ignores = conforming(&tree);
    for name in &names {
        ignores.0.remove(name);
    }
    let found = violations(&tree, &ignores);
    assert_eq!(found.len(), names.len(), "{found:?}");
    assert!(
        found.iter().all(|line| line.contains("no native peer")),
        "{found:?}"
    );
}

#[test]
fn a_listed_gap_must_go_when_the_item_is_drawn() {
    let tree = tree();
    let mut inventory = conforming(&tree);
    let id = root().child("save");
    inventory.1 = Some(id.clone());
    assert!(
        violations(&tree, &inventory)
            .iter()
            .any(|line| line.contains("listed gap is drawn"))
    );
    inventory.0.remove(&id);
    assert!(violations(&tree, &inventory).is_empty());
}
