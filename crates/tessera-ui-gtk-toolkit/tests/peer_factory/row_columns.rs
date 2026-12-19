// SPDX-License-Identifier: GPL-3.0-or-later
//! Rows that declare the same `Columns` (the "Where to use" matrix, `.matrix .mrow`) line up:
//! the title column is as wide in every row, whatever its title asks, and in a row with no
//! title (the head) it stays empty; each part takes an equal share of the rest.

use gtk4::prelude::*;
use tessera_i18n::Localizer;
use tessera_ui::toolkit::component::{NodeKind, TextRef, Tree, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::layout::{Columns, LayoutSpec, SizeRule};
use tessera_ui::toolkit::realize::{Placement, Realizer};
use tessera_ui_gtk_toolkit::peers::GtkFactory;

use crate::support;

const COLUMNS: Columns = Columns {
    least: 120,
    title: 10,
    part: 10,
};

fn row(table: &NodeId, key: &'static str, title: Option<tessera_i18n::Message>) -> TreeNode {
    let id = table.child(key);
    let node = TreeNode::new(id.clone(), NodeKind::ListRow).with_layout(LayoutSpec {
        columns: Some(COLUMNS),
        ..LayoutSpec::of(NodeKind::ListRow)
    });
    let node = match title {
        Some(title) => node.with_text(TextRef::new(title)),
        None => node,
    };
    node.with_children(["a", "b"].map(|part| {
        TreeNode::new(id.child(part), NodeKind::Info)
            .with_text(TextRef::new(tessera_i18n::ids::UI_AREAS_SEARCH))
            .with_layout(LayoutSpec {
                size: SizeRule::Fill,
                ..LayoutSpec::of(NodeKind::Info)
            })
    }))
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn rows_with_the_same_columns_line_up_whatever_their_titles() {
    gtk4::test_synced(|| {
        let app = support::application("app.tesseratiling.test.peerFactory.rowColumns");
        let window = NodeId::root(Surface::Preferences).child("window");
        let table = window.child("table");
        let tree = Tree::new(
            TreeNode::new(window, NodeKind::Window)
                .with_text(TextRef::new(tessera_i18n::ids::UI_PREFERENCES_TITLE))
                .with_child(
                    TreeNode::new(table.clone(), NodeKind::Group)
                        .with_child(row(&table, "head", None))
                        .with_child(row(
                            &table,
                            "short",
                            Some(tessera_i18n::ids::UI_AREAS_SEARCH),
                        ))
                        .with_child(row(
                            &table,
                            "long",
                            Some(tessera_i18n::ids::UI_PREFERENCES_TITLE),
                        )),
                ),
        )
        .expect("ids are unique and nested");
        let mut realizer = Realizer::new(GtkFactory::new(
            &app,
            std::rc::Rc::new(Localizer::with_locale("en")),
            std::rc::Rc::new(|_| {}),
        ));
        realizer
            .realize(
                &tree,
                &DrawnValues::DEFAULT,
                &Localizer::with_locale("en"),
                Placement::Containers,
            )
            .expect("the tree realizes");
        let native = |id: &NodeId| realizer.factory().native(id).expect("a peer");
        let toplevel = native(&table)
            .root()
            .and_downcast::<gtk4::Window>()
            .expect("a window");
        toplevel.set_default_size(800, 300);
        toplevel.present();
        support::settle_layout();
        // The start and width of a part of a row, in the window.
        let part = |key: &'static str, part: &'static str| {
            let widget = native(&table.child(key).child(part));
            let at = widget
                .compute_point(&toplevel, &gtk4::graphene::Point::zero())
                .expect("the part is in the window");
            (at.x().round() as i32, widget.width())
        };
        for column in ["a", "b"] {
            let head = part("head", column);
            for key in ["short", "long"] {
                let cell = part(key, column);
                assert!(
                    (cell.0 - head.0).abs() <= 1,
                    "column {column} of row {key} starts at {} under its head at {}",
                    cell.0,
                    head.0
                );
            }
        }
        let (a, b) = (part("short", "a"), part("short", "b"));
        assert!(
            (a.1 - b.1).abs() <= 1,
            "the parts share the rest equally: {} and {}",
            a.1,
            b.1
        );
        assert!(
            a.0 >= i32::try_from(COLUMNS.least).expect("small"),
            "the title column is never under its least width: the first part starts at {}",
            a.0
        );
    });
}
