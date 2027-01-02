// SPDX-License-Identifier: GPL-3.0-or-later
use super::{PressEdit, row_keyboard_activation};
use crate::toolkit::component::{Look, NodeKind, Symbol, TreeNode};
use crate::toolkit::focus_ring::{Ringed, row_outline};
use crate::toolkit::id::{NodeId, Surface};
use tessera_ui_test_support::assert_eq;

#[rstest::rstest]
#[case::cycle(
    NodeKind::ListRow,
    Look::CycleRow,
    Some(PressEdit::Press),
    Some(Ringed::ListRow)
)]
#[case::plain_row(NodeKind::ListRow, Look::Plain, None, None)]
#[case::rule_row(NodeKind::ListRow, Look::RuleRow, None, None)]
#[case::navigation(NodeKind::NavItem, Look::Plain, None, Some(Ringed::ListRow))]
#[case::group_is_not_a_cycle_control(NodeKind::Group, Look::CycleRow, None, None)]
#[case::switch(NodeKind::Switch, Look::Plain, None, None)]
#[case::button(NodeKind::Button, Look::Plain, None, None)]
fn row_keyboard_classification(
    #[case] kind: NodeKind,
    #[case] look: Look,
    #[case] activation: Option<PressEdit>,
    #[case] outline: Option<Ringed>,
) {
    assert_eq!(
        row_keyboard_activation(kind, look),
        activation,
        "row keyboard activation"
    );
    assert_eq!(row_outline(kind, look), outline, "row outline class");
}

#[rstest::fixture]
fn cycle() -> TreeNode {
    let id = NodeId::root(Surface::Preferences).keyed("card", "tall");
    TreeNode::new(id.clone(), NodeKind::ListRow)
        .with_look(Look::CycleRow)
        .with_child(TreeNode::new(id.child("grip"), NodeKind::Diagram).with_decorative(true))
        .with_child(TreeNode::new(id.child("preview"), NodeKind::Preview))
        .with_child(
            TreeNode::new(id.child("copy"), NodeKind::Group)
                .with_child(TreeNode::new(id.child("name"), NodeKind::Info)),
        )
}

#[rstest::rstest]
fn row_keyboard_target_is_the_real_cycle_row(cycle: TreeNode) {
    assert_eq!(cycle.focus_target(&cycle.id), Some(cycle.id.clone()));
}

#[rstest::rstest]
fn row_keyboard_target_from_a_container_reaches_the_cycle_before_the_next_button(cycle: TreeNode) {
    let root = NodeId::root(Surface::Preferences);
    let row = cycle.id.clone();
    let tree = TreeNode::new(root.clone(), NodeKind::Group)
        .with_child(cycle)
        .with_child(TreeNode::new(root.child("next"), NodeKind::Button));
    assert_eq!(
        tree.focus_target(&root),
        Some(row),
        "container reaches the cycle keyboard control"
    );
}

#[rstest::rstest]
#[case::plain(Look::Plain)]
#[case::rule(Look::RuleRow)]
fn row_keyboard_preserves_other_list_row_targets(#[case] look: Look) {
    let id = NodeId::root(Surface::Preferences).child("row");
    let control = id.child("control");
    let child = if look == Look::RuleRow {
        TreeNode::new(control.clone(), NodeKind::Button).with_symbol(Symbol::Edit)
    } else {
        TreeNode::new(control.clone(), NodeKind::Switch)
    };
    let tree = TreeNode::new(id.clone(), NodeKind::ListRow)
        .with_look(look)
        .with_child(child);
    assert_eq!(tree.focus_target(&id), Some(control));
}

#[rstest::rstest]
#[case::plain(Look::Plain)]
#[case::rule(Look::RuleRow)]
fn row_keyboard_inert_rows_do_not_intercept_the_next_control(#[case] look: Look) {
    let root = NodeId::root(Surface::Preferences);
    let row = root.child("row");
    let next = root.child("next");
    let tree = TreeNode::new(root.clone(), NodeKind::Group)
        .with_child(
            TreeNode::new(row.clone(), NodeKind::ListRow)
                .with_look(look)
                .with_child(TreeNode::new(row.child("copy"), NodeKind::Info)),
        )
        .with_child(TreeNode::new(next.clone(), NodeKind::Button));
    assert_eq!(
        tree.focus_target(&root),
        Some(next),
        "an inert row does not become a keyboard stop"
    );
}
