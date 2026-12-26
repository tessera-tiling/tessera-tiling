// SPDX-License-Identifier: GPL-3.0-or-later
//! The invariants over the rows of a list and the controls and cards they hold: rows built
//! alike are alike in size and stand in columns, a control is at least the minimum target and
//! a status card stands where the core solves it.

use super::*;

/// The kinds of a node and everything under it, in tree order: two rows built alike have the
/// same shape.
fn shape(node: &TreeNode, out: &mut Vec<NodeKind>) {
    out.push(node.kind);
    for child in &node.children {
        shape(child, out);
    }
}

pub(super) fn uniform_list(
    placed: &Placed,
    inventory: &impl PeerInventory,
    report: &mut impl FnMut(String),
) {
    let tolerance = inventory.tolerance();
    let differs = |a: u32, b: u32| a.abs_diff(b) > tolerance;
    for node in placed.tree.nodes() {
        let children: Vec<_> = placed.children(node).collect();
        let previews: Vec<_> = children
            .iter()
            .filter(|(child, _)| child.kind == NodeKind::Preview)
            .collect();
        if let Some((first, size)) = previews.first() {
            for (child, rect) in &previews[1..] {
                if differs(rect.width, size.width) || differs(rect.height, size.height) {
                    report(format!(
                        "preview {:?} is {rect:?}, {:?} is {size:?}",
                        child.id, first.id
                    ));
                }
            }
        }
        if node.kind != NodeKind::List {
            continue;
        }
        let mut heights: HashMap<Vec<NodeKind>, (&NodeId, u32, u32)> = HashMap::new();
        for (child, rect) in &children {
            let solved_height = placed.solved[&child.id].height;
            let mut kinds = Vec::new();
            shape(child, &mut kinds);
            let (first, first_height, first_solved) =
                *heights
                    .entry(kinds)
                    .or_insert((&child.id, rect.height, solved_height));
            let realized_delta = i64::from(rect.height) - i64::from(first_height);
            let solved_delta = i64::from(solved_height) - i64::from(first_solved);
            if realized_delta.abs_diff(solved_delta) > u64::from(tolerance) {
                report(format!(
                    "row {:?} is {} tall, {first:?} built alike is {first_height}; the core solves {solved_height} and {first_solved}",
                    child.id, rect.height
                ));
            }
        }
    }
}

/// Whether a node of `kind` is a control the reader points at.
fn is_control(kind: NodeKind) -> bool {
    matches!(
        kind,
        NodeKind::NavItem
            | NodeKind::Search
            | NodeKind::Chip
            | NodeKind::Button
            | NodeKind::FieldButton
            | NodeKind::MenuButton
            | NodeKind::ShortcutRecorder
            | NodeKind::Choice
            | NodeKind::Entry
            | NodeKind::TextField
            | NodeKind::Number
            | NodeKind::Switch
            | NodeKind::Radio
            | NodeKind::Color
            | NodeKind::Link
    )
}

pub(super) fn column_alignment(
    placed: &Placed,
    inventory: &impl PeerInventory,
    report: &mut impl FnMut(String),
) {
    let tolerance = inventory.tolerance();
    let rtl = inventory.direction() == Direction::Rtl;
    for node in placed.tree.nodes() {
        let rows: Vec<_> = placed
            .children(node)
            .filter(|(child, _)| child.kind == NodeKind::ListRow)
            .collect();
        let mut leading: Option<(&NodeId, u32)> = None;
        let mut trailing: Option<(&NodeId, u32)> = None;
        for (row, _) in rows {
            let stacked = inventory.viewport().compact && row.layout.compact == Compact::Stack;
            // A part that stands before the title of its row leads it; beside a title only the
            // lines under it lead, as the other parts trail it at the row's end.
            let first = placed
                .children(row)
                .find(|(child, _)| child.layout.before_title)
                .or_else(|| {
                    placed.children(row).find(|(child, _)| {
                        row.text.is_none()
                            || stacked
                            || describes_row(&row.id, &child.id, child.kind)
                    })
                });
            if let Some((_, first_part)) = first {
                let lead = if rtl { right(first_part) } else { first_part.x };
                match leading {
                    Some((first, edge)) if lead.abs_diff(edge) > tolerance => report(format!(
                        "row {:?} starts at {lead}, {first:?} at {edge}",
                        row.id
                    )),
                    Some(_) => {}
                    None => leading = Some((&row.id, lead)),
                }
            }
            // A row ends its parts at its end only beside its own title, and stacks them
            // under it in the compact form.
            if row.text.is_none() || stacked {
                continue;
            }
            if let Some((last, at)) = placed.children(row).last() {
                let trail = if rtl { at.x } else { right(at) };
                match trailing {
                    Some((first, edge)) if trail.abs_diff(edge) > tolerance => report(format!(
                        "{:?} ends at {trail}, the end of {first:?} at {edge}",
                        last.id
                    )),
                    Some(_) => {}
                    None => trailing = Some((&row.id, trail)),
                }
            }
        }
    }
}

pub(super) fn minimum_target(
    placed: &Placed,
    table: &impl TranslationTable,
    inventory: &impl PeerInventory,
    report: &mut impl FnMut(String),
) {
    let least = table
        .metric(Measure::MinTarget)
        .saturating_sub(inventory.tolerance());
    for node in placed.tree.nodes() {
        let Some(rect) = placed.rect(&node.id) else {
            continue;
        };
        // A node read as a label (a chip that states a fact) is not pressed, so it is no target.
        let target = is_control(node.kind) && node.role != Role::Label;
        if node.enabled && target && (rect.width < least || rect.height < least) {
            report(format!(
                "{:?} is {rect:?}, under the {least} px minimum target",
                node.id
            ));
        }
    }
}

pub(super) fn status_card(
    placed: &Placed,
    table: &impl TranslationTable,
    inventory: &impl PeerInventory,
    report: &mut impl FnMut(String),
) {
    let tolerance = inventory.tolerance();
    for (holder, held) in placed
        .tree
        .nodes()
        .filter_map(|node| Some((node, placed.rect(&node.id)?)))
    {
        let cards = placed
            .children(holder)
            .filter(|(card, _)| card.kind == NodeKind::Card && card.look == Look::StatusBanner);
        for (card, rect) in cards {
            let Some(solved_holder) = placed.solved.get(&holder.id) else {
                continue;
            };
            let Some(solved) = placed.solved.get(&card.id) else {
                continue;
            };
            // The column of the card in its holder, so the place of the holder in the window
            // does not count.
            let lead = rect.x.saturating_sub(held.x);
            let solved_lead = solved.x.saturating_sub(solved_holder.x);
            if lead.abs_diff(solved_lead) > tolerance
                || rect.width.abs_diff(solved.width) > tolerance
            {
                report(format!(
                    "{:?} stands {lead} px into its holder, {} px wide; the core solves {solved_lead} px, {} px wide",
                    card.id, rect.width, solved.width
                ));
            }
            let lines: Vec<_> = placed.children(card).collect();
            if let ([(_, title), (status, under), ..], Some(gap)) =
                (lines.as_slice(), card.layout.gap)
            {
                let gap = table.spacing(gap);
                let stands = under.y.saturating_sub(bottom(*title));
                if stands.abs_diff(gap) > tolerance {
                    report(format!(
                        "{:?} stands {stands} px under its title, the card declares {gap}",
                        status.id
                    ));
                }
            }
        }
    }
}
