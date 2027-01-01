// SPDX-License-Identifier: GPL-3.0-or-later
//! The probe for Qt: a library whose native tree follows the core. Each reference tree realizes
//! with `DrawnValues::DEFAULT`; its restructured form (other order, axis, alignment, size rule,
//! group) realizes with `tessera_ui_test_support::test_support::DRAWN_PROBE`; every node must differ, bar the named exceptions.
//!
//! What a peer "draws" is read back from what the library builds for it, never from the input:
//! the JSON the bridges hand to QML (`node_json`, `drawn_of`) and the HUD card style
//! (`card_style_json`). They convert the core's values (the diagram's strokes, the frames of a
//! preview, the card and chip numbers), so a library that keeps a value of its own keeps it
//! there. The live QML items are read in `qt_ui/provider/drawn_probe.rs` and
//! `qt_ui/installed_probe.rs`; the place a QML item takes is read there for real pages only,
//! because no QML item hosts an arbitrary `Tree`.
//!
//! No Qt application starts: the peers hold no Qt type, so libtest is enough.

#![cfg(all(target_os = "linux", tessera_qt_available))]

#[path = "support/mod.rs"]
// The binary needs one fixture of the shared support, not all of it.
#[allow(dead_code, unused_imports, unused_macros)]
mod support;

