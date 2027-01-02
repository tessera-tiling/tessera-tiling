// SPDX-License-Identifier: GPL-3.0-or-later
use std::collections::HashMap;

use rstest::rstest;
use tessera_i18n::Localizer;
use tessera_ui::Platform;
use tessera_ui::preferences::navigation::{SECTIONS, SectionId};
use tessera_ui::toolkit::component::{Look, NodeKind, NodeState, Role, TextRef, Tree, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::layout::{
    Direction, Rect, SharedExtent, Size, TranslationTable, Viewport, solve,
};
use tessera_ui::toolkit::names::{ColorScheme, ControlSize, Measure, Spacing, Text};
use tessera_ui::toolkit::profile::Profile;
use tessera_ui_test_support::assert_eq;
use tessera_ui_test_support::conformance::{
    LayoutInvariant, PeerFacts, PeerInventory, SWEPT_SCHEMES, SWEPT_WIDTHS, SessionState,
    SweptPage, assert_layout_invariants, layout_violations, node_dump, order_violations, sweep,
};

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

/// The frames a library realized, by node id.
struct Fake {
    rects: HashMap<NodeId, Rect>,
    direction: Direction,
    /// Pairs (outer, inner) whose inner node the library realized inside the outer's peer.
    nested: Vec<(NodeId, NodeId)>,
}

impl PeerInventory for Fake {
    type Role = NodeKind;
    fn peer(&self, id: &NodeId) -> Option<PeerFacts<NodeKind>> {
        Some(PeerFacts {
            role: NodeKind::Group,
            accessible_name: String::new(),
            rect: *self.rects.get(id)?,
            state: NodeState::None,
            selected: None,
            enabled: true,
        })
    }
    fn viewport(&self) -> Viewport {
        VIEWPORT
    }
    fn direction(&self) -> Direction {
        self.direction
    }
    fn drawn(&self) -> &DrawnValues {
        &DrawnValues::DEFAULT
    }
    fn measure(&self, node: &TreeNode, _: u32) -> Size {
        measured(node)
    }
    fn tolerance(&self) -> u32 {
        1
    }
    fn nests(&self, outer: &NodeId, inner: &NodeId) -> bool {
        self.nested.contains(&(outer.clone(), inner.clone()))
    }
    fn localizer(&self) -> Localizer {
        Localizer::with_locale("en")
    }
}

const VIEWPORT: Viewport = Viewport {
    size: Size {
        width: 300,
        height: 300,
    },
    compact: false,
};

const MEASURED: Size = Size {
    width: 20,
    height: 20,
};

fn measured(node: &TreeNode) -> Size {
    if node.id == id(&["shortcuts", "long", "change"]) {
        Size {
            height: 2 * MEASURED.height,
            ..MEASURED
        }
    } else {
        MEASURED
    }
}

fn id(path: &[&'static str]) -> NodeId {
    path.iter()
        .fold(NodeId::root(Surface::Preferences), |id, name| {
            id.child(name)
        })
}

/// A page with a button, two previews side by side, a list of two rows built alike, whose
/// switches share their height, and a status card with a title and a status line.
fn tree() -> Tree {
    let save = TreeNode::new(id(&["save"]), NodeKind::Button).with_text(TextRef::verbatim("Save"));
    let gallery = TreeNode::new(id(&["gallery"]), NodeKind::ListRow).with_children([
        TreeNode::new(id(&["gallery", "first"]), NodeKind::Preview),
        TreeNode::new(id(&["gallery", "second"]), NodeKind::Preview),
    ]);
    let row = |name: &'static str| {
        TreeNode::new(id(&["list", name]), NodeKind::ListRow)
            .with_text(TextRef::verbatim(name))
            .with_child({
                let mut switch = TreeNode::new(id(&["list", name, "on"]), NodeKind::Switch);
                switch.layout.shared_extent = Some(SharedExtent::Height);
                switch
            })
    };
    let list = TreeNode::new(id(&["list"]), NodeKind::List).with_children([row("a"), row("b")]);
    let mut status = TreeNode::new(id(&["status"]), NodeKind::Card)
        .with_look(Look::StatusBanner)
        .with_children([
            TreeNode::new(id(&["status", "title"]), NodeKind::Info)
                .with_text(TextRef::verbatim("Shortcuts")),
            TreeNode::new(id(&["status", "line"]), NodeKind::Note)
                .with_text(TextRef::verbatim("Working")),
        ]);
    status.layout.gap = Some(Spacing::Tight);
    Tree::new(
        TreeNode::new(NodeId::root(Surface::Preferences), NodeKind::Page)
            .with_children([save, gallery, list, status]),
    )
    .expect("tree of unique ids")
}

/// The inventory of a library that realizes `tree` as the resolver lays it out.
fn realized(tree: &Tree, direction: Direction) -> Fake {
    let rects = solve(
        tree,
        &Table,
        VIEWPORT,
        direction,
        &DrawnValues::DEFAULT,
        |node, _| measured(node),
    )
    .into_iter()
    .map(|frame| (frame.id, frame.rect))
    .collect();
    Fake {
        rects,
        direction,
        nested: Vec::new(),
    }
}

/// The invariants `inventory` breaks, each once.
fn broken(tree: &Tree, inventory: &Fake) -> Vec<LayoutInvariant> {
    let mut broken: Vec<_> = layout_violations::<Kinds>(tree, &Table, inventory)
        .into_iter()
        .map(|violation| violation.invariant)
        .collect();
    broken.dedup();
    broken
}

#[rstest]
#[case::ltr(Direction::Ltr)]
#[case::rtl(Direction::Rtl)]
fn the_resolver_layout_keeps_every_invariant(#[case] direction: Direction) {
    let tree = tree();
    let inventory = realized(&tree, direction);
    assert_eq!(broken(&tree, &inventory), Vec::new());
    assert_layout_invariants::<Kinds>(&tree, &Table, &inventory);
}

#[rstest]
#[case::follows_core(0, vec![])]
#[case::adds_height(5, vec![LayoutInvariant::UniformList])]
fn uniform_list_accounts_for_core_row_height(
    #[case] extra_height: u32,
    #[case] expected: Vec<LayoutInvariant>,
) {
    let row = |key, title| {
        let row_id = id(&["shortcuts", key]);
        let control = TreeNode::new(row_id.child("change"), NodeKind::Button);
        TreeNode::new(row_id, NodeKind::ListRow)
            .with_text(TextRef::verbatim(title))
            .with_child(control)
    };
    let list = TreeNode::new(id(&["shortcuts"]), NodeKind::List).with_children([
        row("short", "Cycle layout"),
        row("long", "Enable or disable window organization"),
    ]);
    let tree = Tree::new(
        TreeNode::new(NodeId::root(Surface::Preferences), NodeKind::Page).with_child(list),
    )
    .expect("tree of unique ids");
    let mut inventory = realized(&tree, Direction::Ltr);
    let short = inventory.rects[&id(&["shortcuts", "short"])].height;
    let long = inventory
        .rects
        .get_mut(&id(&["shortcuts", "long"]))
        .expect("long row");
    assert!(long.height > short);
    long.height += extra_height;
    inventory
        .rects
        .get_mut(&id(&["shortcuts"]))
        .expect("list")
        .height += extra_height;
    inventory
        .rects
        .get_mut(&tree.root().id)
        .expect("page")
        .height += extra_height;
    assert_eq!(broken(&tree, &inventory), expected);
}

/// Moves the second preview onto the first.
fn overlapping(rects: &mut HashMap<NodeId, Rect>) {
    let first = rects[&id(&["gallery", "first"])];
    rects.insert(id(&["gallery", "second"]), first);
}

/// Widens the button past the right of its page and the window.
fn spilling(rects: &mut HashMap<NodeId, Rect>) {
    rects.get_mut(&id(&["save"])).expect("save").width += VIEWPORT.size.width;
}

/// Narrows the button under the one line of its label.
fn truncating(rects: &mut HashMap<NodeId, Rect>) {
    rects.get_mut(&id(&["save"])).expect("save").width = MEASURED.width - 5;
}

/// Shortens the second preview.
fn unequal(rects: &mut HashMap<NodeId, Rect>) {
    rects
        .get_mut(&id(&["gallery", "second"]))
        .expect("second")
        .height -= 5;
}

/// Ends the switch of the second row short of the switch of the first.
fn misaligned(rects: &mut HashMap<NodeId, Rect>) {
    rects
        .get_mut(&id(&["list", "b", "on"]))
        .expect("b-on")
        .width -= 3;
}

/// Flattens the switches of both rows alike under the minimum target, keeping their edges.
fn undersized(rects: &mut HashMap<NodeId, Rect>) {
    for name in ["a", "b"] {
        rects
            .get_mut(&id(&["list", name, "on"]))
            .expect(name)
            .height = 5;
    }
}

/// Narrows both previews alike under the width they hold.
fn squeezed(rects: &mut HashMap<NodeId, Rect>) {
    for name in ["first", "second"] {
        rects.get_mut(&id(&["gallery", name])).expect(name).width -= 5;
    }
}

/// Shortens the switch of the second row, keeping it a target.
fn unshared(rects: &mut HashMap<NodeId, Rect>) {
    rects
        .get_mut(&id(&["list", "b", "on"]))
        .expect("b-on")
        .height -= 3;
}

/// Lowers the status line of the status card inside the card.
fn loosened(rects: &mut HashMap<NodeId, Rect>) {
    rects.get_mut(&id(&["status", "line"])).expect("line").y += 3;
}

#[rstest]
#[case::overlap(overlapping as fn(&mut HashMap<NodeId, Rect>), LayoutInvariant::Overlap)]
#[case::containment(spilling, LayoutInvariant::Containment)]
#[case::truncation(truncating, LayoutInvariant::Truncation)]
#[case::uniform_list(unequal, LayoutInvariant::UniformList)]
#[case::column_alignment(misaligned, LayoutInvariant::ColumnAlignment)]
#[case::minimum_target(undersized, LayoutInvariant::MinimumTarget)]
#[case::held_size(squeezed, LayoutInvariant::HeldSize)]
#[case::shared_extent(unshared, LayoutInvariant::SharedExtent)]
#[case::status_card(loosened, LayoutInvariant::StatusCard)]
fn a_seeded_regression_breaks_only_its_invariant(
    #[case] seed: fn(&mut HashMap<NodeId, Rect>),
    #[case] invariant: LayoutInvariant,
) {
    let tree = tree();
    let mut inventory = realized(&tree, Direction::Ltr);
    seed(&mut inventory.rects);
    assert_eq!(broken(&tree, &inventory), vec![invariant]);
}

/// A chip that only states a fact is read as a label, not pressed, so it is no target however
/// small it is drawn.
#[test]
fn a_label_chip_is_no_target() {
    let mut tag = TreeNode::new(id(&["list", "a", "tag"]), NodeKind::Chip);
    tag.role = Role::Label;
    let mut tree = tree();
    tree = Tree::new({
        let mut root = tree.root().clone();
        root.children[2].children[0].children.push(tag);
        root
    })
    .expect("tree of unique ids");
    let mut inventory = realized(&tree, Direction::Ltr);
    inventory
        .rects
        .get_mut(&id(&["list", "a", "tag"]))
        .expect("the tag")
        .height = 5;
    assert!(!broken(&tree, &inventory).contains(&LayoutInvariant::MinimumTarget));
}

/// The parts of a titled row trail its title at the row's end: a narrower part starts further
/// along and still keeps the column, which their ends hold.
#[test]
fn a_narrower_part_trailing_its_title_keeps_the_column() {
    let tree = tree();
    let mut inventory = realized(&tree, Direction::Ltr);
    let switch = inventory
        .rects
        .get_mut(&id(&["list", "b", "on"]))
        .expect("b-on");
    switch.x += 3;
    switch.width -= 3;
    assert_eq!(broken(&tree, &inventory), Vec::new());
}

/// A sibling the library realized inside the peer of the one before it (a unit on the line
/// of its number) is composed with it: their frames overlap and keep no order by construction.
#[test]
fn a_sibling_nested_in_the_peer_before_it_is_composed_with_it() {
    let tree = tree();
    let mut inventory = realized(&tree, Direction::Ltr);
    overlapping(&mut inventory.rects);
    inventory
        .nested
        .push((id(&["gallery", "first"]), id(&["gallery", "second"])));
    assert_eq!(broken(&tree, &inventory), Vec::new());
    assert_eq!(order_violations(&tree, &inventory), Vec::<String>::new());
}

#[test]
#[should_panic(expected = "Overlap")]
fn the_assertion_names_the_broken_invariant() {
    let tree = tree();
    let mut inventory = realized(&tree, Direction::Ltr);
    overlapping(&mut inventory.rects);
    assert_layout_invariants::<Kinds>(&tree, &Table, &inventory);
}

#[test]
fn the_sweep_covers_every_page_in_its_states_at_both_widths_in_both_schemes() {
    let swept: Vec<_> = sweep::<Kinds>(Platform::Linux)
        .map(|page| {
            (
                page.section,
                page.state,
                page.viewport.size.width,
                page.scheme,
            )
        })
        .collect();
    let expected: Vec<_> = SECTIONS
        .iter()
        .flat_map(|section| {
            SessionState::of(section.id).iter().flat_map(move |state| {
                SWEPT_WIDTHS.into_iter().flat_map(move |width| {
                    SWEPT_SCHEMES
                        .into_iter()
                        .map(move |scheme| (section.id, *state, width, scheme))
                })
            })
        })
        .collect();
    assert_eq!(swept, expected);
}

#[test]
fn the_swept_layouts_page_offers_the_layout_suggestions_at_both_widths() {
    let offered: Vec<_> = sweep::<Kinds>(Platform::Linux)
        .filter(|page| page.section == SectionId::Layouts && page.state == SessionState::Fresh)
        .map(|page| {
            let rows = page
                .tree
                .node_of_anchor("layouts.suggestion")
                .map_or(0, |group| group.children.len());
            (page.viewport.size.width, rows)
        })
        .collect();
    assert_eq!(offered, vec![(430, 2), (430, 2), (1120, 2), (1120, 2)]);
}

#[test]
fn the_narrow_width_takes_the_compact_form_and_the_wide_does_not() {
    let compact: Vec<_> = sweep::<Kinds>(Platform::Linux)
        .take(SWEPT_WIDTHS.len() * SWEPT_SCHEMES.len())
        .map(|page| (page.viewport.size.width, page.viewport.compact))
        .collect();
    assert_eq!(
        compact,
        vec![(430, true), (430, true), (1120, false), (1120, false)]
    );
}

#[rstest]
#[case::ltr(Direction::Ltr)]
#[case::rtl(Direction::Rtl)]
fn siblings_realized_in_order_keep_the_reading_order(#[case] direction: Direction) {
    let tree = tree();
    assert_eq!(
        order_violations(&tree, &realized(&tree, direction)),
        Vec::<String>::new()
    );
}

#[test]
fn siblings_realized_out_of_order_break_the_reading_order() {
    let tree = tree();
    let mut inventory = realized(&tree, Direction::Ltr);
    let (first, second) = (
        inventory.rects[&id(&["gallery", "first"])],
        inventory.rects[&id(&["gallery", "second"])],
    );
    inventory.rects.insert(id(&["gallery", "first"]), second);
    inventory.rects.insert(id(&["gallery", "second"]), first);
    let found = order_violations(&tree, &inventory);
    assert_eq!(found.len(), 1, "{found:?}");
}

#[test]
fn a_dump_keeps_the_realized_rects_and_ids() {
    let page_id = NodeId::root(Surface::Preferences)
        .child("window")
        .child("content")
        .keyed("page", SectionId::About.id());
    let card = page_id.child("card");
    let switch = card.child("switch");
    let tree = Tree::new(
        TreeNode::new(page_id.clone(), NodeKind::Page).with_children([TreeNode::new(
            card.clone(),
            NodeKind::Card,
        )
        .with_children([
            TreeNode::new(switch.clone(), NodeKind::Switch).with_text(TextRef::verbatim("Tile"))
        ])]),
    )
    .expect("the fixture is a tree");
    let rect = |x, y, width, height| Rect {
        x,
        y,
        width,
        height,
    };
    let inventory = Fake {
        rects: HashMap::from([
            (page_id, rect(40, 100, 200, 200)),
            (card.clone(), rect(52, 112, 100, 60)),
            (switch.clone(), rect(60, 120, 0, 0)),
        ]),
        direction: Direction::Ltr,
        nested: Vec::new(),
    };
    let page = SweptPage {
        section: SectionId::About,
        state: SessionState::Fresh,
        scheme: ColorScheme::Light,
        viewport: VIEWPORT,
        tree: tree.clone(),
    };
    let dump = node_dump("fixture", &page, &tree, &inventory);
    assert_eq!(dump["schema"], "node-dump.v1");
    assert_eq!(dump["scheme"], "light");
    let nodes = dump["nodes"].as_array().expect("the nodes");
    let ids: Vec<&str> = nodes
        .iter()
        .filter_map(|node| node["id"].as_str())
        .collect();
    assert_eq!(
        ids,
        vec![
            "preferences/window/content/page:about",
            "preferences/window/content/page:about/card",
            "preferences/window/content/page:about/card/switch",
        ]
    );
    // Rects are relative to the page's own frame, so window chrome and scrolling cancel out.
    assert_eq!(
        nodes[1]["rect"],
        serde_json::json!({ "x": 12, "y": 12, "w": 100, "h": 60 })
    );
    assert_eq!(nodes[1]["visible"], true);
    assert_eq!(
        nodes[1]["drawn"]["radius"],
        DrawnValues::DEFAULT.card.radius
    );
    // A peer with no size is not shown, so the diff counts it as missing.
    assert_eq!(nodes[2]["visible"], false);
    assert_eq!(nodes[2]["parent"], card.to_string());
    assert_eq!(nodes[2]["text"], "Tile");
    assert_eq!(nodes[2]["drawn"], serde_json::Value::Null);
}

/// The Spacing page swept for `platform` names its lengths in the platform's unit and offers the
/// usable-area switch only where the platform lets windows cover the reserved edges.
#[rstest]
#[case::linux(Platform::Linux, tessera_i18n::ids::UI_UNIT_PIXELS, true)]
#[case::macos(Platform::MacOs, tessera_i18n::ids::UI_UNIT_POINTS, false)]
#[case::windows(Platform::Windows, tessera_i18n::ids::UI_UNIT_PIXELS, true)]
fn the_sweep_builds_each_page_with_the_platform_session(
    #[case] platform: Platform,
    #[case] unit: tessera_i18n::Message,
    #[case] usable_area: bool,
) {
    let localizer = Localizer::with_locale("en");
    let spacing = sweep::<Kinds>(platform)
        .find(|page| page.section == SectionId::Spacing)
        .expect("the sweep holds the Spacing page")
        .tree;
    let unit = unit.text(&localizer);
    assert!(
        spacing.nodes().any(|node| node
            .text
            .as_ref()
            .is_some_and(|text| text.resolve(&localizer) == unit)),
        "the Spacing page names its lengths in {unit:?}"
    );
    assert_eq!(
        spacing
            .node_of_anchor(tessera_ui::preferences::edit::ControlId::IgnoreMenuBar.id())
            .is_some(),
        usable_area
    );
}

/// The tree of `section` swept in `state`, at the narrow width in the light scheme.
fn swept(section: SectionId, state: SessionState) -> Tree {
    sweep::<Kinds>(Platform::Linux)
        .find(|page| page.section == section && page.state == state)
        .unwrap_or_else(|| panic!("the sweep holds {section:?} in {state:?}"))
        .tree
}

#[rstest]
#[case::fresh(SessionState::Fresh, false)]
#[case::bases_open(SessionState::ShortcutsBasesOpen, true)]
fn the_shortcuts_page_is_swept_with_its_base_combinations_closed_and_open(
    #[case] state: SessionState,
    #[case] open: bool,
) {
    let content = NodeId::root(Surface::Preferences)
        .child("window")
        .child("content");
    let bases = tessera_ui::preferences::pages::shortcuts::page_id(&content).child("bases");
    let tree = swept(SectionId::Shortcuts, state);
    let fold = tree
        .get(&bases)
        .expect("the shortcuts page offers its base combinations");
    assert_eq!(fold.state, NodeState::Checked(open));
    let body: Vec<bool> = std::iter::once(bases.child("hint"))
        .chain((1..=4).map(|group| bases.keyed("group", group.to_string())))
        .map(|id| tree.get(&id).is_some())
        .collect();
    assert_eq!(
        body,
        vec![true; 5],
        "the fold holds its hint and four groups"
    );
}

#[test]
fn the_populated_session_reaches_every_content_branch() {
    let localizer = Localizer::with_locale("en");
    let says = |tree: &Tree, text: &str| {
        tree.nodes().any(|node| {
            node.text
                .as_ref()
                .is_some_and(|said| said.resolve(&localizer).contains(text))
        })
    };
    let areas = swept(SectionId::Session, SessionState::Populated);
    let floating = TextRef::new(tessera_i18n::ids::UI_AREAS_FLOATING);
    assert!(
        areas
            .nodes()
            .any(|node| node.text.as_ref() == Some(&floating)),
        "a window row carries the floating tag"
    );
    assert!(
        areas.nodes().any(|node| {
            node.id.key("row").is_some()
                && node.text.as_ref().is_some_and(|said| {
                    let said = said.resolve(&localizer);
                    said.starts_with("layout_invariants.rs") && said.ends_with('…')
                })
        }),
        "a window row cuts the long title short"
    );
    let empty = swept(SectionId::Session, SessionState::PopulatedEmptyArea);
    let list = empty
        .node_of_anchor("session.windows")
        .expect("the Areas page lists the windows");
    assert!(
        list.children
            .iter()
            .any(|child| child.id == list.id.child("empty")),
        "the area with no window shows an empty window list"
    );
    let monitors = swept(SectionId::Session, SessionState::PopulatedMonitors);
    assert!(
        monitors
            .nodes()
            .filter_map(|node| node.miniature.as_ref())
            .any(|miniature| miniature.picture_aspect.is_some()),
        "the portrait monitor has a tall picture"
    );
    assert!(
        says(&monitors, "Left Of The Desk"),
        "a monitor card shows the long monitor name"
    );
    let layouts = swept(SectionId::Layouts, SessionState::Populated);
    let table = layouts
        .node_of_anchor("layouts.table")
        .expect("the Layouts page has its matrix");
    let columns = table
        .children
        .iter()
        .find(|row| row.id == table.id.child("head"))
        .map_or(0, |head| head.children.len());
    assert_eq!(columns, 2, "the matrix has one column per monitor");
    let rules = swept(SectionId::Rules, SessionState::Populated);
    let rule_rows = rules
        .nodes()
        .filter(|node| {
            node.kind == NodeKind::ListRow
                && node
                    .id
                    .key("row")
                    .is_some_and(|key| key.starts_with("rules."))
        })
        .count();
    assert_eq!(rule_rows, 5, "the Rules page lists the five rules");
}

#[test]
fn the_swept_application_page_holds_the_hud_rows_of_the_capture_reference_channel() {
    use tessera_ui::preferences::edit::ControlId;
    let mut reference = tessera_ui::view_model::UiModel::for_locale("en").preferences;
    tessera_ui::preferences::capture::reference(&mut reference);
    assert_eq!(
        reference.general.notification_style,
        tessera_settings::NotificationStyle::Hud,
        "the capture reference shows the HUD channel the sweep follows"
    );
    let tree = swept(SectionId::Application, SessionState::Fresh);
    let missing: Vec<_> = [
        ControlId::HudDuration,
        ControlId::LayoutHud,
        ControlId::WindowCountHud,
        // The fresh session lists areas, so the space-change row shows too.
        ControlId::LayoutHudSpace,
    ]
    .into_iter()
    .map(|control| control.id())
    .filter(|id| tree.node_of_anchor(id).is_none())
    .collect();
    assert_eq!(missing, Vec::<&str>::new());
}

#[test]
fn a_platform_sweep_words_the_drag_modifier_keys_in_the_platform_terms() {
    let keys: Vec<_> = sweep::<Kinds>(Platform::MacOs)
        .filter(|page| page.section == SectionId::Mouse)
        .flat_map(|page| {
            page.tree
                .nodes()
                .filter(|node| node.id.to_string().contains("/drag-modifier/keys/key:"))
                .map(|node| node.text.clone())
                .collect::<Vec<_>>()
        })
        .collect();
    assert!(
        !keys.is_empty(),
        "the Mouse page shows the drag-modifier keys"
    );
    // The default combination, Alt and Shift, in the glyphs of the Mac menu bar.
    for pair in keys.chunks(2) {
        assert_eq!(
            pair,
            [Some(TextRef::verbatim("⌥")), Some(TextRef::verbatim("⇧"))]
        );
    }
}

#[test]
fn sweep_includes_transient_controls() {
    for platform in [Platform::Linux, Platform::MacOs, Platform::Windows] {
        let pages: Vec<_> = sweep::<Kinds>(platform).collect();
        for (section, segment) in [
            (SectionId::Layouts, "banner:layout-suggestion"),
            (SectionId::Layouts, "swap-offer:offer"),
            (SectionId::Layouts, "swap-undo:before"),
            (SectionId::Layouts, "banner:save-failed"),
            (SectionId::Rules, "editor"),
            (SectionId::Shortcuts, "/conflict"),
        ] {
            for width in SWEPT_WIDTHS {
                for scheme in SWEPT_SCHEMES {
                    assert!(
                        pages.iter().any(|page| page.section == section
                            && page.scheme == scheme
                            && page.viewport.size.width == width
                            && page
                                .tree
                                .nodes()
                                .any(|node| node.id.to_string().contains(segment))),
                        "{platform:?} {section:?} lacks {segment} at {width} {scheme:?}"
                    );
                }
            }
        }
    }
}
