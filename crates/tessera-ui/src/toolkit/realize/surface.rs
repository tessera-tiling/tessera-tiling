// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use crate::toolkit::{
    component::{Look, NodeState},
    names::{Color, ColorSpec, Tint},
};

pub(super) fn painted_surface(
    node: &TreeNode,
    drawn: &DrawnValues,
    inherited: (ColorSpec, Vec<Tint>),
) -> (ColorSpec, Vec<Tint>) {
    let base = if node.look == Look::IconTile {
        Some(drawn.icon_tile().fill)
    } else if node.kind == NodeKind::Button && node.prominent {
        Some(ColorSpec::role(Color::Accent))
    } else {
        match node.kind {
            NodeKind::Window => Some(ColorSpec::role(Color::WindowBackground)),
            NodeKind::Sidebar => Some(ColorSpec::role(Color::Sidebar)),
            NodeKind::Card => Some(ColorSpec::role(Color::Card)),
            NodeKind::Sheet | NodeKind::Dialog | NodeKind::Question => {
                Some(ColorSpec::role(Color::Surface))
            }
            _ => None,
        }
    };
    let mut result = base.map_or(inherited, |base| (base, Vec::new()));
    if node.state == NodeState::Checked(true) {
        if let Some(tint) = node.layout.selected_fill {
            result.1.push(tint);
        } else if node.kind == NodeKind::NavItem {
            result = (ColorSpec::role(Color::Selection), Vec::new());
        }
    }
    result
}
