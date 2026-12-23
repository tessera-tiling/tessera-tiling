// SPDX-License-Identifier: GPL-3.0-or-later
//! The help of a row wraps after its limit of characters, however wide the row is, and Tab
//! passes it.

use tessera_ui::preferences::pages::rows::{form_row, row_help};
use tessera_ui::toolkit::layout::{Axis, LayoutSpec};

use super::*;

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_long_help_wraps_at_its_limit_in_a_wide_row() {
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let app = application();
        let row = NodeId::root(Surface::Preferences).child("row");
        let help = row.child("copy").child("help");
        let laid_out = |text: String| {
            let title = TreeNode::new(row.child("copy").child("title"), NodeKind::Info)
                .with_text(TextRef::verbatim("Title"));
            let copy = [title, row_help(help.clone(), TextRef::verbatim(text))];
            let switch = TreeNode::new(row.child("switch"), NodeKind::Switch);
            let tree =
                Tree::new(form_row(row.clone(), copy, [switch])).expect("the ids are unique");
            let mut realizer = realizer(&app);
            realize(&mut realizer, &tree, "en");
            let widget = realizer.factory().native(&row).expect("the row");
            let height = widget.measure(gtk4::Orientation::Vertical, 1200).1;
            widget.allocate(1200, height, -1, None);
            let label = realizer.factory().native(&help).expect("the help");
            let limit = label.measure(gtk4::Orientation::Horizontal, -1).1;
            (height, label.width(), limit)
        };

        let (one_line, ..) = laid_out("word".to_owned());
        let (height, width, limit) = laid_out("word ".repeat(20).trim_end().to_owned());
        assert!(
            width <= limit,
            "the help is {width} wide, its limit is {limit}"
        );
        assert!(height > one_line, "the row grows with the second line");
    });
}

/// A `GtkFlowBox` and a `GtkListBox` keep Tab on a child whose next sibling cannot take the focus.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn tab_passes_a_limited_help_between_two_buttons() {
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let app = application();
        let page = NodeId::root(Surface::Preferences).child("page");
        let group = page.child("group");
        let button = |name| {
            TreeNode::new(group.child(name), NodeKind::Button).with_text(TextRef::verbatim(name))
        };
        // A titled group of rows is a framed list; a group that wraps is a flow box.
        let reaches_the_last = |axis, wrap, title| {
            let tree = Tree::new(
                TreeNode::new(page.clone(), NodeKind::Group).with_child(
                    TreeNode::new(group.clone(), NodeKind::Group)
                        .with_text(TextRef::verbatim(title))
                        .with_layout(LayoutSpec {
                            axis,
                            wrap,
                            ..LayoutSpec::of(NodeKind::Group)
                        })
                        .with_children([
                            button("first"),
                            row_help(group.child("help"), TextRef::verbatim("Help")),
                            button("last"),
                        ]),
                ),
            )
            .expect("the ids are unique");
            let mut realizer = realizer(&app);
            realize(&mut realizer, &tree, "en");
            let native = |id: &NodeId| realizer.factory().native(id).expect("a peer");
            let last = native(&group.child("last"));
            let window = gtk4::Window::new();
            window.set_child(Some(&native(&page)));
            window.present();
            support::settle();
            assert!(native(&group.child("first")).grab_focus());
            let reached = (0..4).any(|_| {
                window.child_focus(gtk4::DirectionType::TabForward);
                gtk4::prelude::RootExt::focus(&window).as_ref() == Some(&last)
            });
            let held = |kind: gtk4::glib::Type| last.ancestor(kind).map_or("", |_| kind.name());
            let holder = [
                held(gtk4::FlowBoxChild::static_type()),
                held(gtk4::ListBoxRow::static_type()),
            ]
            .concat();
            window.destroy();
            (holder, reached)
        };

        assert_eq!(
            [
                reaches_the_last(Axis::Horizontal, true, ""),
                reaches_the_last(Axis::Vertical, false, "Title"),
            ],
            [
                ("GtkFlowBoxChild".to_owned(), true),
                ("GtkListBoxRow".to_owned(), true),
            ],
            "Tab reaches the last button"
        );
    });
}
