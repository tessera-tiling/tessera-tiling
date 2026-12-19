// SPDX-License-Identifier: GPL-3.0-or-later
//! Layout invariants: rules every realized Preferences page keeps whatever the system's native
//! values are. Each is a predicate over the frames a library reports in its
//! [`PeerInventory`]; none compares a frame with a measurement of a design mockup. Spacing,
//! row height and radius equal the system's own values through [`peer_violations`] and
//! [`draws_drawn_values`]; the invariants do not restate them.
//!
//! [`peer_violations`]: super::peer_violations
//! [`draws_drawn_values`]: super::draws_drawn_values

use std::collections::{HashMap, HashSet};
use std::fmt::Debug;

use crate::toolkit::component::{Look, NodeKind, Role, Tree, TreeNode};
use crate::toolkit::id::NodeId;
use crate::toolkit::layout::{
    Axis, Compact, Direction, GiveWay, Rect, Region, SharedExtent, TranslationTable, describes_row,
    shared_peers, solve_with_last_lines,
};
use crate::toolkit::names::Measure;
use crate::toolkit::profile::{Profile, RoleSite};

use super::PeerInventory;

/// The closed list of layout invariants. A new one is a variant here, so every provider's
/// invariant test checks it at once.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum LayoutInvariant {
    /// Placed siblings do not overlap.
    Overlap,
    /// A child lies inside its parent across, and inside the window; it runs past its
    /// parent's bottom only inside a region that scrolls.
    Containment,
    /// A control's text is not truncated nor wrapped, and no text is clipped.
    Truncation,
    /// Siblings that show the same thing have the same size: previews of a list are equal,
    /// and rows of a list built alike are equally tall.
    UniformList,
    /// The rows of a list start their first parts at one edge and end their last parts at one
    /// edge: their labels and their controls stand in columns.
    ColumnAlignment,
    /// An enabled control is at least the system's minimum target.
    MinimumTarget,
    /// A part of a row that never gives way is as wide as it needs in the row's width.
    HeldSize,
    /// Parts that share an extent across the siblings of their parent have it equal.
    SharedExtent,
    /// A status card stands in the frame the core solves for it, and the line under its title
    /// stands the card's declared gap under the title.
    StatusCard,
}

impl LayoutInvariant {
    /// Every invariant, in the order they are checked.
    pub const ALL: [Self; 9] = [
        Self::Overlap,
        Self::Containment,
        Self::Truncation,
        Self::UniformList,
        Self::ColumnAlignment,
        Self::MinimumTarget,
        Self::HeldSize,
        Self::SharedExtent,
        Self::StatusCard,
    ];
}

/// One broken invariant, with the nodes and frames that break it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LayoutViolation {
    pub invariant: LayoutInvariant,
    pub message: String,
}

/// The realized frames the invariants judge: every node the solver places, with the frame its
/// peer reports. A surface that opens on demand, a node the system places and a part of a node
/// realized as one control are left out, as [`peer_violations`](super::peer_violations) does.
struct Placed<'a> {
    tree: &'a Tree,
    rects: HashMap<&'a NodeId, Rect>,
    /// The frame the core solves for each placed node.
    solved: HashMap<NodeId, Rect>,
}

impl<'a> Placed<'a> {
    fn rect(&self, id: &NodeId) -> Option<Rect> {
        self.rects.get(id).copied()
    }

    fn children(&self, node: &'a TreeNode) -> impl Iterator<Item = (&'a TreeNode, Rect)> + '_ {
        node.children
            .iter()
            .filter_map(|child| Some((child, self.rect(&child.id)?)))
    }
}

/// Every way `inventory` breaks a [`LayoutInvariant`] on `tree`; empty when it keeps them all.
pub fn layout_violations<P>(
    tree: &Tree,
    table: &impl TranslationTable,
    inventory: &impl PeerInventory<Role = P::Role>,
) -> Vec<LayoutViolation>
where
    P: Profile,
{
    let placed = placed::<P>(tree, table, inventory);
    let mut violations = Vec::new();
    for invariant in LayoutInvariant::ALL {
        let mut report = |message: String| {
            violations.push(LayoutViolation { invariant, message });
        };
        match invariant {
            LayoutInvariant::Overlap => overlap(&placed, inventory, &mut report),
            LayoutInvariant::Containment => containment(&placed, inventory, &mut report),
            LayoutInvariant::Truncation => truncation(&placed, inventory, &mut report),
            LayoutInvariant::UniformList => uniform_list(&placed, inventory, &mut report),
            LayoutInvariant::ColumnAlignment => column_alignment(&placed, inventory, &mut report),
            LayoutInvariant::MinimumTarget => {
                minimum_target(&placed, table, inventory, &mut report);
            }
            LayoutInvariant::HeldSize => held_size(&placed, inventory, &mut report),
            LayoutInvariant::SharedExtent => shared_extent(&placed, inventory, &mut report),
            LayoutInvariant::StatusCard => status_card(&placed, table, inventory, &mut report),
        }
    }
    violations
}

