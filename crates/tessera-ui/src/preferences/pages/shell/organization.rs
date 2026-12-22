// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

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
