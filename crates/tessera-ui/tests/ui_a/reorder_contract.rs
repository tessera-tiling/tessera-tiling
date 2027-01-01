// SPDX-License-Identifier: GPL-3.0-or-later
use std::iter::once;
use tessera_ui::preferences::{
    OrderArrow,
    chord::{ChordMods, NamedKey},
    edit::Edit,
};
use tessera_ui::toolkit::{
    component::{Look, NodeKind, NodeState, TreeNode},
    event::reorder::*,
    id::{NodeId, Surface},
};

fn row(name: &'static str) -> NodeId {
    NodeId::root(Surface::Preferences).child(name)
}

#[test]
fn order_chords_keep_each_native_keyboard_contract() {
    let alt = ChordMods {
        alt: true,
        ..ChordMods::default()
    };
    let alt_shift = ChordMods { shift: true, ..alt };
    assert_eq!(
        order_arrow(NamedKey::Up, alt, DirectionalOrder::Vertical),
        Some(OrderArrow::Up)
    );
    assert_eq!(
        order_arrow(NamedKey::Down, alt, DirectionalOrder::Vertical),
        Some(OrderArrow::Down)
    );
    assert_eq!(
        order_arrow(
            NamedKey::Up,
            ChordMods::default(),
            DirectionalOrder::Vertical
        ),
        None
    );
    assert_eq!(
        order_arrow(NamedKey::Left, alt, DirectionalOrder::Vertical),
        None
    );
    assert_eq!(
        order_arrow(NamedKey::Down, alt_shift, DirectionalOrder::Vertical),
        None
    );
    assert_eq!(
        order_arrow(NamedKey::Left, alt_shift, DirectionalOrder::AnyArrow),
        Some(OrderArrow::Up)
    );
    assert_eq!(
        order_arrow(NamedKey::Right, alt_shift, DirectionalOrder::AnyArrow),
        Some(OrderArrow::Down)
    );
    let shown =
        |look| DirectionalOrder::of(&TreeNode::new(row("row"), NodeKind::ListRow).with_look(look));
    assert!(shown(Look::RuleRow) == DirectionalOrder::Vertical);
    assert!(shown(Look::CycleRow) == DirectionalOrder::AnyArrow);
    assert!(activates_focused_row(true, NamedKey::Return));
    assert!(activates_focused_row(true, NamedKey::Space));
    assert!(!activates_focused_row(false, NamedKey::Space));
    assert!(!activates_focused_row(true, NamedKey::Tab));
}

#[test]
fn drag_marks_the_source_edge_and_cancellation_leaves_no_drop() {
    let (a, b, c) = (row("a"), row("b"), row("c"));
    let mut drag = None;
    RowDrag::step(&mut drag, Drag::Grab(a.clone()));
    RowDrag::step(&mut drag, Drag::Over(a.clone()));
    assert_eq!(drag.as_ref().and_then(RowDrag::target), None);
    assert_eq!(RowDrag::end(&mut drag, DragEnd::Drop), None);

    RowDrag::step(&mut drag, Drag::Grab(a.clone()));
    RowDrag::step(&mut drag, Drag::Over(b.clone()));
    RowDrag::step(&mut drag, Drag::Over(c.clone()));
    RowDrag::step(&mut drag, Drag::Out(b));
    assert_eq!(drag.as_ref().and_then(RowDrag::target), Some(&c));
    assert_eq!(drop_edge(2, 0), DropEdge::Bottom);
    assert_eq!(drop_edge(0, 2), DropEdge::Top);
    assert_eq!(drop_edge(2, 2), DropEdge::Bottom);
    assert_eq!(RowDrag::end(&mut drag, DragEnd::Leave), None);
    assert_eq!(RowDrag::end(&mut drag, DragEnd::Drop), None);

    RowDrag::step(&mut drag, Drag::Grab(a.clone()));
    RowDrag::step(&mut drag, Drag::Over(c.clone()));
    let mut another = drag.clone();
    assert!(RowDrag::escape([&mut drag, &mut another]));
    assert_eq!(RowDrag::end(&mut drag, DragEnd::Drop), None);
    assert_eq!(RowDrag::end(&mut another, DragEnd::Drop), None);
    assert!(!RowDrag::escape(once(&mut drag)));
    RowDrag::step(&mut drag, Drag::Grab(a.clone()));
    RowDrag::step(&mut drag, Drag::Over(c.clone()));
    assert_eq!(RowDrag::end(&mut drag, DragEnd::Drop), Some((a, c)));
}

#[test]
fn rule_reorder_refuses_self_other_groups_and_rows_without_both_controls() {
    assert!(accepts_rule_drop(false, "areas", "areas", true, true));
    assert!(!accepts_rule_drop(true, "areas", "areas", true, true));
    assert!(!accepts_rule_drop(false, "exceptions", "areas", true, true));
    assert!(!accepts_rule_drop(false, "areas", "areas", false, true));
    assert!(!accepts_rule_drop(false, "areas", "areas", true, false));
    assert!(uses_order_keycaps("areas", true));
    assert!(!uses_order_keycaps("exceptions", true));
    assert!(!uses_order_keycaps("areas", false));
    assert_eq!(
        order_keycap_tail(&["heading", "Alt", "Up"]),
        Some(&["Alt", "Up"][..])
    );
    assert_eq!(
        unordered_move_space(false, true, 20.5, 3.0),
        Some((44.0, 1.0))
    );
    assert!(unordered_move_space(true, true, 20.5, 3.0).is_none());
    assert!(unordered_move_space(false, false, 20.5, 3.0).is_none());
}

#[test]
fn cycle_selection_and_drop_targets_follow_the_declared_rows_and_cards() {
    let a = TreeNode::new(row("a"), NodeKind::ListRow).with_look(Look::CycleRow);
    let mut b = TreeNode::new(row("b"), NodeKind::ListRow);
    b.state = NodeState::Checked(true);
    let mut c = TreeNode::new(row("c"), NodeKind::ListRow).with_look(Look::CycleRow);
    c.state = NodeState::Checked(true);
    assert!(selects_cycle_row(Some(&a)));
    assert!(!selects_cycle_row(Some(&b)));
    assert!(!selects_cycle_row(None));
    assert_eq!(checked_order_row(&[&a, &b, &c]), Some(1));
    assert_eq!(
        cycle_selection(&[a.id, b.id.clone()], Some(1)),
        Some((b.id, Edit::Press))
    );
    assert_eq!(cycle_selection(&[], Some(0)), None);
    let card = |id, look| TreeNode::new(id, NodeKind::Card).with_look(look);
    assert!(accepts_window_drop(&card(
        row("board").keyed("card", "desk"),
        Look::AreaCard
    )));
    assert!(!accepts_window_drop(&card(row("board"), Look::AreaCard)));
    assert!(accepts_window_drop(&card(
        row("board").keyed("card", "desk"),
        Look::Plain
    )));
    assert!(!accepts_window_drop(&card(
        row("board").keyed("card", "desk"),
        Look::CatalogCard
    )));
    assert!(accepts_layout_drop(false, true));
    assert!(!accepts_layout_drop(true, true));
    assert!(!accepts_layout_drop(false, false));
    assert_eq!(unmeasured_board_columns(680), 1);
    assert_eq!(unmeasured_board_columns(681), 2);
}
