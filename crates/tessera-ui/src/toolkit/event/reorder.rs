// SPDX-License-Identifier: GPL-3.0-or-later
//! Input and presentation decisions shared by reorderable rows and cards.
use crate::preferences::{
    OrderArrow,
    chord::{ChordMods, NamedKey},
    edit::Edit,
};
use crate::toolkit::{
    component::{Look, NodeKind, NodeState, Tree, TreeNode},
    id::NodeId,
    layout::WindowSpec,
};

pub const INITIAL_BOARD_COLUMNS: u32 = 2;

pub const fn unmeasured_board_columns(width: u32) -> u32 {
    if WindowSpec::PREFERENCES.is_compact(width) {
        1
    } else {
        INITIAL_BOARD_COLUMNS
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum DirectionalOrder {
    /// Alt alone, with Up or Down.
    Vertical,
    /// Any chord containing Alt, with either horizontal or vertical arrows.
    AnyArrow,
}

impl DirectionalOrder {
    /// The arrows that move what `node` shows on a system that takes [`Self::AnyArrow`] for a
    /// layout. A rule moves only by the keys its page names.
    pub fn of(node: &TreeNode) -> Self {
        if node.look == Look::RuleRow {
            Self::Vertical
        } else {
            Self::AnyArrow
        }
    }
}

pub fn order_arrow(
    key: NamedKey,
    mods: ChordMods,
    ability: DirectionalOrder,
) -> Option<OrderArrow> {
    let any_arrow = ability == DirectionalOrder::AnyArrow;
    if !mods.alt || !any_arrow && (mods.control || mods.shift || mods.super_key) {
        return None;
    }
    match key {
        NamedKey::Up => Some(OrderArrow::Up),
        NamedKey::Down => Some(OrderArrow::Down),
        NamedKey::Left if any_arrow => Some(OrderArrow::Up),
        NamedKey::Right if any_arrow => Some(OrderArrow::Down),
        _ => None,
    }
}

pub const fn activates_focused_row(focused: bool, key: NamedKey) -> bool {
    focused && matches!(key, NamedKey::Return | NamedKey::Space)
}

/// The rows of `tree` the reader puts in order: a window hands Alt and an arrow on one of them, or
/// on a control in it, to the core.
pub fn ordered_rows(tree: &Tree) -> impl Iterator<Item = &TreeNode> {
    tree.nodes()
        .filter(|node| node.kind == NodeKind::List && node.reorderable)
        .flat_map(|list| &list.children)
        .filter(|row| row.kind == NodeKind::ListRow)
}

/// The tree declares a two-part hint; GTK draws them together and suppresses the latter peer.
pub fn combined_order_hint(page: &NodeId) -> (NodeId, NodeId) {
    let hint = page.child("areas").child("hint");
    (hint.child("sentence"), hint.child("more"))
}

#[derive(Clone, Debug, PartialEq)]
pub struct RowDrag {
    pub node: NodeId,
    pub over: Option<NodeId>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Drag {
    Grab(NodeId),
    Over(NodeId),
    Out(NodeId),
}

#[derive(Clone, Copy)]
pub enum DragEnd {
    Drop,
    Leave,
}

impl RowDrag {
    pub fn step(slot: &mut Option<Self>, step: Drag) {
        match step {
            Drag::Grab(node) => *slot = Some(Self { node, over: None }),
            Drag::Over(row) => {
                if let Some(drag) = slot {
                    drag.over = Some(row);
                }
            }
            Drag::Out(row) => {
                if let Some(drag) = slot
                    && drag.over.as_ref() == Some(&row)
                {
                    drag.over = None;
                }
            }
        }
    }

    pub fn target(&self) -> Option<&NodeId> {
        self.over.as_ref().filter(|onto| **onto != self.node)
    }

    pub fn end(slot: &mut Option<Self>, end: DragEnd) -> Option<(NodeId, NodeId)> {
        let drag = slot.take()?;
        match end {
            DragEnd::Leave => None,
            DragEnd::Drop => drag
                .over
                .filter(|onto| *onto != drag.node)
                .map(|onto| (drag.node, onto)),
        }
    }

    pub fn escape<'a>(slots: impl IntoIterator<Item = &'a mut Option<Self>>) -> bool {
        let mut consumed = false;
        for slot in slots {
            consumed |= slot.take().is_some();
        }
        consumed
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DropEdge {
    Top,
    Bottom,
}

pub const fn drop_edge(target: i64, source: i64) -> DropEdge {
    edge_from_order(target < source)
}

const fn edge_from_order(target_precedes_source: bool) -> DropEdge {
    if target_precedes_source {
        DropEdge::Top
    } else {
        DropEdge::Bottom
    }
}

pub fn sibling_drop_edge(
    same: bool,
    target_precedes_source: impl FnOnce() -> bool,
) -> Option<DropEdge> {
    accepts_layout_drop(same, true).then(|| edge_from_order(target_precedes_source()))
}

pub const fn accepts_layout_drop(same: bool, has_node: bool) -> bool {
    !same && has_node
}

pub fn accepts_rule_drop(
    same: bool,
    source_group: &str,
    target_group: &str,
    earlier: bool,
    later: bool,
) -> bool {
    !same && source_group == target_group && earlier && later
}

pub fn uses_order_keycaps(group: &str, has_hint: bool) -> bool {
    group == "areas" && has_hint
}

pub fn order_keycap_tail<T>(parts: &[T]) -> Option<&[T]> {
    parts.get(1..)
}

pub const ORDER_REASONS: [&str; 3] = ["only", "first", "last"];

pub fn unordered_move_space(
    has_order: bool,
    wide: bool,
    control: f64,
    gap: f64,
) -> Option<(f64, f64)> {
    (!has_order && wide).then_some((2.0 * control + gap, 1.0))
}

pub fn selects_cycle_row(first: Option<&TreeNode>) -> bool {
    first.is_some_and(|row| row.look == Look::CycleRow)
}

pub fn checked_order_row(rows: &[&TreeNode]) -> Option<usize> {
    rows.iter()
        .position(|row| row.state == NodeState::Checked(true))
}

pub fn cycle_selection(targets: &[NodeId], index: Option<usize>) -> Option<(NodeId, Edit)> {
    Some((targets.get(index?)?.clone(), Edit::Press))
}

pub fn accepts_window_drop(node: &TreeNode) -> bool {
    node.id.key("card").is_some() && (node.look == Look::AreaCard || !node.look.pressable_card())
}

/// Read the source and target of the single row move reported by a native list.
pub fn dragged<T: PartialEq>(before: &[T], after: &[T]) -> Option<(usize, usize)> {
    if before.len() != after.len() {
        return None;
    }
    let first = before.iter().zip(after).position(|(old, new)| old != new)?;
    let last = before.len()
        - 1
        - before
            .iter()
            .zip(after)
            .rev()
            .position(|(old, new)| old != new)?;
    let (rest, moved, from, onto) = if before[first] == after[last] {
        (&before[first + 1..=last], &before[first], first, last)
    } else {
        (&before[first..last], &before[last], last, first)
    };
    let changed = &after[first..=last];
    let matches = if from < onto {
        rest.iter().chain(std::iter::once(moved)).eq(changed)
    } else {
        std::iter::once(moved).chain(rest).eq(changed)
    };
    matches.then_some((from, onto))
}

#[cfg(test)]
mod tests;
