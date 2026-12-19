// SPDX-License-Identifier: GPL-3.0-or-later
//! The card of the Preferences window: a box with a title, the lines under it and
//! whatever its page puts in it. A page declares what a card has and a provider draws it; the
//! colours and radii of the box are the `card` of [`DrawnValues`], not declared here.
//!
//! [`DrawnValues`]: crate::toolkit::drawn::DrawnValues

use crate::toolkit::component::{NodeKind, TextRef, TreeNode};
use crate::toolkit::id::NodeId;
use crate::toolkit::layout::LayoutSpec;
use crate::toolkit::names::{Measure, Text};

/// The id of the card `key` under `parent`; the nodes a page puts in the card are its children.
pub fn card_id(parent: &NodeId, key: &str) -> NodeId {
    parent.keyed("card", key)
}

/// The id of the line at `place` of the card `key` under `parent`.
pub fn line_id(parent: &NodeId, key: &str, place: usize) -> NodeId {
    card_id(parent, key).keyed("line", place.to_string())
}

/// `node` with its width capped at the paragraph width when it is a paragraph (a note, an
/// information line, a feedback line): the cards of a row then need no more room than their
/// paragraphs take, and a longer text wraps.
fn paragraph(node: TreeNode) -> TreeNode {
    match node.kind {
        NodeKind::Note | NodeKind::Info | NodeKind::Feedback => {
            let layout = LayoutSpec {
                max_width: Some(Measure::ParagraphMaxWidth),
                ..node.layout
            };
            node.with_layout(layout)
        }
        _ => node,
    }
}

/// The card `key` under `parent`: `label` is its accessible name, then come its `title`, one
/// note per line of `lines`, and the `children` of its page.
pub fn card(
    parent: &NodeId,
    key: &str,
    label: TextRef,
    title: TextRef,
    lines: impl IntoIterator<Item = TextRef>,
    children: impl IntoIterator<Item = TreeNode>,
) -> TreeNode {
    let id = card_id(parent, key);
    let title = TreeNode::new(id.child("title"), NodeKind::Info)
        .with_text(title)
        .with_layout(LayoutSpec {
            text: Some(Text::Heading),
            ..LayoutSpec::of(NodeKind::Info)
        });
    let lines = lines.into_iter().enumerate().map(|(place, line)| {
        TreeNode::new(line_id(parent, key, place), NodeKind::Note).with_text(line)
    });
    TreeNode::new(id.clone(), NodeKind::Card)
        .with_text(label)
        .with_child(paragraph(title))
        .with_children(lines.chain(children).map(paragraph))
}