/// Panics, naming every broken [`LayoutInvariant`].
pub fn assert_layout_invariants<P>(
    tree: &Tree,
    table: &impl TranslationTable,
    inventory: &impl PeerInventory<Role = P::Role>,
) where
    P: Profile,
{
    let violations = layout_violations::<P>(tree, table, inventory);
    assert!(
        violations.is_empty(),
        "the realized layout breaks its invariants:\n{}",
        violations
            .iter()
            .map(|violation| format!("{:?}: {}", violation.invariant, violation.message))
            .collect::<Vec<_>>()
            .join("\n")
    );
}

fn placed<'a, P: Profile>(
    tree: &'a Tree,
    table: &impl TranslationTable,
    inventory: &impl PeerInventory<Role = P::Role>,
) -> Placed<'a> {
    let solved: HashMap<NodeId, Rect> = solve_with_last_lines(
        tree,
        table,
        inventory.viewport(),
        inventory.direction(),
        inventory.drawn(),
        |node, width| inventory.measure(node, width),
        &|node, width| inventory.last_line(node, width),
    )
    .into_iter()
    .map(|frame| (frame.id, frame.rect))
    .collect();
    let mut excluded = HashSet::new();
    exclude(tree.root(), None, false, table, &mut excluded, &|site| {
        P::placed_by_system(site)
    });
    let rects = tree
        .nodes()
        .filter(|node| solved.contains_key(&node.id) && !excluded.contains(&node.id))
        .filter_map(|node| Some((&node.id, inventory.peer(&node.id)?.rect)))
        .collect();
    Placed {
        tree,
        rects,
        solved,
    }
}

/// Fills `out` with the nodes the invariants do not judge: an overlay and what is under it, a
/// node the system places, and the parts of a node realized as one control.
fn exclude<'a>(
    node: &'a TreeNode,
    parent: Option<NodeKind>,
    over: bool,
    table: &impl TranslationTable,
    out: &mut HashSet<&'a NodeId>,
    by_system: &impl Fn(&RoleSite) -> bool,
) {
    let over = over || node.layout.region == Region::Overlay;
    if over || by_system(&RoleSite::of_tree(node, parent)) {
        out.insert(&node.id);
    }
    let parts = table.one_control(node.look);
    for child in &node.children {
        if parts {
            out.insert(&child.id);
        }
        exclude(child, Some(node.kind), over, table, out, by_system);
    }
}

fn bottom(rect: Rect) -> u32 {
    rect.y + rect.height
}

fn right(rect: Rect) -> u32 {
    rect.x + rect.width
}

fn overlap(placed: &Placed, inventory: &impl PeerInventory, report: &mut impl FnMut(String)) {
    let tolerance = inventory.tolerance();
    for node in placed.tree.nodes() {
        let children: Vec<_> = placed
            .children(node)
            .filter(|(child, _)| !child.layout.sticky)
            .collect();
        for (index, (a, ra)) in children.iter().enumerate() {
            for (offset, (b, rb)) in children[index + 1..].iter().enumerate() {
                if offset == 0 && runs_on(inventory, a, *ra, b, *rb) {
                    continue;
                }
                let across = right(*ra).min(right(*rb)).saturating_sub(ra.x.max(rb.x));
                let down = bottom(*ra).min(bottom(*rb)).saturating_sub(ra.y.max(rb.y));
                let composed = inventory.nests(&a.id, &b.id) || inventory.nests(&b.id, &a.id);
                if across > tolerance && down > tolerance && !composed {
                    report(format!(
                        "{:?} at {ra:?} overlaps {:?} at {rb:?}",
                        a.id, b.id
                    ));
                }
            }
        }
    }
}

/// Whether `b`, an inline phrase, sits in the last line of the text of `a` just before it,
/// which leaves that line free past its end: the two share a box but no ink.
pub(super) fn runs_on(
    inventory: &impl PeerInventory,
    a: &TreeNode,
    ra: Rect,
    b: &TreeNode,
    rb: Rect,
) -> bool {
    let tolerance = inventory.tolerance();
    b.layout.inline_run
        && inventory.last_line(a, ra.width).is_some_and(|last| {
            let top = bottom(ra).saturating_sub(last.height);
            let start = if inventory.direction() == Direction::Rtl {
                ra.x
            } else {
                ra.x + last.width
            };
            let end = if inventory.direction() == Direction::Rtl {
                right(ra).saturating_sub(last.width)
            } else {
                right(ra)
            };
            rb.x + tolerance >= start
                && right(rb) <= end + tolerance
                && rb.y + tolerance >= top
                && bottom(rb) <= bottom(ra) + tolerance
        })
}

