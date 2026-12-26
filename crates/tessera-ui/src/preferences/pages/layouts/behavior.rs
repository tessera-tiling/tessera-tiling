// SPDX-License-Identifier: GPL-3.0-or-later
//! The behavior cards of the Layouts page: new windows, main pane and placement steps.

use super::*;

/// The groups of the generic rows that belong in the behavior card, by their key: the rows of
/// new windows and of the limits.
pub(super) const BEHAVIOR_GROUPS: [&str; 2] = [
    tessera_i18n::ids::UI_SECTION_LAYOUTS_NEW_WINDOWS.as_str(),
    tessera_i18n::ids::UI_SECTION_LAYOUTS_CAPACITY.as_str(),
];

/// The stack of the behavior groups (`behavior/card`). Its children are the open behavior
/// groups. The id stays so peers that already name this node keep finding it; the node is not
/// a card.
pub fn behavior_card(page: &NodeId) -> NodeId {
    page.child("behavior").child("card")
}

/// The behavior groups of the Layouts page, in order. Each group stands directly under
/// [`behavior_card`]; a group of the generic rows keeps its key there (`card/group[id]`).
pub(super) fn behavior_groups(page: &NodeId) -> [NodeId; 3] {
    let card = behavior_card(page);
    [
        card.keyed("group", BEHAVIOR_GROUPS[0]),
        card.keyed("group", BEHAVIOR_GROUPS[1]),
        card.child("custom"),
    ]
}

/// The id the generic rows give the node `node` of the page `page`: a node of a behavior group
/// stands in the card of the behavior on the page and under the page in the rows
/// ([`super::super::rows::rows`]). Any other node keeps its id.
pub fn setting_of(page: &NodeId, node: &NodeId) -> NodeId {
    node.moved(&main_pane_card(page), &step_card(page))
        .or_else(|| node.moved(&behavior_card(page), page))
        .unwrap_or_else(|| node.clone())
}

/// The card of the resize step under the page `page`: the one setting of the main pane that is
/// not a property of the layout shown, at the end of the controls of the main pane in the card
/// of the layout shown.
pub fn main_pane_card(page: &NodeId) -> NodeId {
    knobs_id(page).child("step")
}

/// The card of the generic rows that holds the resize step: the new-windows group.
pub(super) fn step_card(page: &NodeId) -> NodeId {
    page.keyed("group", BEHAVIOR_GROUPS[0]).child("card")
}

/// The id the page gives the node `setting` of the generic rows: [`setting_of`] the other way.
pub fn placed(page: &NodeId, setting: &NodeId) -> NodeId {
    let step = step_card(page).keyed("row", ControlId::ResizeInterval.id());
    if let Some(moved) = setting.moved(
        &step,
        &main_pane_card(page).keyed("row", ControlId::ResizeInterval.id()),
    ) {
        return moved;
    }
    let card = behavior_card(page);
    BEHAVIOR_GROUPS
        .into_iter()
        .find_map(|group| setting.moved(&page.keyed("group", group), &card.keyed("group", group)))
        .unwrap_or_else(|| setting.clone())
}

/// The node `node` and every node under it, as they stand once the nodes under `from` move
/// under `to`: their ids and the ids they name.
pub(in crate::preferences::pages) fn move_under(node: &mut TreeNode, from: &NodeId, to: &NodeId) {
    let moved = |id: &NodeId| id.moved(from, to).unwrap_or_else(|| id.clone());
    node.id = moved(&node.id);
    for id in node.choices.iter_mut().chain(node.described_by.iter_mut()) {
        *id = moved(id);
    }
    for child in &mut node.children {
        move_under(child, from, to);
    }
}