use serde_json::Value;
use tessera_i18n::Localizer;
use tessera_ui::preferences::diagram::RowDiagram;
use tessera_ui::toolkit::component::{NodeKind, Tree, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::id::NodeId;
use tessera_ui::toolkit::layout::{Rect, Size, Viewport};
use tessera_ui::toolkit::realize::{Placement, Realizer};
use tessera_ui::toolkit::reference::reference_trees;
use tessera_ui_qt::hud::card_style_json;
use tessera_ui_qt::peers::QtPeerRecord;
use tessera_ui_qt::peers::factory::QtFactory;
use tessera_ui_qt::peers::json::{drawn_of, node_json};
use tessera_ui_qt::preferences::pictures::diagram::shapes_json;
use tessera_ui_qt::profile::QtRole;
use tessera_ui_test_support::conformance::{
    PeerFacts, PeerInventory, Realized, assert_names_follow_tree, assert_probe_follows,
    assert_tolerance_ratchet, realized_from_inventory,
};
use tessera_ui_test_support::test_support::restructured;

/// The peers a Qt factory made, as the conformance helper reads them.
struct Peers {
    factory: QtFactory,
    records: std::collections::BTreeMap<NodeId, QtPeerRecord>,
    values: DrawnValues,
}

impl PeerInventory for Peers {
    type Role = QtRole;

    fn peer(&self, id: &NodeId) -> Option<PeerFacts<QtRole>> {
        let record = self.records.get(id)?;
        Some(PeerFacts {
            role: record.role,
            accessible_name: record
                .accessible_name
                .clone()
                .or_else(|| record.text.clone())
                .unwrap_or_default(),
            // shortcut: Qt peers keep no frame (QML containers place), so the place is in the JSON.
            rect: Rect {
                x: 0,
                y: 0,
                width: 0,
                height: 0,
            },
            state: record.state.clone(),
            selected: record.selected,
            enabled: record.enabled,
        })
    }

    fn viewport(&self) -> Viewport {
        Viewport {
            size: Size {
                width: 800,
                height: 600,
            },
            compact: false,
        }
    }

    fn drawn(&self) -> &DrawnValues {
        &self.values
    }

    fn measure(&self, _: &TreeNode, _: u32) -> Size {
        Size {
            width: 0,
            height: 0,
        }
    }

    fn tolerance(&self) -> u32 {
        0
    }

    fn localizer(&self) -> Localizer {
        Localizer::with_locale("en")
    }
}

/// The Qt peers of `tree` realized with `values` and the QML's containers.
fn qt_inventory(tree: &Tree, values: &DrawnValues) -> Peers {
    let mut realizer = Realizer::new(QtFactory::new(std::rc::Rc::new(|_| {})));
    realizer
        .realize(
            tree,
            values,
            &Localizer::with_locale("en"),
            Placement::Containers,
        )
        .expect("a tree realizes with container placement");
    let factory = realizer.factory().clone();
    Peers {
        records: factory.inventory(),
        factory,
        values: *values,
    }
}

/// What the library hands QML for the node: the JSON of its peer with its children cut to their
/// ids (their own JSON is read for them), minus the pictures, which a drawing kind reads apart.
fn peer_json(peers: &Peers, node: &TreeNode) -> Value {
    let mut json = node_json(&peers.factory, node).expect("a realized node has a peer");
    let object = json.as_object_mut().expect("a node is a JSON object");
    if let Some(Value::Array(children)) = object.remove("children") {
        let ids: Vec<Value> = children.iter().map(|child| child["id"].clone()).collect();
        object.insert("children".to_owned(), Value::Array(ids));
    }
    json
}

/// What the peer of `node` keeps. A node that draws from `DrawnValues` is read by the JSON the
/// library builds from the values for its kind, and by nothing else: a moved node that kept its
/// value must still be found. Any other node is read by what the library hands QML to place it
/// (axis, alignment, gap, size, the order of its children).
fn qt_native(peers: &Peers, node: &TreeNode) -> String {
    let json = peer_json(peers, node);
    let drawn = drawn_of(&peers.factory);
    let picture = |name: &str| json[name].to_string();
    match node.kind {
        NodeKind::Card => drawn["card"].to_string(),
        NodeKind::Chip => drawn["chip"].to_string(),
        // The reference diagram node carries no geometry, so the library's own conversion of a
        // geometry is read: `shapes_json` is what QML strokes, with the drawn values of the
        // realization.
        NodeKind::Diagram => {
            let values = peers.factory.drawn().expect("the tree realized");
            shapes_json(&values, &RowDiagram::PointerFollowsFocus.geometry(), None)
        }
        NodeKind::Preview | NodeKind::AreaBoard => {
            format!(
                "{} {} {}",
                picture("preview"),
                drawn["preview"],
                drawn["palette"]
            )
        }
        NodeKind::Hud => {
            let values = peers
                .factory
                .drawn()
                .expect("a realized factory has drawn values");
            format!("{} {}", picture("preview"), card_style_json(&values))
        }
        // The toast's style JSON (`preferences::toast::toast_style`) is private to the crate: its drawn
        // values are read from the live QML item in `qt_ui/installed_probe.rs`, and here the
        // toast is read by its place like any node.
        _ => json.to_string(),
    }
}

fn read(tree: &Tree, values: &DrawnValues) -> Vec<Realized<String>> {
    let peers = qt_inventory(tree, values);
    realized_from_inventory(tree, &peers, |id| {
        qt_native(&peers, tree.get(id).expect("a peer has a node"))
    })
}

/// Every reference tree (preferences, HUD, tray, notification, secondary), the tree with
/// `DEFAULT` against its restructured form with `PROBE`.
#[test]
fn probe_follows_the_core() {
    for tree in reference_trees() {
        let peers = qt_inventory(&tree, &DrawnValues::DEFAULT);
        assert_tolerance_ratchet("tessera-ui-qt", &peers);
        let poisoned = tessera_ui_test_support::test_support::poisoned(&tree);
        let named = qt_inventory(&poisoned, &DrawnValues::DEFAULT);
        assert_names_follow_tree("tessera-ui-qt", &poisoned, &named);
        let other = restructured(&tree);
        let before = read(&tree, &DrawnValues::DEFAULT);
        let after = read(&other, &tessera_ui_test_support::test_support::DRAWN_PROBE);
        assert_probe_follows(&before, &after, &[]);
    }
}

/// Preview nodes export `picture_plan_settled` that differs between `DEFAULT` and `PROBE`.
#[test]
fn preview_node_picture_plan_settled_follows_probe() {
    use tessera_core::layout::LayoutId;

    let root = NodeId::root(tessera_ui::toolkit::id::Surface::Preferences);
    let preview = tessera_ui::preferences::pages::previews::layout_preview(
        &root,
        "sample",
        LayoutId::Tall,
        &DrawnValues::DEFAULT,
    );
    let tree = Tree::new(TreeNode::new(root.clone(), NodeKind::Page).with_child(preview))
        .expect("tree builds");

    let peers_default = qt_inventory(&tree, &DrawnValues::DEFAULT);
    let peers_probe = qt_inventory(&tree, &tessera_ui_test_support::test_support::DRAWN_PROBE);

    let node = tree.get(&root.keyed("preview", "sample")).unwrap();
    let json_default = node_json(&peers_default.factory, node).unwrap();
    let json_probe = node_json(&peers_probe.factory, node).unwrap();

    assert!(json_default["picture_plan_settled"].is_object());
    assert!(json_probe["picture_plan_settled"].is_object());
    assert_ne!(
        json_default["picture_plan_settled"],
        json_probe["picture_plan_settled"]
    );
    assert!(json_default.get("picturePlanSettled").is_none());
    assert!(json_probe.get("picturePlanSettled").is_none());
}

#[test]
fn catalog_grid_spec_reaches_qml() {
    use tessera_ui::toolkit::id::Surface;
    use tessera_ui::toolkit::layout::{Axis, LayoutSpec};
    use tessera_ui::toolkit::names::{Measure, Spacing};

    let node = TreeNode::new(NodeId::root(Surface::Preferences), NodeKind::Group).with_layout(
        LayoutSpec {
            axis: Axis::Horizontal,
            gap: Some(Spacing::Related),
            wrap: true,
            grid: Some((Measure::GalleryCardMinWidth, 4)),
            max_width: Some(Measure::ParagraphMaxWidth),
            line_gap: Some(Spacing::InlineOptionLine),
            ..LayoutSpec::of(NodeKind::Group)
        },
    );
    let tree = Tree::new(node).expect("tree builds");
    let peers = qt_inventory(&tree, &DrawnValues::DEFAULT);
    let json = node_json(&peers.factory, tree.root()).expect("peer serializes");
    assert_eq!(json["grid"]["min"], "gallerycardminwidth");
    assert_eq!(json["grid"]["max"], 4);
    assert_eq!(json["maxWidth"], "paragraphmaxwidth");
    assert_eq!(json["lineGap"], "inlineoptionline");
    assert_eq!(json["wrap"], true);
}

#[test]
fn the_width_rule_of_the_permission_levels_reaches_qml() {
    use tessera_ui::toolkit::component::Look;
    use tessera_ui::toolkit::id::Surface;
    use tessera_ui::toolkit::layout::{Axis, LayoutSpec, SizeRule, Span};
    use tessera_ui::toolkit::names::Measure;

    let id = NodeId::root(Surface::Preferences);
    let strip = |look| {
        let node = TreeNode::new(id.clone(), NodeKind::Group)
            .with_look(look)
            .with_layout(LayoutSpec {
                axis: Axis::Horizontal,
                wrap: true,
                span_compact: Span::Full,
                ..LayoutSpec::of(NodeKind::Group)
            })
            .with_child(
                TreeNode::new(id.keyed("level", "see"), NodeKind::Chip).with_layout(LayoutSpec {
                    size: SizeRule::AtLeast(Measure::LevelMinWidth),
                    ..LayoutSpec::of(NodeKind::Chip)
                }),
            );
        let tree = Tree::new(node).expect("tree builds");
        let peers = qt_inventory(&tree, &DrawnValues::DEFAULT);
        node_json(&peers.factory, tree.root()).expect("peer serializes")
    };
    let levels = strip(Look::Levels);
    assert_eq!(levels["sharesLine"], true);
    assert_eq!(levels["children"][0]["size"], "levelminwidth");
    assert_eq!(strip(Look::Segmented)["sharesLine"], false);
}

#[test]
fn scroll_and_height_spec_reaches_qml() {
    use tessera_ui::toolkit::id::Surface;
    use tessera_ui::toolkit::layout::LayoutSpec;

    let node =
        TreeNode::new(NodeId::root(Surface::Preferences), NodeKind::List).with_layout(LayoutSpec {
            size: tessera_ui::toolkit::layout::SizeRule::Fill,
            scrolls: true,
            sticky: true,
            compact_max_height: Some(320),
            max_height: Some(480),
            ..LayoutSpec::of(NodeKind::List)
        });
    let tree = Tree::new(node).expect("tree builds");
    let peers = qt_inventory(&tree, &DrawnValues::DEFAULT);
    let json = node_json(&peers.factory, tree.root()).expect("peer serializes");
    assert_eq!(json["fill"], true);
    assert_eq!(json["scrolls"], true);
    assert_eq!(json["sticky"], true);
    assert_eq!(json["compactMaxHeight"], 320);
    assert_eq!(json["maxHeight"], 480);
}
#[test]
fn native_tree_layout_and_state_reach_qml() {
    use tessera_ui::toolkit::component::{GroupFrame, NodeState, TextRef};
    use tessera_ui::toolkit::id::Surface;
    use tessera_ui::toolkit::layout::{Align, Axis, LayoutSpec, SizeRule};
    use tessera_ui::toolkit::names::{Measure, Spacing};

    let root = NodeId::root(Surface::Preferences);
    let first_id = root.child("first");
    let mut first = TreeNode::new(first_id.clone(), NodeKind::Group).with_layout(LayoutSpec {
        axis: Axis::Vertical,
        align: Align::End,
        gap: Some(Spacing::Tight),
        pad: Some(Spacing::Section),
        size: SizeRule::Metric(Measure::GalleryCardMinWidth),
        ..LayoutSpec::of(NodeKind::Group)
    });
    first.text = Some(TextRef::verbatim("First group"));
    let mut enabled = TreeNode::new(first_id.child("enabled"), NodeKind::Switch);
    enabled.text = Some(TextRef::verbatim("Enabled"));
    enabled.state = NodeState::Checked(true);
    first = first.with_child(enabled);

    let mut second = TreeNode::new(root.child("second"), NodeKind::Group).with_layout(LayoutSpec {
        wrap: true,
        lead: Some(Spacing::Float),
        ..LayoutSpec::of(NodeKind::Group)
    });
    second.text = Some(TextRef::verbatim("Second group"));
    let mut root_node = TreeNode::new(root.clone(), NodeKind::Page)
        .with_layout(LayoutSpec {
            axis: Axis::Horizontal,
            align: Align::Center,
            gap: Some(Spacing::Related),
            size: SizeRule::Fill,
            wrap: true,
            line_gap: Some(Spacing::Section),
            grid: Some((Measure::GalleryCardMinWidth, 2)),
            scrolls: true,
            ..LayoutSpec::of(NodeKind::Page)
        })
        .with_child(first)
        .with_child(second);
    root_node.text = Some(TextRef::verbatim("Page"));

    let tree = Tree::new(root_node).expect("tree builds");
    let peers = qt_inventory(&tree, &DrawnValues::DEFAULT);
    let json = node_json(&peers.factory, tree.root()).expect("peer serializes");

    assert_eq!(json["text"], "Page");
    assert_eq!(json["children"][0]["name"], "first");
    assert_eq!(json["children"][1]["name"], "second");
    assert_eq!(json["children"][0]["frame"], "framed");
    assert_eq!(json["children"][1]["frame"], "bare");
    assert_eq!(json["children"][0]["text"], "First group");
    assert_eq!(json["children"][0]["children"][0]["text"], "Enabled");
    assert_eq!(json["children"][0]["children"][0]["checked"], true);
    assert_eq!(json["axis"], "horizontal");
    assert_eq!(json["align"], "center");
    assert_eq!(json["gap"], "related");
    assert_eq!(json["fill"], true);
    assert_eq!(json["wrap"], true);
    assert_eq!(json["lineGap"], "section");
    assert_eq!(json["grid"]["max"], 2);
    assert_eq!(json["scrolls"], true);
    assert_eq!(json["children"][0]["axis"], "vertical");
    assert_eq!(json["children"][0]["align"], "end");
    assert_eq!(json["children"][0]["gap"], "tight");
    assert_eq!(json["children"][0]["pad"], "section");
    assert_eq!(json["children"][0]["size"], "gallerycardminwidth");
    assert_eq!(json["children"][1]["lead"], "float");
    assert_eq!(
        tree.get(&root.child("first")).unwrap().frame,
        GroupFrame::Framed
    );
}

mod move_rows {
    fn destination_child(from: usize, to: usize) -> Option<usize> {
        (from != to).then_some(to + usize::from(from < to))
    }

    #[test]
    fn destination_uses_the_pre_move_order() {
        assert_eq!(destination_child(0, 2), Some(3));
        assert_eq!(destination_child(2, 0), Some(0));
        assert_eq!(destination_child(1, 1), None);
    }
}