fn containment(placed: &Placed, inventory: &impl PeerInventory, report: &mut impl FnMut(String)) {
    let tolerance = inventory.tolerance();
    let width = inventory.viewport().size.width;
    fn walk(
        node: &TreeNode,
        scrolls: bool,
        placed: &Placed,
        tolerance: u32,
        width: u32,
        report: &mut impl FnMut(String),
    ) {
        let scrolls = scrolls || node.layout.scrolls;
        if let Some(parent) = placed.rect(&node.id) {
            for (child, rect) in placed.children(node) {
                let across = rect.x + tolerance >= parent.x
                    && right(rect) <= right(parent) + tolerance
                    && right(rect) <= width + tolerance;
                let down = scrolls || bottom(rect) <= bottom(parent) + tolerance;
                if !across || !down {
                    report(format!(
                        "{:?} at {rect:?} runs out of {:?} at {parent:?}",
                        child.id, node.id
                    ));
                }
            }
        }
        for child in &node.children {
            walk(child, scrolls, placed, tolerance, width, report);
        }
    }
    walk(placed.tree.root(), false, placed, tolerance, width, report);
}

fn truncation(placed: &Placed, inventory: &impl PeerInventory, report: &mut impl FnMut(String)) {
    let tolerance = inventory.tolerance();
    for node in placed.tree.nodes() {
        let Some(rect) = placed.rect(&node.id) else {
            continue;
        };
        if node.text.is_none() || !node.children.is_empty() {
            continue;
        }
        if node.kind.single_line() {
            let line = inventory.measure(node, u32::MAX);
            if rect.width + tolerance < line.width {
                report(format!(
                    "{:?} is {rect:?}, its one line is {line:?}",
                    node.id
                ));
            }
        } else if is_prose(node.kind) {
            let text = inventory.measure(node, rect.width);
            if rect.height + tolerance < text.height {
                report(format!(
                    "{:?} is {rect:?}, its text needs {text:?}",
                    node.id
                ));
            }
        }
    }
}

fn held_size(placed: &Placed, inventory: &impl PeerInventory, report: &mut impl FnMut(String)) {
    let tolerance = inventory.tolerance();
    for node in placed.tree.nodes() {
        let Some(row) = placed.rect(&node.id) else {
            continue;
        };
        if node.layout.axis != Axis::Horizontal {
            continue;
        }
        let squeezed: Vec<String> = placed
            .children(node)
            .filter(|(child, _)| child.layout.give_way == GiveWay::Never)
            .filter_map(|(child, rect)| {
                let natural = inventory.measure(child, row.width);
                (rect.width + tolerance < natural.width)
                    .then(|| format!("{:?} is {rect:?}, it holds {natural:?}", child.id))
            })
            .collect();
        if !squeezed.is_empty() {
            report(squeezed.join("; "));
        }
    }
}

fn shared_extent(placed: &Placed, inventory: &impl PeerInventory, report: &mut impl FnMut(String)) {
    let tolerance = inventory.tolerance();
    for (id, peers) in shared_peers(placed.tree) {
        let (Some(rect), Some(extent)) = (
            placed.rect(&id),
            peers
                .iter()
                .find(|peer| peer.id == id)
                .and_then(|node| node.layout.shared_extent),
        ) else {
            continue;
        };
        // Each group is judged once, from its first part.
        if peers.first().is_none_or(|first| first.id != id) {
            continue;
        }
        for peer in peers.iter().filter(|peer| peer.id != id) {
            let Some(other) = placed.rect(&peer.id) else {
                continue;
            };
            let width =
                extent != SharedExtent::Height && rect.width.abs_diff(other.width) > tolerance;
            let height =
                extent != SharedExtent::Width && rect.height.abs_diff(other.height) > tolerance;
            if width || height {
                report(format!(
                    "{id:?} at {rect:?} and {:?} at {other:?} share their {extent:?}",
                    peer.id
                ));
            }
        }
    }
}

/// Whether a node of `kind` shows its text as a label that wraps in the room it is given; a
/// picture or a swatch carries its text for assistive technologies only.
fn is_prose(kind: NodeKind) -> bool {
    matches!(
        kind,
        NodeKind::Note
            | NodeKind::Info
            | NodeKind::Feedback
            | NodeKind::Banner
            | NodeKind::Link
            | NodeKind::Switch
            | NodeKind::Radio
            | NodeKind::ListRow
    )
}

/// The kinds of a node and everything under it, in tree order: two rows built alike have the
/// same shape.
fn shape(node: &TreeNode, out: &mut Vec<NodeKind>) {
    out.push(node.kind);
    for child in &node.children {
        shape(child, out);
    }
}

fn uniform_list(placed: &Placed, inventory: &impl PeerInventory, report: &mut impl FnMut(String)) {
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

fn column_alignment(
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

fn minimum_target(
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

fn status_card(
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
        let Some(solved_holder) = placed.solved.get(&holder.id) else {
            continue;
        };
        let cards = placed
            .children(holder)
            .filter(|(card, _)| card.kind == NodeKind::Card && card.look == Look::StatusBanner);
        for (card, rect) in cards {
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
