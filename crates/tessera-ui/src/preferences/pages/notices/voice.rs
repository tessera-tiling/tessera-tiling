// SPDX-License-Identifier: GPL-3.0-or-later
//! What the notices tell the reader without drawing it.

use super::NoticesState;
use crate::toolkit::component::{Live, NodeKind, TextRef, TreeNode};
use crate::toolkit::layout::LayoutSpec;

impl NoticesState {
    /// A page tells the reader `text` without drawing it: what an input of the page came to
    /// (a layout that moved, a rule that was removed). It stands as the [`voice`](Self::voice)
    /// until the next answer of the session or the next thing said.
    pub fn announce(&mut self, text: TextRef) {
        self.announcement = Some((text, Live::Polite));
        self.said += 1;
    }

    /// The node that tells the reader what was last [announced](Self::announce) or what a
    /// retry answered: a status that draws nothing, a child of `window` keyed by how many
    /// things were said, so each one is told once, a repeat of the same words included.
    pub fn voice(&self) -> Option<TreeNode> {
        let (text, live) = self.announcement.clone()?;
        Some(
            TreeNode::new(
                self.window.keyed("voice", self.said.to_string()),
                NodeKind::Note,
            )
            .with_accessible_name(text)
            .with_layout(LayoutSpec {
                text: None,
                ..LayoutSpec::of(NodeKind::Note)
            })
            .with_live(live),
        )
    }

    /// What the reader hears after a retry: the library speaks it through the platform's
    /// announce, it is not a toast.
    pub const fn announcement(&self) -> Option<&TextRef> {
        match &self.announcement {
            Some((text, _)) => Some(text),
            None => None,
        }
    }
}
