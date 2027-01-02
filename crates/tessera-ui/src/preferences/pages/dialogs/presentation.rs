// SPDX-License-Identifier: GPL-3.0-or-later
//! Presentation decisions shared by secondary surfaces.

use super::{CANCEL_KEY, CLOSE_KEY, DialogRequest, FOOTER_KEY};
use crate::toolkit::component::{HeadingLevel, NodeKind, TreeNode};
use crate::toolkit::drawn::DrawnValues;
use crate::toolkit::id::NodeId;
use crate::toolkit::layout::{Align, Axis, LayoutSpec, SizeRule, child_form, container_hints};
use crate::toolkit::names::Spacing;

/// The native hosting available for an owner-hosted sheet.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SheetHosting {
    SeparateWindow,
    InsideOwner,
}

/// Only the layout catalog asks the question host to use its owner-sheet capability.
pub const fn requests_owner_sheet(request: &DialogRequest) -> bool {
    matches!(request, DialogRequest::AddToCycle { .. })
}

/// External questions and controller questions share one visible slot.
pub const fn external_question_may_open(external: bool, controller: bool) -> bool {
    !external && !controller
}

/// Prefer the scrollable body, then the first available cancel or default control.
pub fn question_focus<T>(
    scroller: Option<T>,
    escape: Option<&NodeId>,
    root: &NodeId,
    default: Option<T>,
    mut resolve: impl FnMut(&NodeId) -> Option<T>,
) -> Option<T> {
    scroller
        .or_else(|| escape.and_then(&mut resolve))
        .or_else(|| resolve(&root.child(CANCEL_KEY)))
        .or(default)
}

/// Key of the line holding the title and the close control.
pub const DIALOG_HEAD_KEY: &str = "head";

/// Inserts a title line for a peer without native dialog chrome. The close control, if any,
/// moves to the far end while the body retains its declared title gap.
pub fn insert_dialog_heading(root: &mut TreeNode, drawn: &DrawnValues) -> bool {
    let Some(title) = root.text.clone() else {
        return false;
    };
    let hints = container_hints(root, false, drawn);
    let id = root.id.child(DIALOG_HEAD_KEY);
    let close = root.id.child(CLOSE_KEY);
    let close = root
        .children
        .iter()
        .position(|child| child.id == close)
        .map(|at| {
            let mut close = root.children.remove(at);
            close.id = id.child(CLOSE_KEY);
            close
        });
    if let Some(first) = root.children.first_mut() {
        first.layout.lead = child_form(&first.layout, false).lead.or(hints.title_gap);
    }
    let title = TreeNode::new(id.child("title"), NodeKind::Info)
        .with_text(title)
        .with_heading(HeadingLevel::Two)
        .with_layout(LayoutSpec {
            size: SizeRule::Fill,
            ..LayoutSpec::of(NodeKind::Info)
        });
    let header = TreeNode::new(id, NodeKind::Group)
        .with_layout(LayoutSpec {
            axis: Axis::Horizontal,
            align: Align::Center,
            gap: Some(Spacing::Related),
            ..LayoutSpec::of(NodeKind::Group)
        })
        .with_child(title)
        .with_children(close);
    root.children.insert(0, header);
    true
}

/// Finds the footer whose controls stay below a scrolling form.
pub fn dialog_footer<'a>(mut nodes: impl Iterator<Item = &'a NodeId>) -> Option<&'a NodeId> {
    // The first window keeps its login choice with its buttons, so all its answers are pinned.
    let answers = crate::preferences::pages::welcome::answers();
    nodes.find(|node| **node == answers || node.name() == Some(FOOTER_KEY))
}

/// The footer itself and its descendants stay in the same pinned region.
pub fn pinned_to_dialog_footer(node: &NodeId, footer: Option<&NodeId>) -> bool {
    footer.is_some_and(|footer| node == footer || node.is_under(footer))
}

/// A pinned footer uses its smallest horizontal inset as the space below it.
pub fn dialog_footer_inset(insets: impl Iterator<Item = u32>) -> u32 {
    insets.min().unwrap_or(0)
}
