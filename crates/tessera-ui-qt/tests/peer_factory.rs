// SPDX-License-Identifier: GPL-3.0-or-later
//! The factory half of the peer tests for Qt. The Qt peers hold no Qt type, so what the
//! library realized is read from the record of each peer (`QtFactory::inventory`), the same way
//! `probe.rs` reads it; no Qt application starts and libtest is enough. The probe half of C3
//! (the structure and `DrawnValues` change reaching every node) is `probe.rs`.
//!
//! Qt places nodes with QML containers, so a peer keeps no frame: `PeerFacts::rect` is the empty
//! rect and the resolver comparison of `peer_violations` would report it for every laid-out
//! node, so this file holds role, name, state, chosen option and enabled for every node and
//! leaves the placement comparison out; where a node sits is proven against `solve` on the live
//! QML items in `tests/qt_ui/window/peer_frames.rs`.

#![cfg(all(target_os = "linux", tessera_qt_available))]

use std::collections::BTreeMap;
use tessera_i18n::Localizer;
use tessera_ui::toolkit::component::{Tree, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::id::NodeId;
use tessera_ui::toolkit::layout::{Rect, Size, Viewport};
use tessera_ui::toolkit::names::Color;
use tessera_ui::toolkit::native_exceptions::TRANSLATION_TABLES;
use tessera_ui::toolkit::realize::{Placement, Realizer};
use tessera_ui::toolkit::reference::reference_trees;
use tessera_ui_qt::peers::QtPeerRecord;
use tessera_ui_qt::peers::factory::QtFactory;
use tessera_ui_qt::profile::{QtProfile, QtRole};
use tessera_ui_test_support::conformance::{
    PeerFacts, PeerInventory, assert_names_follow_tree, assert_tolerance_ratchet, peer_violations,
};

const QML: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/qml/Translation.qml");

use tessera_ui_tables::qt::QtTable;

/// The peers a Qt factory made, as the conformance helper reads them.
struct Peers(BTreeMap<NodeId, QtPeerRecord>);

impl PeerInventory for Peers {
    type Role = QtRole;

    fn peer(&self, id: &NodeId) -> Option<PeerFacts<QtRole>> {
        let record = self.0.get(id)?;
        Some(PeerFacts {
            role: record.role,
            accessible_name: record
                .accessible_name
                .clone()
                .or_else(|| record.text.clone())
                .unwrap_or_default(),
            // Qt peers keep no frame (QML containers place): the place is read from the live
            // items in `peer_frames.rs`, and the `placed at` lines are dropped below.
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
        &DrawnValues::DEFAULT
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

fn qt_inventory(tree: &Tree) -> Peers {
    let mut realizer = Realizer::new(QtFactory::new(std::rc::Rc::new(|_| {})));
    realizer
        .realize(
            tree,
            &DrawnValues::DEFAULT,
            &Localizer::with_locale("en"),
            Placement::Containers,
        )
        .expect("a tree realizes with container placement");
    Peers(realizer.factory().inventory())
}

/// Every reference tree (preferences, HUD, tray, notification, secondary) against its Qt peers.
#[test]
fn the_qt_peers_conform_to_the_trees_the_core_declared() {
    let table = QtTable::REFERENCE;
    let mut failed = Vec::new();
    for tree in reference_trees() {
        let inventory = qt_inventory(&tree);
        assert_tolerance_ratchet("tessera-ui-qt", &inventory);
        let poisoned = tessera_ui_test_support::test_support::poisoned(&tree);
        assert_names_follow_tree("tessera-ui-qt", &poisoned, &qt_inventory(&poisoned));
        failed.extend(
            peer_violations::<QtProfile>(&tree, &table, &inventory)
                .into_iter()
                .filter(|line| !line.contains(": placed at ")),
        );
    }
    assert!(
        failed.is_empty(),
        "native peers do not conform:\n{}",
        failed.join("\n")
    );
}

/// A page patched through each core state change holds the peers a fresh realization of the
/// page holds. Qt peers keep no frame, so only role, name, state, option and enabled compare.
#[test]
fn a_page_patched_through_each_transition_holds_what_a_fresh_one_holds() {
    use tessera_ui_test_support::conformance::{assert_patched_equals_fresh, transitions};
    assert_patched_equals_fresh(&transitions::<QtProfile>(), |pages| {
        let mut realizer = Realizer::new(QtFactory::new(std::rc::Rc::new(|_| {})));
        for page in pages {
            realizer.set_compact(page.viewport.compact);
            realizer
                .realize(
                    &page.tree,
                    &DrawnValues::DEFAULT,
                    &Localizer::with_locale("en"),
                    Placement::Containers,
                )
                .expect("a swept page realizes with container placement");
        }
        Peers(realizer.factory().inventory())
    });
}

#[test]
fn symbol_rasters_follow_neutral_appearance_and_scale_for_each_peer_kind() {
    use tessera_ui::toolkit::component::{NodeKind, Symbol};
    use tessera_ui::toolkit::factory::{Position, ResolvedNode};
    use tessera_ui::toolkit::id::Surface;
    use tessera_ui::toolkit::names::{ColorScheme, DefaultThemePalette};

    for kind in [
        NodeKind::NavItem,
        NodeKind::Button,
        NodeKind::Chip,
        NodeKind::Diagram,
    ] {
        let tree =
            TreeNode::new(NodeId::root(Surface::Preferences), kind).with_symbol(Symbol::Copy);
        let node = ResolvedNode::of(
            &tree,
            None,
            0,
            Position::Frame(Rect {
                x: 0,
                y: 0,
                width: 16,
                height: 16,
            }),
            &Localizer::with_locale("en"),
            std::rc::Rc::new(DrawnValues::DEFAULT),
        );
        let render = |scheme, scale| {
            QtFactory::symbol_raster(
                &node,
                &DefaultThemePalette,
                scheme,
                false,
                false,
                scale,
                &QtTable::REFERENCE,
            )
            .expect("approved symbol renders")
        };
        let light = render(ColorScheme::Light, 1.0);
        let dark = render(ColorScheme::Dark, 1.0);
        let double = render(ColorScheme::Light, 2.0);
        assert_eq!((light.width, light.height), (16, 16));
        assert_eq!((double.width, double.height), (32, 32));
        assert!(
            light
                .rgba
                .as_chunks::<4>()
                .0
                .iter()
                .any(|pixel| pixel[3] != 0)
        );
        assert_ne!(light.rgba, dark.rgba);
    }
}

/// The theme remains in QML. The dimensions come from the registered Rust table.
#[test]
fn qt_registers_the_table_and_binds_every_colour() {
    let qml = std::fs::read_to_string(QML).expect("Translation.qml reads");
    let mut missing = Vec::new();
    let has = |prefix: &str, name: String| qml.contains(&format!("property color {prefix}{name}:"));
    for name in Color::ALL {
        if !has("color", format!("{name:?}")) {
            missing.push(format!("color {name:?}"));
        }
    }
    assert!(missing.is_empty(), "Translation.qml lacks: {missing:?}");
    let entry = TRANSLATION_TABLES
        .iter()
        .find(|table| table.provider == "tessera-ui-qt")
        .expect("TRANSLATION_TABLES names the Qt table");
    assert_eq!(entry.path, "crates/tessera-ui-tables/src/qt.rs");
}

/// The tray and the notification are realized by the freedesktop renderer (StatusNotifierItem
/// and Desktop Notifications): both peers are available, and the factory still records them so
/// the conformance suite sees their nodes. What the item shows (label, shortcut hint, attention)
/// is mapped from the tree by that renderer's own tests.
#[test]
fn the_tray_and_the_notification_are_realized_by_the_freedesktop_renderer() {
    use std::rc::Rc;
    use tessera_core::layout::LayoutId;
    use tessera_ui::toolkit::factory::{Position, ResolvedNode, ToolkitFactory};
    use tessera_ui::toolkit::tray::{notification_of, tray_menu};
    use tessera_ui::tray::{TrayAvailability, TrayMenuModel};
    use tessera_ui::{NativeNotificationBackend, NativeTrayBackend, NotificationAvailability};

    let mut factory = QtFactory::new(Rc::new(|_| {}));
    let node_of = |tree: &Tree| {
        ResolvedNode::of(
            tree.root(),
            None,
            0,
            Position::Frame(Rect {
                x: 0,
                y: 0,
                width: 1,
                height: 1,
            }),
            &Localizer::with_locale("en"),
            Rc::new(DrawnValues::DEFAULT),
        )
    };
    let model = TrayMenuModel::new(true, LayoutId::Tall, vec![LayoutId::Tall, LayoutId::Wide]);
    let tray_tree = tray_menu(&model);
    let notice = notification_of(
        "Tessera",
        tessera_ui::hud::HudNotice::told(
            tessera_ui::toolkit::component::Level::Info,
            "Layout: Tall",
        ),
    );

    let tray = factory.tray_menu(&node_of(&tray_tree));
    let notifier = factory.notification(&node_of(&notice));

    assert!(matches!(
        NativeTrayBackend::availability(&tray),
        TrayAvailability::Available
    ));
    assert!(matches!(
        NativeNotificationBackend::availability(&notifier),
        NotificationAvailability::Available
    ));
    let recorded = factory.inventory();
    assert!(recorded.contains_key(&tray_tree.root().id));
    assert!(recorded.contains_key(&notice.root().id));
}

/// QML draws a group's frame and a question's, a sheet's and a dialog's behaviour as the core
/// declares them in the node (`TreeNode::frame`, `dialogs::behavior`): the JSON it gets carries
/// those, and Qt works neither out again.
#[test]
fn qml_gets_the_frame_and_the_dialog_behaviour_the_core_declares() {
    use serde_json::json;
    use tessera_ui::preferences::pages::dialogs::behavior;
    use tessera_ui::toolkit::component::{GroupFrame, NodeKind};
    use tessera_ui_qt::peers::json::node_json;

    let (mut framed, mut bare, mut dialogs) = (0, 0, 0);
    for tree in reference_trees() {
        let mut realizer = Realizer::new(QtFactory::new(std::rc::Rc::new(|_| {})));
        realizer
            .realize(
                &tree,
                &DrawnValues::DEFAULT,
                &Localizer::with_locale("en"),
                Placement::Containers,
            )
            .expect("a tree realizes with container placement");
        for node in tree.nodes() {
            // The tray and the notification have no Qt peer: the system places them.
            let Some(given) = node_json(realizer.factory(), node) else {
                continue;
            };
            if node.kind == NodeKind::Group {
                let declared = match node.frame {
                    GroupFrame::Framed => {
                        framed += 1;
                        "framed"
                    }
                    GroupFrame::Bare => {
                        bare += 1;
                        "bare"
                    }
                };
                assert_eq!(given["frame"], declared, "the frame of {}", node.id);
            }
            match behavior(node) {
                Some(declared) => {
                    dialogs += 1;
                    assert_eq!(
                        given["dialog"],
                        json!({
                            "modal": declared.modal,
                            "resizable": declared.resizable,
                            "escape": declared.escape.as_ref().map(ToString::to_string),
                        }),
                        "the behaviour of {}",
                        node.id
                    );
                }
                None => assert!(given["dialog"].is_null(), "{} declares none", node.id),
            }
        }
    }
    assert!(framed > 0 && bare > 0, "the trees hold both frames");
    assert!(dialogs > 0, "the trees hold a dialog");
}

/// QML draws a valid custom-script status as the core's tag pill and keeps any other status a
/// plain label: the JSON carries the core's tag measures only for a brand tag.
#[test]
fn qml_gets_the_tag_pill_of_a_tag_and_whether_it_is_of_the_brand() {
    use serde_json::json;
    use tessera_ui::toolkit::component::{Level, Look, NodeKind, TagTone, TextRef};
    use tessera_ui_qt::peers::json::node_json;

    let root = NodeId::root(tessera_ui::toolkit::id::Surface::Preferences);
    let valid = TreeNode::new(root.child("valid"), NodeKind::Info)
        .with_look(Look::Tag(TagTone::Brand))
        .with_text(TextRef::verbatim("Valid"));
    let error = TreeNode::new(root.child("error"), NodeKind::Info)
        .with_level(Level::Failure)
        .with_look(Look::Tag(TagTone::Muted))
        .with_text(TextRef::verbatim("Error"));
    let failure = TreeNode::new(root.child("failure"), NodeKind::Info)
        .with_look(Look::Tag(TagTone::Failure))
        .with_text(TextRef::verbatim("Failure"));
    let plain =
        TreeNode::new(root.child("plain"), NodeKind::Note).with_text(TextRef::verbatim("Note"));
    let tree = Tree::new(
        TreeNode::new(root.clone(), NodeKind::Page)
            .with_children(vec![valid, error, failure, plain]),
    )
    .expect("tree builds");

    let mut realizer = Realizer::new(QtFactory::new(std::rc::Rc::new(|_| {})));
    realizer
        .realize(
            &tree,
            &DrawnValues::DEFAULT,
            &Localizer::with_locale("en"),
            Placement::Containers,
        )
        .expect("tree realizes");
    let factory = realizer.factory();

    let tag = DrawnValues::DEFAULT.areas.tag;
    let valid_json = node_json(factory, tree.get(&root.child("valid")).unwrap()).unwrap();
    assert_eq!(
        valid_json["tag"],
        json!({
            "radius": tag.radius,
            "paddingBlock": tag.padding_block,
            "paddingInline": tag.padding_inline,
            "borderWidth": tag.border_width,
            "textPercent": tag.text_percent,
            "weight": tag.text_weight.css(),
            "brand": true,
            "failure": false,
            "textInk": false,
        }),
        "a brand tag carries the core's tag measures",
    );

    let error_json = node_json(factory, tree.get(&root.child("error")).unwrap()).unwrap();
    assert_eq!(
        error_json["tag"]["brand"], false,
        "an error is a tag, not one of the brand"
    );
    let failure_json = node_json(factory, tree.get(&root.child("failure")).unwrap()).unwrap();
    assert_eq!(failure_json["tag"]["failure"], true);
    assert_eq!(error_json["tag"]["failure"], false);
    let plain_json = node_json(factory, tree.get(&root.child("plain")).unwrap()).unwrap();
    assert!(plain_json["tag"].is_null(), "a plain note draws no pill");
}

/// QML places an overlay, lines up a question's buttons and wraps a description as the core
/// declares them on the node (`LayoutSpec::anchor`, `buttons`, `wrap_at`): the JSON it gets
/// carries those, with the toast's gap as the pixels the core's drawn values give.
#[test]
fn qml_gets_the_anchor_the_buttons_and_the_wrap_the_core_declares() {
    use serde_json::{Value, json};
    use tessera_ui::toolkit::layout::Anchor;
    use tessera_ui_qt::peers::json::node_json;

    let (mut centered, mut toasts, mut buttons, mut wraps, mut plain) = (0, 0, 0, 0, 0);
    // The reference trees hold no question: the one the core asks before a reset is added.
    let window = NodeId::root(tessera_ui::toolkit::id::Surface::Preferences).child("window");
    let question = Tree::new(tessera_ui::preferences::pages::dialogs::question(
        &window,
        "reset",
        tessera_ui::preferences::pages::dialogs::QuestionContent {
            title: tessera_ui::toolkit::component::TextRef::new(
                tessera_i18n::ids::UI_RESET_LAYOUTS_CONFIRM_TITLE,
            ),
            body: tessera_ui::toolkit::component::TextRef::new(
                tessera_i18n::ids::UI_RESET_LAYOUTS_CONFIRM_BODY,
            ),
            confirm: tessera_ui::toolkit::component::TextRef::new(
                tessera_i18n::ids::UI_RESET_LAYOUTS_CONFIRM,
            ),
            cancel: tessera_ui::toolkit::component::TextRef::new(
                tessera_i18n::ids::UI_RESET_LAYOUTS_CANCEL,
            ),
            destructive: true,
        },
    ))
    .expect("the question is a tree");
    for tree in reference_trees().into_iter().chain([question]) {
        let mut realizer = Realizer::new(QtFactory::new(std::rc::Rc::new(|_| {})));
        realizer
            .realize(
                &tree,
                &DrawnValues::DEFAULT,
                &Localizer::with_locale("en"),
                Placement::Containers,
            )
            .expect("a tree realizes with container placement");
        for node in tree.nodes() {
            let Some(given) = node_json(realizer.factory(), node) else {
                continue;
            };
            if node.kind == tessera_ui::toolkit::component::NodeKind::Question {
                let expected =
                    (node.level == tessera_ui::toolkit::component::Level::Failure).then(|| {
                        node.children
                            .iter()
                            .find(|child| child.prominent)
                            .unwrap()
                            .id
                            .to_string()
                    });
                assert_eq!(given["destructiveButton"], json!(expected));
            }
            let layout = node.layout;
            match layout.anchor {
                Some(Anchor::Center) => {
                    centered += 1;
                    assert_eq!(given["anchor"], json!({ "kind": "center" }), "{}", node.id);
                }
                Some(Anchor::TopCenter) => {
                    centered += 1;
                    assert_eq!(
                        given["anchor"],
                        json!({ "kind": "topcenter" }),
                        "{}",
                        node.id
                    );
                }
                Some(Anchor::BottomCenter(gap)) => {
                    toasts += 1;
                    let pixels = gap.distance(&DrawnValues::DEFAULT);
                    assert_eq!(
                        given["anchor"],
                        json!({ "kind": "bottomcenter", "gap": pixels }),
                        "{}",
                        node.id
                    );
                }
                None => {
                    plain += 1;
                    assert_eq!(given["anchor"], Value::Null, "{} declares none", node.id);
                }
            }
            match layout.buttons {
                Some(align) => {
                    buttons += 1;
                    assert_eq!(
                        given["buttons"],
                        format!("{align:?}").to_lowercase(),
                        "{}",
                        node.id
                    );
                }
                None => assert_eq!(given["buttons"], Value::Null, "{} declares none", node.id),
            }
            match layout.wrap_at {
                Some(measure) => {
                    wraps += 1;
                    assert_eq!(
                        given["wrapAt"],
                        format!("{measure:?}").to_lowercase(),
                        "{}",
                        node.id
                    );
                }
                None => assert_eq!(given["wrapAt"], Value::Null, "{} declares none", node.id),
            }
        }
    }
    assert!(
        centered > 0 && toasts > 0,
        "the trees hold a centred overlay and a toast"
    );
    assert!(
        buttons > 0 && wraps > 0 && plain > 0,
        "the trees hold each declaration"
    );
}

/// QML panels receive the layout spec fields (centered, beforeTitle, hide/only/indent, columns,
/// spanCompact), miniature data and settled picture plan that the core declares on nodes.
#[test]
fn qml_gets_the_layout_spec_fields_and_picture_plan_the_core_declares() {
    use tessera_core::layout::LayoutId;
    use tessera_ui::preview::PreviewRect;
    use tessera_ui::toolkit::component::{Miniature, MiniaturePiece, NodeKind};
    use tessera_ui_qt::peers::json::node_json;

    let root = NodeId::root(tessera_ui::toolkit::id::Surface::Preferences);

    let mut node1 = TreeNode::new(root.child("node-1"), NodeKind::Button);
    node1.layout.centered = true;
    node1.layout.before_title = true;
    node1.layout.compact = tessera_ui::toolkit::layout::Compact::Hide;
    node1.layout.span_compact = tessera_ui::toolkit::layout::Span::Full;
    node1.layout.columns = Some(tessera_ui::toolkit::layout::Columns {
        least: 100,
        title: 2,
        part: 3,
    });

    let mut node2 = TreeNode::new(root.child("node-2"), NodeKind::Switch);
    node2.layout.compact = tessera_ui::toolkit::layout::Compact::Only;

    let mut node3 = TreeNode::new(root.child("node-3"), NodeKind::Note);
    node3.layout.compact = tessera_ui::toolkit::layout::Compact::Indent;

    let miniature = Miniature {
        layout: LayoutId::Tall,
        tiled: vec![MiniaturePiece {
            window: None,
            rect: PreviewRect {
                x: 0.0,
                y: 0.0,
                width: 100.0,
                height: 100.0,
            },
            letter: "A".to_owned(),
            main: true,
        }],
        floating: vec![],
        hidden: 0,
        picture_aspect: None,
    };
    let node4 = TreeNode::new(root.child("node-4"), NodeKind::Card).with_miniature(miniature);

    let node5 = tessera_ui::preferences::pages::previews::layout_preview(
        &root,
        "sample",
        LayoutId::Tall,
        &DrawnValues::DEFAULT,
    );

    let spacing = tessera_ui::toolkit::component::PreviewSpacing {
        layout: LayoutId::Tall,
        main_pane_count: 1,
        main_pane_ratio_percent: 50,
        gap: Some(8),
        margins: tessera_ui::preferences::Margins::default(),
        menu_bar: false,
        highlight: None,
    };
    let node6 = tessera_ui::preferences::pages::previews::spacing_preview(
        &root,
        spacing,
        &DrawnValues::DEFAULT,
    );

    let tree = Tree::new(
        TreeNode::new(root.clone(), NodeKind::Page)
            .with_children(vec![node1, node2, node3, node4, node5, node6]),
    )
    .expect("tree builds");

    let mut realizer = Realizer::new(QtFactory::new(std::rc::Rc::new(|_| {})));
    realizer
        .realize(
            &tree,
            &DrawnValues::DEFAULT,
            &Localizer::with_locale("en"),
            Placement::Containers,
        )
        .expect("tree realizes");

    let factory = realizer.factory();

    let n1_json = node_json(factory, tree.get(&root.child("node-1")).unwrap()).unwrap();
    assert_eq!(n1_json["centered"], true);
    assert_eq!(n1_json["beforeTitle"], true);
    assert_eq!(n1_json["hide"], true);
    assert_eq!(n1_json["only"], false);
    assert_eq!(n1_json["indent"], false);
    assert_eq!(n1_json["spanCompact"], "full");
    assert_eq!(n1_json["columns"]["least"], 100);
    assert_eq!(n1_json["columns"]["title"], 2);
    assert_eq!(n1_json["columns"]["part"], 3);

    let n3_json = node_json(factory, tree.get(&root.child("node-3")).unwrap()).unwrap();
    assert_eq!(n3_json["indent"], true);
    assert_eq!(n3_json["hide"], false);
    assert_eq!(n3_json["only"], false);

    let n4_json = node_json(factory, tree.get(&root.child("node-4")).unwrap()).unwrap();
    assert_eq!(n4_json["miniature"]["layout"], "tall");
    assert_eq!(n4_json["miniature"]["tiled"][0]["letter"], "A");
    assert_eq!(n4_json["miniature"]["tiled"][0]["main"], true);

    let n5_json = node_json(factory, tree.get(&root.keyed("preview", "sample")).unwrap()).unwrap();
    assert!(n5_json["picture_plan_settled"].is_object());
    assert!(n5_json["preview"]["picturePlanSettled"].is_object());
    assert_eq!(n5_json["preview"]["artwork"]["node"], n5_json["id"]);
    assert!(
        n5_json["preview"]["artwork"]["scope"]
            .as_str()
            .unwrap()
            .parse::<u64>()
            .unwrap()
            > 0
    );
    assert!(
        n5_json["preview"]["artwork"]["revision"]
            .as_str()
            .unwrap()
            .parse::<u64>()
            .unwrap()
            > 0
    );
    assert!(
        !n5_json["picture_plan_settled"]["windows"]
            .as_array()
            .unwrap()
            .is_empty()
    );

    let n6_json = node_json(factory, tree.get(&root.child("spacing-preview")).unwrap()).unwrap();
    assert!(n6_json["picture_plan_settled"].is_object());
    assert_eq!(n6_json["preview"]["artwork"]["node"], n6_json["id"]);
    assert_eq!(
        n6_json["preview"]["artwork"]["scope"],
        n5_json["preview"]["artwork"]["scope"]
    );
    assert_ne!(
        n6_json["preview"]["artwork"]["revision"],
        n5_json["preview"]["artwork"]["revision"]
    );

    // In compact form, Compact::Only realizes
    realizer.set_compact(true);
    realizer
        .realize(
            &tree,
            &DrawnValues::DEFAULT,
            &Localizer::with_locale("en"),
            Placement::Containers,
        )
        .expect("compact tree realizes");

    let compact_factory = realizer.factory();
    let n2_json = node_json(compact_factory, tree.get(&root.child("node-2")).unwrap()).unwrap();
    assert_eq!(n2_json["only"], true);
    assert_eq!(n2_json["visibleWide"], false);
    assert_eq!(n2_json["visibleCompact"], true);
    assert_eq!(n2_json["hide"], false);
    assert_eq!(n2_json["indent"], false);
}
