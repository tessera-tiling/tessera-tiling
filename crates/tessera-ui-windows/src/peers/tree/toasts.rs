// SPDX-License-Identifier: GPL-3.0-or-later
//! The toasts of a page, which float over the window.

use super::*;

/// Takes the toasts out of `node` and its descendants: an overlay floats over the window, so
/// the page that holds it does not draw it in its flow.
pub(crate) fn take_toasts(node: &mut TreeNode) -> Vec<TreeNode> {
    let (toasts, rest) = std::mem::take(&mut node.children)
        .into_iter()
        .partition(|child| {
            child.kind == NodeKind::Toast
                && child_hints(
                    child,
                    false,
                    &WinUiTranslation::default(),
                    &DrawnValues::for_design(Design::Windows),
                )
                .overlay
        });
    node.children = rest;
    let mut toasts: Vec<TreeNode> = toasts;
    for child in &mut node.children {
        toasts.extend(take_toasts(child));
    }
    toasts
}
