// SPDX-License-Identifier: GPL-3.0-or-later
//! The ordering, grouping and reveal policy for the preferences sections.
use super::{NodeKind, Tree, TreeNode};

pub const AREAS_TAIL: [&str; 2] = ["on-move", "monitor-return"];
pub const HELP_FOLDS: [&str; 4] = ["report", "recovery", "log", "license"];
pub const RECOVERY_ACTIONS: [&str; 3] = ["reset-layouts", "relaunch", "quit"];
pub const PAGE_CACHE: i32 = 1_000_000;

pub const fn show_switch_diagram(has_picture: bool, compact: bool) -> bool {
    has_picture && !compact
}

pub const fn reveal_threshold(enabled: bool) -> bool {
    enabled
}

pub const fn rule_list_anchor(has_row: bool) -> &'static str {
    if has_row { "-row-0" } else { "-empty-action" }
}

pub fn first_settings_button(node: &TreeNode) -> Option<&TreeNode> {
    node.children
        .iter()
        .find(|child| child.kind == NodeKind::Button)
}

pub fn settings_group_is_line(node: &TreeNode, has_text: bool) -> bool {
    if !has_text
        && !node
            .children
            .iter()
            .any(|child| child.kind == NodeKind::Info)
    {
        return false;
    }
    fn has_line_parts(nodes: &[TreeNode], has_button: &mut bool) -> bool {
        nodes.iter().all(|part| {
            let fits = match part.kind {
                NodeKind::Info | NodeKind::Note => part.heading.is_none(),
                NodeKind::Button => {
                    *has_button = true;
                    true
                }
                NodeKind::Group => true,
                _ => false,
            };
            fits && has_line_parts(&part.children, has_button)
        })
    }
    let mut has_button = false;
    has_line_parts(&node.children, &mut has_button)
        && (node.kind == NodeKind::ListRow || has_button)
}

pub fn settings_anchor<'a>(tree: &'a Tree, anchor: &str) -> Option<&'a TreeNode> {
    let target = crate::preferences::navigation::control_of_key(anchor)
        .map_or(anchor, |control| control.id());
    tree.nodes().find(|node| {
        node.anchor.as_deref() == Some(target)
            || node.id.key("row") == Some(target)
            || node.id.key("note") == Some(target)
    })
}