/// The group `node` becomes an open behavior group at `id`. The list the generic rows drew
/// stays a card under the heading. Rows that stand in the group itself (the folder) keep the
/// heading gap on the first and no line above it.
pub(super) fn behavior_group(mut node: TreeNode, id: NodeId) -> TreeNode {
    let from = node.id.clone();
    move_under(&mut node, &from, &id);
    let capacity = id.key("group") == Some(BEHAVIOR_GROUPS[1]);
    for child in &mut node.children {
        if child.kind == NodeKind::Card {
            for row in &mut child.children {
                behavior_row(row, capacity);
            }
        } else {
            behavior_row(child, capacity);
        }
    }
    // The first part under the heading is the list, or its first row: no line above it.
    // A row there takes the heading gap; a flush card takes that gap from its own frame.
    if let Some(first) = node.children.first_mut() {
        if first.kind == NodeKind::Card {
            if let Some(row) = first.children.first_mut() {
                row.layout.divider = false;
            }
        } else {
            first.layout.divider = false;
            first.layout.lead = Some(Spacing::Heading);
        }
    }
    let text = node.text.take();
    let level = node.heading.take().unwrap_or(HeadingLevel::Two);
    node.kind = NodeKind::Group;
    // The title is its own node over the list (`.group>h3` beside `.list`). The toolkit's
    // titled stack glues a label to the card; this gap is the one under the title.
    node.layout = LayoutSpec {
        gap: Some(Spacing::Heading),
        ..LayoutSpec::of(NodeKind::Group)
    };
    node.summary = None;
    node.state = NodeState::None;
    if let Some(text) = text {
        node.children.insert(
            0,
            TreeNode::new(id.child("heading"), NodeKind::Group)
                .with_text(text)
                .with_heading(level)
                .with_look(Look::Headed),
        );
    }
    node
}

/// The row `row` of a behavior group. A limit (`capacity`) shows its number in the box alone
/// and keeps its box beside the title.
pub(super) fn behavior_row(row: &mut TreeNode, capacity: bool) {
    if row.kind != NodeKind::ListRow {
        return;
    }
    row.look = Look::FormRow;
    if capacity {
        number_fields(row);
    }
}

/// Every number under `node` that is the value of a row is a number field with its unit and no
/// slider beside it, as the Layouts page draws its sizes; its row keeps the field on its line.
pub(super) fn number_fields(node: &mut TreeNode) {
    if node.kind == NodeKind::ListRow {
        let unit_id = node.id.child("unit");
        let unit = node
            .children
            .iter()
            .find(|child| child.id == unit_id)
            .and_then(|child| child.text.clone());
        for control in &mut node.children {
            if control.kind == NodeKind::Number {
                control.box_only = true;
                // The unit stands beside the box in the row: the visible title names it, and
                // the unit describes it, so a reader still says it after the name.
                control.accessible_name = None;
                control.description = unit.clone();
                node.layout.wrap = false;
                node.layout.compact = Compact::Keep;
            }
        }
    }
    node.children.iter_mut().for_each(number_fields);
}

/// The behavior of the section: the open groups, with no heading of their own over them, since
/// each group keeps its title outside its own list. The groups stand [`Spacing::Group`] apart.
pub(super) fn behavior(page: &NodeId, groups: Vec<TreeNode>) -> TreeNode {
    let id = page.child("behavior");
    let groups = TreeNode::new(behavior_card(page), NodeKind::Group)
        .with_layout(LayoutSpec {
            gap: Some(Spacing::Group),
            flush: true,
            ..LayoutSpec::of(NodeKind::Group)
        })
        .with_children(groups);
    TreeNode::new(id, NodeKind::Group)
        .with_layout(LayoutSpec {
            gap: Some(Spacing::Group),
            ..LayoutSpec::of(NodeKind::Group)
        })
        .with_child(groups)
}

/// The card of the resize step ([`main_pane_card`]), taken out of the rows of new windows in
/// `grouped`. `None` when the rows hold no step.
pub(super) fn main_pane_step(page: &NodeId, grouped: &mut [TreeNode]) -> Option<TreeNode> {
    let from = step_card(page).keyed("row", ControlId::ResizeInterval.id());
    let card = grouped
        .iter_mut()
        .flat_map(|group| group.children.iter_mut())
        .find(|card| card.children.iter().any(|row| row.id == from))?;
    let at = card.children.iter().position(|row| row.id == from)?;
    let mut row = card.children.remove(at);
    let to = main_pane_card(page).keyed("row", ControlId::ResizeInterval.id());
    move_under(&mut row, &from, &to);
    row.look = Look::FormRow;
    // A number field beside the title, as the prototype's `number()` row.
    number_fields(&mut row);
    // A card of rows: the row pads itself, so the card adds no padding around it.
    Some(super::super::rows::card_at(main_pane_card(page), vec![row]))
}
