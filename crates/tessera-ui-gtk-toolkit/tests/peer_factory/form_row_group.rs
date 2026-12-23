// SPDX-License-Identifier: GPL-3.0-or-later
//! A group that is a row of a card (`.row.stack`) has the hairline and the pad of the rows
//! beside it, not the ones of a line of actions.

use tessera_ui::toolkit::component::Look;
use tessera_ui::toolkit::layout::LayoutSpec;

use super::*;

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_group_that_is_a_row_is_ruled_like_a_row() {
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let app = application();
        let card = NodeId::root(Surface::Preferences).child("card");
        let ruled = |id: NodeId, kind| {
            TreeNode::new(id, kind)
                .with_look(Look::FormRow)
                .with_layout(LayoutSpec {
                    divider: true,
                    ..LayoutSpec::of(kind)
                })
        };
        let (first, row, group) = (card.child("first"), card.child("row"), card.child("group"));
        let tree = Tree::new(TreeNode::new(card.clone(), NodeKind::Card).with_children([
            TreeNode::new(first, NodeKind::ListRow),
            ruled(row.clone(), NodeKind::ListRow),
            ruled(group.clone(), NodeKind::Group),
        ]))
        .expect("the ids are unique");
        let mut realizer = realizer(&app);
        realize(&mut realizer, &tree, "en");
        let ruled = |id: &NodeId| {
            let widget = realizer.factory().native(id).expect("a peer");
            (
                widget.has_css_class("tessera-divided"),
                widget.has_css_class("tessera-actions-divided"),
            )
        };

        assert_eq!(ruled(&row), (true, false));
        assert_eq!(ruled(&group), ruled(&row));
    });
}

/// The title of a group that is a row stands inside the pad of the row, over its lines.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_title_of_a_group_that_is_a_row_stands_inside_its_pad() {
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let app = application();
        let card = NodeId::root(Surface::Preferences).child("card");
        let group = card.child("group");
        let tree = Tree::new(
            TreeNode::new(card.clone(), NodeKind::Card).with_child(
                TreeNode::new(group.clone(), NodeKind::Group)
                    .with_look(Look::FormRow)
                    .with_text(TextRef::verbatim("Title"))
                    .with_child(
                        TreeNode::new(group.child("line"), NodeKind::Note)
                            .with_text(TextRef::verbatim("Line")),
                    ),
            ),
        )
        .expect("the ids are unique");
        let mut realizer = realizer(&app);
        realize(&mut realizer, &tree, "en");
        let root = realizer.factory().native(&group).expect("the group");
        let title = root.first_child().expect("the title");
        let lines = title.next_sibling().expect("the lines");
        let pad = i32::try_from(GnomeHig.spacing(Spacing::RowPadV)).expect("a small pad");
        assert_eq!((title.margin_top(), lines.margin_top()), (pad, 0));
        assert_eq!(lines.margin_bottom(), pad);
    });
}
