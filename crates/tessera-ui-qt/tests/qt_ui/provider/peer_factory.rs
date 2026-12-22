// SPDX-License-Identifier: GPL-3.0-or-later
//! The Qt factory realizes the reference trees of `tessera-ui` (one node of every kind): each
//! node gets its peer, and the peer keeps its identity while the tree changes around it. The
//! peers hold no Qt type, so this runs offscreen like `rows_conform`.

use std::collections::BTreeSet;
use std::rc::Rc;
use tessera_i18n::Localizer;
use tessera_ui::toolkit::component::{NodeKind, TextRef, Tree, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::profile::Profile;
use tessera_ui::toolkit::realize::{Placement, Realizer};
use tessera_ui::toolkit::reference::reference_trees;
use tessera_ui::view_model::{ControlKind, PreferencesDraft};
use tessera_ui_qt::peers::factory::{QtFactory, popup_help, realize_page_rows};
use tessera_ui_qt::profile::QtProfile;

/// A factory whose peers report to no one: these tests send no input.
fn factory() -> QtFactory {
    QtFactory::new(Rc::new(|_| {}))
}

fn realize(realizer: &mut Realizer<QtFactory>, tree: &Tree) {
    realizer
        .realize(
            tree,
            &DrawnValues::DEFAULT,
            &Localizer::with_locale("en"),
            Placement::Containers,
        )
        .expect("a tree realizes with container placement");
}

crate::support::qt_tests! {
    fn every_node_of_the_reference_trees_has_a_peer_of_its_kind() {
        for tree in reference_trees() {
            let mut realizer = Realizer::new(factory());
            realize(&mut realizer, &tree);

            let inventory = realizer.factory().inventory();
            let peers: BTreeSet<&NodeId> = inventory.keys().collect();
            let nodes: BTreeSet<&NodeId> = tree.realized_nodes(false).map(|node| &node.id).collect();
            assert_eq!(peers, nodes, "one peer per node of the tree");
            for node in tree.realized_nodes(false) {
                let peer = &inventory[&node.id];
                assert_eq!(peer.kind, node.kind);
                assert_eq!(peer.role, QtProfile::role(node.kind));
            }
        }
    }

    fn a_changed_text_updates_the_peer_and_a_removed_node_drops_it() {
        let window = NodeId::root(Surface::Preferences).child("window");
        let page = window.child("page");
        let row = page.keyed("row", "one");
        let tree = |title: tessera_i18n::Message, with_row: bool| {
            let mut page_node = TreeNode::new(page.clone(), NodeKind::Page);
            if with_row {
                page_node = page_node.with_child(
                    TreeNode::new(row.clone(), NodeKind::Switch).with_text(TextRef::new(title)),
                );
            }
            Tree::new(
                TreeNode::new(window.clone(), NodeKind::Window)
                    .with_text(TextRef::new(tessera_i18n::ids::UI_PREFERENCES_TITLE))
                    .with_child(page_node),
            )
            .expect("the ids are unique and nested")
        };

        let mut realizer = Realizer::new(factory());
        realize(&mut realizer, &tree(tessera_i18n::ids::UI_SECTION_LAYOUT, true));
        let first = realizer.factory().inventory();

        realize(&mut realizer, &tree(tessera_i18n::ids::UI_SECTION_SCOPE, true));
        let second = realizer.factory().inventory();
        assert_eq!(second.len(), first.len(), "an update makes no new peer");
        assert_ne!(
            second[&row].text, first[&row].text,
            "the update reached the peer"
        );

        realize(&mut realizer, &tree(tessera_i18n::ids::UI_SECTION_SCOPE, false));
        assert!(!realizer.factory().inventory().contains_key(&row));
    }

    fn a_choice_of_few_options_is_radio_and_of_many_is_a_popup() {
        assert_eq!(
            QtProfile::single_choice_role(QtProfile::FEW_OPTIONS),
            QtProfile::role(NodeKind::Radio)
        );
        assert_eq!(
            QtProfile::single_choice_role(QtProfile::FEW_OPTIONS + 1),
            QtProfile::role(NodeKind::Choice)
        );
    }

    /// A single choice past the profile's few options is a pop-up; the factory realizes the
    /// help line of the option it shows as the text of one peer under it, and a new selection
    /// changes that peer's text in place, with no peer made or dropped.
    fn the_popup_help_line_is_a_peer_that_follows_the_selection() {
        let localizer = Localizer::with_locale("en");
        // The page of that one choice: `rows` words the tool count of the agents without the
        // arguments it needs, so only the choice the test is about is declared.
        let (mut page, at) = PreferencesDraft::for_locale("en")
            .pages(&localizer)
            .into_iter()
            .find_map(|mut page| {
                let at = page.controls.iter().position(|control| {
                    matches!(control.kind, ControlKind::Radio | ControlKind::Choice)
                        && control
                            .options
                            .iter()
                            .filter(|option| option.description_id.is_some())
                            .count()
                            >= 2
                })?;
                page.controls = vec![page.controls.swap_remove(at)];
                realize_page_rows(&mut Realizer::new(factory()), &DrawnValues::DEFAULT, &localizer, &page)
                    .ok()
                    .map(|()| (page, 0))
            })
            .expect("a page has a single choice whose options explain themselves");
        // Past the few options the choice is a pop-up: add distinct options after its own.
        let control = &mut page.controls[at];
        let own = control.options.clone();
        while control.options.len() <= QtProfile::FEW_OPTIONS {
            for option in &own {
                let mut option = option.clone();
                option.label.push('+');
                control.options.push(option);
            }
        }
        let (id, first, second) = (control.id.clone(), control.options[0].clone(), control.options[1].clone());
        let (first_help, second_help) = (
            localizer.text(first.description_id.unwrap()),
            localizer.text(second.description_id.unwrap()),
        );
        assert_ne!(first_help, second_help, "the two options explain themselves differently");

        let mut realizer = Realizer::new(factory());
        page.controls[at].value = first.label.clone();
        realize_page_rows(&mut realizer, &DrawnValues::DEFAULT, &localizer, &page).expect("the page realizes");
        let peers: BTreeSet<NodeId> = realizer.factory().inventory().into_keys().collect();
        assert_eq!(popup_help(realizer.factory(), &page, &id), Some(first_help));

        page.controls[at].value = second.label.clone();
        realize_page_rows(&mut realizer, &DrawnValues::DEFAULT, &localizer, &page).expect("the page realizes again");
        assert_eq!(popup_help(realizer.factory(), &page, &id), Some(second_help));
        let after: BTreeSet<NodeId> = realizer.factory().inventory().into_keys().collect();
        assert_eq!(after, peers, "a new selection makes and drops no peer");
        assert!(
            realizer
                .factory()
                .inventory()
                .values()
                .any(|record| record.kind == NodeKind::Choice
                    && record.role == QtProfile::role(NodeKind::Choice)),
            "the pop-up is a native choice peer"
        );
    }

    /// The Rules page, the rule editor and the Shortcuts page `tessera-ui` declares realize
    /// through the Qt factory: one peer per node, of the node's kind and role, and the peer
    /// carries what its kind draws — the options of a choice and the one chosen, the semantic
    /// gap of a group, the value of a control and what the node reports. A peer that carries
    /// none of it has not realized the node kind: the view would rebuild the page by hand.
    fn the_rules_and_shortcuts_pages_realize_every_node_kind() {
        use tessera_ui::preferences::pages::rule_editor::EditorView;
        use tessera_ui::preferences::pages::{rule_editor, rules, shortcuts};
        use tessera_ui::preferences::rule_form::RuleForm;
        use tessera_ui::preferences::sections::describe_command_shortcuts;
        use tessera_ui::preferences::{OpenWindows, PreferencesModel, RulesState};
        use tessera_ui::toolkit::factory::ResolvedOption;
        use tessera_ui::toolkit::names::Spacing;

        let localizer = Localizer::with_locale("en");
        let model = PreferencesModel::new(&localizer);
        let rows = describe_command_shortcuts(&localizer, &model);
        let state = RulesState::new(
            model.clone(),
            Rc::new(Localizer::with_locale("en")),
            Rc::new(|| OpenWindows::Unsupported),
            None,
        );
        let window = NodeId::root(Surface::Preferences).child("window");
        let content = window.child("content");
        let pages = [
            (
                "rules",
                Tree::new(
                    TreeNode::new(window.clone(), NodeKind::Window).with_child(
                        TreeNode::new(content.clone(), NodeKind::Page)
                            .with_child(rules::page(&content, &state, &model, None, None)),
                    ),
                )
                .expect("the rules page ids are unique and nested"),
            ),
            (
                "rule editor",
                Tree::new(
                    TreeNode::new(window.clone(), NodeKind::Window).with_child(
                        rule_editor::dialog(
                            &window,
                            &RuleForm::default(),
                            &state,
                            &EditorView::default(),
                        ),
                    ),
                )
                .expect("the rule editor ids are unique and nested"),
            ),
            (
                "shortcuts",
                Tree::new(
                    TreeNode::new(window.clone(), NodeKind::Window).with_child(
                        TreeNode::new(content.clone(), NodeKind::Page).with_child(
                            shortcuts::page(
                                &content,
                                &model,
                                &rows,
                                &tessera_ui::view_model::ShortcutsState::default(),
                            ),
                        ),
                    ),
                )
                .expect("the shortcuts page ids are unique and nested"),
            ),
        ];

        for (name, tree) in pages {
            let mut realizer = Realizer::new(factory());
            realize(&mut realizer, &tree);
            let inventory = realizer.factory().inventory();
            let peers: BTreeSet<&NodeId> = inventory.keys().collect();
            let nodes: BTreeSet<&NodeId> = tree.realized_nodes(false).map(|node| &node.id).collect();
            assert_eq!(peers, nodes, "{name}: one peer per node of the tree");
            for node in tree.realized_nodes(false) {
                let peer = &inventory[&node.id];
                assert_eq!(peer.kind, node.kind, "{name}: {:?} keeps its kind", node.id);
                assert_eq!(
                    peer.role,
                    QtProfile::role(node.kind),
                    "{name}: {:?} realizes as its role",
                    node.id
                );
                assert_eq!(
                    peer.text,
                    node.text.as_ref().map(|text| text.resolve(&localizer)),
                    "{name}: {:?} carries the catalog text",
                    node.id
                );
                assert_eq!(peer.state, node.state, "{name}: {:?} keeps its value", node.id);
                assert_eq!(peer.level, node.level, "{name}: {:?} reports its level", node.id);
                assert_eq!(
                    peer.enabled, node.enabled,
                    "{name}: {:?} shows what the model decided",
                    node.id
                );
                assert_eq!(
                    peer.options,
                    node.options
                        .iter()
                        .map(|option| ResolvedOption {
                            key: option.key.clone(),
                            text: option.text.resolve(&localizer),
                            accessible_name: option.accessible_name.as_ref().map(|name| name.resolve(&localizer)),
                        })
                        .collect::<Vec<_>>(),
                    "{name}: {:?} carries the options of its choice",
                    node.id
                );
                assert_eq!(
                    peer.selected, node.selected,
                    "{name}: {:?} carries the option chosen",
                    node.id
                );
                assert_eq!(
                    peer.layout.gap, node.layout.gap,
                    "{name}: {:?} carries the semantic gap of its children",
                    node.id
                );
            }
            if name == "shortcuts" {
                assert!(
                    inventory
                        .values()
                        .any(|record| record.kind == NodeKind::ShortcutRecorder),
                    "the recorder of a shortcut is its own node kind"
                );
            }
            let gaps: Vec<Option<Spacing>> =
                inventory.values().map(|record| record.layout.gap).collect();
            assert!(
                gaps.contains(&Some(Spacing::Section)),
                "{name}: the page carries the section gap the design asks for"
            );
        }
    }

    /// The Layouts split gives its two children equal width and stretches them to one bottom.
    fn peer_factory_conforms_to_the_layouts_split() {
        use crate::support::fixtures::{OpenWindow, Probe, QmlProbe};

        let probe = QmlProbe::write_file(
            "ConformanceSplit.qml",
            "import QtQuick\nimport QtQuick.Controls as QQC2\nimport app.tesseratiling.tessera\n\
             QQC2.ApplicationWindow {\n objectName: \"probe\"\n width: 1400\n height: 900\n visible: true\n\
             property bool compact: false\n\
             property real expectedFloatGap: Ui.space(\"float\")\n\
             LayoutGalleryPanel { id: shown; anchors.fill: parent }\n\
             PanelLayout { panel: shown; compact: false }\n}\n",
        );
        let open = OpenWindow::builder().locale("en").open_at(&probe.url);
        crate::support::settle();
        let gallery_width = open.number("layouts-gallery", "width");
        let detail_width = open.number("layouts-detail", "width");
        assert!(
            (gallery_width - detail_width).abs() <= 1.0,
            "split columns must share width: gallery={gallery_width}, detail={detail_width}"
        );
        let split_width = open.number("layouts-split", "width");
        let expected_gap = open.number("probe", "expectedFloatGap");
        assert!(
            (gallery_width + detail_width + expected_gap - split_width).abs() <= 1.0,
            "split columns must fill available width with Float gap: gallery={gallery_width}, detail={detail_width}, gap={expected_gap}, split={split_width}"
        );
        // The list stands under the head of its column: the two end on one line.
        let bottom = |name: &str| open.corner(name)[1] + open.number(name, "height");
        let (list, card) = (bottom("layouts-gallery"), bottom("layouts-detail"));
        assert!((list - card).abs() <= 1.0, "split columns must stretch: gallery ends at {list}, detail at {card}");
    }

}
