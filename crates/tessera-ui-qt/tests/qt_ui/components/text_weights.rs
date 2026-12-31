// SPDX-License-Identifier: GPL-3.0-or-later
//! The weight of a text on KDE Plasma is the one `tessera-ui` declares: of its node, or of the
//! drawn values for the words that belong to no node.

use std::rc::Rc;

use super::common::Session;
use crate::support;
use crate::support::fixtures::{OpenWindow, Probe, QmlProbe};
use tessera_i18n::Localizer;
use tessera_ui::SectionId;
use tessera_ui::preferences::{ArrangementChoice, ShortcutRegistration, SwapOfferRow, SwapUndoRow};
use tessera_ui::provider::Design;
use tessera_ui::toolkit::component::{HeadingLevel, Look, NodeKind, TextRef, Tree, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::layout::{LayoutSpec, Weight};
use tessera_ui::toolkit::realize::{Placement, Realizer};
use tessera_ui_qt::peers::factory::QtFactory;
use tessera_ui_qt::peers::json::node_json;

/// Names of the drawn weights, each with the text of the probe that takes it.
const DRAWN: [(&str, &str); 6] = [
    ("weightGroupHeading", "group-title"),
    ("weightKeycap", "cap"),
    ("weightFoldTitle", "fold-title"),
    ("weightRowTitle", "card-row-label"),
    ("weightFormRowTitle", "form-row-label"),
    ("weightStackedRowTitle", "stacked-row-label"),
];

fn drawn_weights_probe() -> QmlProbe {
    let read: String = DRAWN
        .iter()
        .map(|(name, _)| {
            format!(
                "property int fresh_{name}: fresh.{name}\n\
                 property int used_{name}: Translation.values.{name}\n"
            )
        })
        .collect();
    QmlProbe::write_file(
        "TextWeights.qml",
        &format!(
            r#"import QtQuick
import QtQuick.Controls as QQC2
import app.tesseratiling.tessera
QQC2.ApplicationWindow {{
    id: frame
    objectName: "weights"
    width: 700; height: 600; visible: true
    property bool compact: false
    readonly property var fresh: JSON.parse(StyleCatalog.styleValues(JSON.stringify(Translation.units)))
    {read}
    Component.onCompleted: {{ Ui.host = frame; Bus.attach(); }}
    Column {{
        width: parent.width
        GroupHeading {{ objectName: "group"; width: parent.width; title: "Group" }}
        Keycap {{
            objectName: "cap"; text: "K"
            cap: ({{ textPercent: 85, paddingInline: 7, paddingBlock: 2, radius: 5, borderWidth: 1, bottomBorderWidth: 2 }})
        }}
        FormDelegateCollapsible {{ objectName: "fold"; width: parent.width; label: "Fold" }}
        FormRow {{ name: "card-row"; width: parent.width; card: true; label: "Card" }}
        FormRow {{ name: "form-row"; width: parent.width; label: "Form" }}
        FormRow {{ name: "stacked-row"; width: parent.width; stacked: true; label: "Stacked" }}
    }}
}}
"#
        ),
    )
}

crate::support::qt_tests! {
    /// A heading that asks for no weight arrives with the one the core resolves for its level
    /// and its look; any other node arrives with its own.
    fn the_json_of_a_heading_carries_the_weight_the_core_resolves() {
        let drawn = DrawnValues::for_design(Design::Kde);
        let root = NodeId::root(Surface::Preferences).child("page");
        let titled = |name, look| {
            TreeNode::new(root.child(name), NodeKind::Group)
                .with_text(TextRef::verbatim("Title"))
                .with_look(look)
        };
        let page = TreeNode::new(root.clone(), NodeKind::Page).with_children([
            titled("group", Look::Headed).with_heading(HeadingLevel::Two),
            titled("form", Look::FormHeading).with_heading(HeadingLevel::Three),
            titled("own", Look::Headed)
                .with_heading(HeadingLevel::Two)
                .with_layout(LayoutSpec { weight: Weight::Bold, ..LayoutSpec::of(NodeKind::Group) }),
            titled("plain", Look::Headed),
        ]);
        let tree = Tree::new(page).expect("the tree builds");
        let mut realizer = Realizer::new(QtFactory::new(Rc::new(|_| {})));
        realizer
            .realize(&tree, &drawn, &Localizer::with_locale("en"), Placement::Containers)
            .expect("the tree realizes");
        for (name, weight) in [
            ("group", drawn.group_heading_weight),
            ("form", drawn.rules.form_heading_weight),
            ("own", Weight::Bold),
            ("plain", Weight::Regular),
        ] {
            let node = tree.get(&root.child(name)).expect("the tree holds the node");
            let json = node_json(realizer.factory(), node).expect("the node has a peer");
            assert_eq!(json["weight"], weight.css(), "{name}");
        }
    }

    /// The weights of the words with no node travel with the style values, and each component
    /// draws the one that belongs to it.
    fn the_words_without_a_node_take_the_drawn_weights() {
        let drawn = DrawnValues::for_design(Design::Kde);
        let probe = drawn_weights_probe();
        let open = OpenWindow::builder().locale("en").drawn(drawn).open_at(&probe.url);
        support::settle();
        for ((name, object), weight) in DRAWN.into_iter().zip([
            drawn.group_heading_weight,
            drawn.keycap.weight,
            drawn.weights.fold_title,
            drawn.weights.row_title,
            drawn.weights.form_row_title,
            drawn.weights.stacked_row_title,
        ]) {
            assert_eq!(open.text("weights", &format!("fresh_{name}")), weight.css().to_string(), "{name}");
            assert_eq!(
                open.text(object, "font.weight"),
                open.text("weights", &format!("used_{name}")),
                "{object}"
            );
        }
    }

    /// The headings of the rule editor have the weight of a form heading, as in their nodes.
    fn the_rule_editor_draws_its_headings_at_the_form_weight() {
        let page = Session::with(&[]).open();
        page.click("rules-new");
        let form = Weight::Heading.css().to_string();
        for object in ["rules-editor-when-title", "rules-editor-then-title"] {
            assert_eq!(page.text(object, "font.weight"), form, "{object}");
        }
    }

    /// The title of a band is semibold with lines under it or alone; the lines are regular.
    fn the_title_of_a_band_is_semibold_with_or_without_details() {
        let open = OpenWindow::builder()
            .edit(|model| {
                model.swap_offer = Some(SwapOfferRow {
                    id: "offer".to_owned(),
                    layout: "Wide".to_owned(),
                    conflict: "Music needs more room.".to_owned(),
                    outside_cycle: false,
                });
                model.swap_undo = Some(SwapUndoRow {
                    id: "before".to_owned(),
                    receipt: "Music and Messages swapped places.".to_owned(),
                });
            })
            .open();
        open.show(SectionId::Layouts);
        for (line, weight) in [
            ("layouts-swap-offer-line-0", Weight::Semibold),
            ("layouts-swap-offer-line-1", Weight::Regular),
            ("layouts-swap-undo-line-0", Weight::Semibold),
        ] {
            assert_eq!(open.text(line, "font.weight"), weight.css().to_string(), "{line}");
        }
        assert_ne!(
            open.text("layouts-swap-offer-line-1", "color"),
            open.text("layouts-swap-offer-line-0", "color"),
            "the details of an offer are muted"
        );
    }

    /// The band over the shortcuts is one warning: a semibold title and a regular text in it.
    fn the_band_over_the_shortcuts_has_a_title_and_a_text() {
        let open = OpenWindow::builder()
            .edit(|model| model.shortcuts.registration = ShortcutRegistration::NotRegistered)
            .open();
        open.show(SectionId::Shortcuts);
        support::settle();
        let message = "shortcuts-conflicts-message";
        assert_eq!(open.text(message, "visible"), "true");
        assert_eq!(open.text(message, "type"), "2", "Kirigami.MessageType.Warning");
        let [_, top, _, height] = open.root.item_rect(message).expect("the band is drawn");
        let mut end = top;
        for (line, id, weight) in [
            (0, "ui-shortcuts-not-registered-title", Weight::Semibold),
            (1, "ui-shortcuts-not-registered", Weight::Regular),
        ] {
            let line = format!("shortcuts-conflicts-line-{line}");
            assert_eq!(open.text(&line, "text"), open.state.text(id));
            assert_eq!(open.text(&line, "font.weight"), weight.css().to_string(), "{line}");
            let [_, y, _, h] = open.root.item_rect(&line).expect("the line is drawn");
            assert!(y >= end && y + h <= top + height, "{line} stands under the one before, in the band");
            end = y + h;
        }
        assert_eq!(
            open.text("shortcuts-conflicts-line-1", "color"),
            open.text("shortcuts-conflicts-line-0", "color"),
            "the text reads on the tint of a warning"
        );
    }

    /// "Where to use" draws the names of its monitors semibold and the names of its areas bold.
    fn the_where_table_emphasizes_its_names() {
        let open = OpenWindow::builder()
            .edit(|model| {
                model.outputs = vec!["DP-2".to_owned(), "DP-0".to_owned()];
                model.arrangement = ArrangementChoice::IndependentPerOutput;
                model.per_workspace_layouts = false;
            })
            .open();
        open.show(SectionId::Layouts);
        assert!(support::until(|| open.root.type_of("layouts-where-column-DP-2").is_some()));
        for (object, weight) in [
            ("layouts-where-column-DP-2", Weight::Semibold),
            ("layouts-where-column-DP-0", Weight::Semibold),
            ("layouts-where-area-tiling.layout", Weight::Bold),
        ] {
            assert_eq!(open.text(object, "font.weight"), weight.css().to_string(), "{object}");
        }
    }
}
