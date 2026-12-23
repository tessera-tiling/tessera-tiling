// SPDX-License-Identifier: GPL-3.0-or-later
//! The line beside the organization switch of the header.

use super::node;
use crate::toolkit::component::{Level, NodeKind, TreeNode};
use crate::toolkit::id::NodeId;
use crate::toolkit::layout::{Compact, LayoutSpec};

/// Why the switch cannot act: `reason`, in the short words of the header.
pub(super) fn paused_line(header: &NodeId, reason: tessera_i18n::Message) -> TreeNode {
    node(
        &header.child("organization"),
        NodeKind::Info,
        if reason == tessera_i18n::ids::ERROR_CONFIG_PAUSED {
            tessera_i18n::ids::UI_CONFIG_PAUSED
        } else if reason == tessera_i18n::ids::ERROR_WINDOW_STOPPED {
            tessera_i18n::ids::UI_CONFIG_STOPPED
        } else {
            reason
        },
    )
}

/// The line beside the organization switch: on or off, paused while the permission is `missing`,
/// or the warning while the windows of other apps cannot be read.
pub(super) fn organization_line(
    header: &NodeId,
    tiling: bool,
    unreadable: bool,
    missing: bool,
) -> TreeNode {
    let id = header.child("organization");
    // The compact bar keeps the switch alone.
    let hidden = LayoutSpec {
        compact: Compact::Hide,
        ..LayoutSpec::of(NodeKind::Info)
    };
    if unreadable {
        let mut line = node(
            &id,
            NodeKind::Info,
            tessera_i18n::ids::UI_HEADER_WINDOW_LISTS_UNREADABLE,
        );
        line.level = Level::Warning;
        return line.with_layout(hidden);
    }
    node(
        &id,
        NodeKind::Info,
        if missing {
            tessera_i18n::ids::UI_HEADER_TILING_PAUSED
        } else if tiling {
            tessera_i18n::ids::UI_HEADER_TILING_ON
        } else {
            tessera_i18n::ids::UI_HEADER_TILING_OFF
        },
    )
    .with_layout(hidden)
}
