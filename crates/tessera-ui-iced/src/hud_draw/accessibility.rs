// SPDX-License-Identifier: GPL-3.0-or-later
//! Accessible card content and button activation.

use super::HudView;

impl HudView {
    pub(crate) fn accessibility(&self) -> accesskit::TreeUpdate {
        use crate::a11y::ROOT;
        use accesskit::{Action, Node, NodeId, Role, TreeId, TreeInfo, TreeUpdate};
        let mut root = Node::new(Role::Window);
        root.set_label(self.title.clone());
        if let Some(detail) = &self.detail {
            root.set_description(detail.clone());
        }
        if self.speak {
            root.set_live(accesskit::Live::Polite);
        }
        let mut nodes = Vec::new();
        for (index, label) in self.labels.iter().enumerate() {
            let mut button = Node::new(Role::Button);
            button.set_label(label.clone());
            button.add_action(Action::Click);
            nodes.push((NodeId(index as u64 + 1), button));
        }
        root.set_children(nodes.iter().map(|(id, _)| *id).collect::<Vec<_>>());
        nodes.insert(0, (ROOT, root));
        TreeUpdate {
            nodes,
            tree: Some(TreeInfo::new(ROOT)),
            tree_id: TreeId::ROOT,
            focus: ROOT,
        }
    }

    pub(crate) fn activate_requested_button(&self, request: accesskit::ActionRequest) -> bool {
        request.target_tree == accesskit::TreeId::ROOT
            && request.action == accesskit::Action::Click
            && request
                .target_node
                .0
                .checked_sub(1)
                .and_then(|index| usize::try_from(index).ok())
                .is_some_and(|index| self.press.activate_button(index))
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn missing_windows_are_available_even_on_a_silent_step() {
        let lines = "Editor — missing\nMail — unavailable";
        let mut card = super::super::tests::view("Work", Some(lines));
        card.speak = false;
        let tree = card.accessibility();
        assert_eq!(tree.nodes[0].1.description(), Some(lines));
        assert_eq!(tree.nodes[0].1.live(), None);
    }
}
