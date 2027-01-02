// SPDX-License-Identifier: GPL-3.0-or-later
//! Which node takes the keyboard when the core asks for one. Every adapter follows this rule.

use super::{Look, NodeKind, Symbol, TreeNode};
use crate::toolkit::id::NodeId;

impl TreeNode {
    /// The node that takes the keyboard when the focus is asked for `requested`. `None` when it
    /// is not under this node, or when it is a rule row without an enabled Edit button.
    pub fn focus_target(&self, requested: &NodeId) -> Option<NodeId> {
        let node = self.nodes().find(|node| node.id == *requested)?;
        // A rule row is a panel: its Edit button takes the focus for it.
        if node.look == Look::RuleRow {
            return node
                .nodes()
                .find(|child| {
                    child.kind == NodeKind::Button
                        && child.symbol == Some(Symbol::Edit)
                        && child.enabled
                })
                .map(|edit| edit.id.clone());
        }
        // A note, an info line and a catalog card are read themselves. Another node that is no
        // control passes the focus to its first control. A disabled first control ends the
        // search, so the focus never jumps over it to a neighbour.
        if !node.is_focus_control()
            && !matches!(node.kind, NodeKind::Note | NodeKind::Info)
            && !(node.kind == NodeKind::Card && node.look == Look::CatalogCard)
            && let Some(control) = node
                .nodes()
                .skip(1)
                .find(|child| child.is_focus_control())
                .filter(|child| child.enabled)
        {
            return Some(control.id.clone());
        }
        Some(node.id.clone())
    }

    /// Whether this node is a control that takes keyboard focus. A chip drawn as a tag only
    /// says something.
    fn is_focus_control(&self) -> bool {
        (self.kind.takes_focus()
            || crate::toolkit::event::routing::row_keyboard_activation(self.kind, self.look)
                .is_some())
            && !(self.kind == NodeKind::Chip && self.look.is_tag())
    }
}

#[cfg(test)]
mod tests {
    use super::{Look, NodeKind, Symbol, TreeNode};
    use crate::toolkit::component::{Level, TagTone};
    use crate::toolkit::id::{NodeId, Surface};

    #[test]
    fn a_rule_row_returns_focus_to_its_edit_button() {
        let row = NodeId::root(Surface::Preferences).keyed("row", "1");
        let edit = row.child("edit");
        let tree = TreeNode::new(row.clone(), NodeKind::ListRow)
            .with_look(Look::RuleRow)
            .with_child(
                TreeNode::new(row.child("remove"), NodeKind::Button).with_symbol(Symbol::Remove),
            )
            .with_child(TreeNode::new(edit.clone(), NodeKind::Button).with_symbol(Symbol::Edit));
        assert_eq!(tree.focus_target(&row), Some(edit));
    }

    #[test]
    fn sheet_focus_is_scoped_to_the_open_tree() {
        let root = NodeId::root(Surface::Preferences);
        let card = root.child("clients").keyed("client", "selected");
        let close = root.child("close");
        let sheet = TreeNode::new(root.clone(), NodeKind::Group)
            .with_child(TreeNode::new(card.clone(), NodeKind::Radio))
            .with_child(TreeNode::new(close.clone(), NodeKind::Button));
        for target in [card, close] {
            assert_eq!(sheet.focus_target(&target), Some(target.clone()));
        }
        assert_eq!(sheet.focus_target(&root.child("undo")), None);
    }

    #[test]
    fn the_focus_never_skips_a_disabled_control_to_a_neighbor() {
        let root = NodeId::root(Surface::Preferences);
        let disabled = TreeNode::new(root.child("first"), NodeKind::Number).with_enabled(false);
        let group = TreeNode::new(root.child("group"), NodeKind::Group)
            .with_child(disabled.clone())
            .with_child(TreeNode::new(root.child("second"), NodeKind::Button));
        // A disabled control that is asked for keeps the request, and so does its container.
        assert_eq!(group.focus_target(&disabled.id), Some(disabled.id.clone()));
        assert_eq!(group.focus_target(&group.id), Some(group.id.clone()));
    }

    #[test]
    fn a_chip_drawn_as_a_tag_is_no_control() {
        let root = NodeId::root(Surface::Preferences);
        let button = root.child("button");
        for look in [
            Look::Tag(TagTone::Muted),
            Look::Here,
            Look::Effect,
            Look::NavBadge(Level::Warning),
        ] {
            let group = TreeNode::new(root.child("group"), NodeKind::Group)
                .with_child(TreeNode::new(root.child("tag"), NodeKind::Chip).with_look(look))
                .with_child(TreeNode::new(button.clone(), NodeKind::Button));
            assert_eq!(
                group.focus_target(&group.id),
                Some(button.clone()),
                "{look:?}"
            );
        }
    }
}
