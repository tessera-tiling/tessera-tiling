// SPDX-License-Identifier: GPL-3.0-or-later
//! The overlays take their placement from their node: where a question puts its buttons, where
//! its body wraps, and where a sheet and a toast sit over the window. The library only
//! translates what the node declares, so a node that declares another thing shows another thing.

use std::rc::Rc;

use gtk4::prelude::*;
use tessera_i18n::Localizer;
use tessera_ui::preferences::pages::dialogs::{QuestionContent, question};
use tessera_ui::toolkit::component::{NodeKind, TextRef, Tree, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::layout::{Align, Anchor, EdgeGap, LayoutSpec, TranslationTable};
use tessera_ui::toolkit::names::Measure;
use tessera_ui::toolkit::realize::{Placement, Realizer};
use tessera_ui_gtk_toolkit::peers::GtkFactory;
use tessera_ui_tables::gtk::GnomeHig;

use crate::support;

/// `child` under a window, realized, and the factory that made it.
fn realized(id: &str, child: TreeNode) -> (Realizer<GtkFactory>, NodeId) {
    let app = support::application(format!("app.tesseratiling.test.peerFactory.overlays.{id}"));
    let window = NodeId::root(Surface::Preferences).child("window");
    let tree = Tree::new(
        TreeNode::new(window, NodeKind::Window)
            .with_text(TextRef::new(tessera_i18n::ids::UI_PREFERENCES_TITLE))
            .with_child(child.clone()),
    )
    .expect("a window with one overlay");
    let localizer = Localizer::with_locale("en");
    let mut realizer = Realizer::new(GtkFactory::new(
        &app,
        Rc::new(Localizer::with_locale("en")),
        Rc::new(|_| {}),
    ));
    realizer
        .realize(
            &tree,
            &DrawnValues::DEFAULT,
            &localizer,
            Placement::Containers,
        )
        .expect("the tree realizes");
    support::settle();
    (realizer, child.id)
}

fn asking(window: &NodeId) -> TreeNode {
    question(
        window,
        "ask",
        QuestionContent {
            title: TextRef::new(tessera_i18n::ids::UI_RESET_LAYOUTS_CONFIRM_TITLE),
            body: TextRef::new(tessera_i18n::ids::UI_RESET_LAYOUTS_CONFIRM_BODY),
            confirm: TextRef::new(tessera_i18n::ids::UI_RESET_LAYOUTS_CONFIRM),
            cancel: TextRef::new(tessera_i18n::ids::UI_RESET_LAYOUTS_CANCEL),
            destructive: false,
        },
    )
}

fn window() -> NodeId {
    NodeId::root(Surface::Preferences).child("window")
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_question_puts_its_buttons_where_the_node_says() {
    gtk4::test_synced(|| {
        for (id, buttons) in [("end", Align::End), ("start", Align::Start)] {
            let mut node = asking(&window());
            node.layout.buttons = Some(buttons);
            let (realizer, question) = realized(&format!("buttons.{id}"), node);
            let line = realizer
                .factory()
                .native(&question.child("cancel"))
                .and_then(|button| button.parent())
                .expect("the buttons share one line");
            let want = match buttons {
                Align::End => gtk4::Align::End,
                _ => gtk4::Align::Start,
            };
            assert_eq!(
                line.halign(),
                want,
                "the line of buttons sits at {buttons:?}"
            );
        }
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_body_of_a_question_wraps_at_the_characters_the_node_names() {
    gtk4::test_synced(|| {
        let (realizer, question) = realized("body", asking(&window()));
        let body = realizer
            .factory()
            .native(&question.child("body"))
            .and_downcast::<gtk4::Label>()
            .expect("the body is a label");
        assert_eq!(
            body.max_width_chars(),
            i32::try_from(GnomeHig.metric(Measure::DescriptionChars)).expect("a count"),
            "the body wraps after the characters of a description"
        );

        let mut free = asking(&window());
        free.children[0].layout.wrap_at = None;
        let (realizer, question) = realized("body-free", free);
        let body = realizer
            .factory()
            .native(&question.child("body"))
            .and_downcast::<gtk4::Label>()
            .expect("the body is a label");
        assert_eq!(
            body.max_width_chars(),
            -1,
            "a text that names no wrap keeps none"
        );
    });
}

fn overlay(kind: NodeKind, key: &'static str, layout: LayoutSpec) -> TreeNode {
    TreeNode::new(window().keyed(key, "x"), kind)
        .with_text(TextRef::new(tessera_i18n::ids::UI_TOAST_TILING_ON))
        .with_layout(layout)
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_sheet_sits_where_its_anchor_says() {
    gtk4::test_synced(|| {
        let centred = LayoutSpec::of(NodeKind::Sheet);
        assert_eq!(centred.anchor, Some(Anchor::Center));
        let free = LayoutSpec {
            anchor: None,
            ..centred
        };
        for (id, layout, want) in [
            ("centred", centred, gtk4::Align::Center),
            ("free", free, gtk4::Align::Fill),
        ] {
            let (realizer, sheet) = realized(
                &format!("sheet.{id}"),
                overlay(NodeKind::Sheet, "sheet", layout),
            );
            let root = realizer.factory().native(&sheet).expect("the sheet layer");
            assert_eq!(
                (root.halign(), root.valign()),
                (want, want),
                "{id}: the sheet layer follows its anchor"
            );
        }
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_toast_sits_where_its_anchor_says() {
    gtk4::test_synced(|| {
        let at_the_edge = LayoutSpec::of(NodeKind::Toast);
        assert_eq!(
            at_the_edge.anchor,
            Some(Anchor::BottomCenter(EdgeGap::Toast))
        );
        let centred = LayoutSpec {
            anchor: Some(Anchor::Center),
            ..at_the_edge
        };
        let (realizer, toast) =
            realized("toast.edge", overlay(NodeKind::Toast, "toast", at_the_edge));
        let widget = realizer.factory().native(&toast).expect("the toast");
        assert_eq!(
            (widget.halign(), widget.valign(), widget.margin_bottom()),
            (
                gtk4::Align::Center,
                gtk4::Align::End,
                i32::try_from(DrawnValues::DEFAULT.toast.edge_gap).expect("a distance")
            ),
            "against the bottom edge, the distance the drawn values name"
        );
        let (realizer, toast) =
            realized("toast.centre", overlay(NodeKind::Toast, "toast", centred));
        let widget = realizer.factory().native(&toast).expect("the toast");
        assert_eq!(
            (widget.valign(), widget.margin_bottom()),
            (gtk4::Align::Center, 0),
            "a toast anchored at the centre sits there, with no edge gap"
        );
    });
}
