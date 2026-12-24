// SPDX-License-Identifier: GPL-3.0-or-later
use super::{ResolvedNode, Semantics};

impl Semantics {
    /// The semantics the core resolved for `node`.
    pub(crate) fn of(node: &ResolvedNode) -> Self {
        use tessera_ui::toolkit::component::{NodeKind, NodeState};
        let checked = match &node.state {
            NodeState::Checked(value) => Some(*value),
            _ => None,
        };
        // AT-SPI only forwards numeric values, never a button's text value.
        let read = node.reader_text(!cfg!(target_os = "linux"));
        Self {
            order: None,
            expanded: checked.filter(|_| node.kind == NodeKind::Fold),
            selected: checked.filter(|_| node.kind == NodeKind::Chip),
            // A separator is decorative: no assistive technology lists it.
            role: (node.kind != NodeKind::Separator).then_some(node.role),
            name: read.name,
            value: read.value,
            description: read.description,
            live: node.live,
        }
    }
}
