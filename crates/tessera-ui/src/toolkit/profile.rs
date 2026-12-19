// SPDX-License-Identifier: GPL-3.0-or-later
//! The only visual choice a provider library makes: which native component realizes a kind.

use super::component::{Look, NodeKind, TextRef, TreeNode};
use super::factory::ResolvedNode;
use super::id::NodeId;
use super::layout::LayoutSpec;
use super::names::Measure;
use crate::accent::{AccentPart, AccentUptake};

/// What decides the component of one node when its kind alone does not: the kind, the node's
/// id and layout, whether it has a title, and the kind of its parent (`None` for the root).
/// Built from a tree node (the conformance check) or a resolved node (the factory), so both
/// ask [`Profile::role_at`] the same question.
#[derive(Clone, Copy, Debug)]
pub struct RoleSite<'a> {
    pub kind: NodeKind,
    pub id: &'a NodeId,
    pub layout: &'a LayoutSpec,
    /// How the node is drawn beyond its kind: a switch drawn as a check box is another
    /// component than a switch.
    pub look: Look,
    /// Whether the node has a text of its own (a group's title).
    pub titled: bool,
    pub parent: Option<NodeKind>,
}

impl<'a> RoleSite<'a> {
    pub fn of_tree(node: &'a TreeNode, parent: Option<NodeKind>) -> Self {
        Self {
            kind: node.kind,
            id: &node.id,
            layout: &node.layout,
            look: node.look,
            titled: titled(node.text.as_ref(), TextRef::is_blank),
            parent,
        }
    }

    pub fn of_resolved(node: &'a ResolvedNode, parent: Option<NodeKind>) -> Self {
        Self {
            kind: node.kind,
            id: &node.id,
            layout: &node.layout,
            look: node.look,
            titled: titled(node.text.as_deref(), str::is_empty),
            parent,
        }
    }
}

impl RoleSite<'_> {
    /// Whether the node is the primary `control` child of a `ListRow` (`row:<id>/control`).
    pub fn is_row_control(&self) -> bool {
        self.parent == Some(NodeKind::ListRow)
            && self.id.key("row").is_some()
            && self.id.name() == Some("control")
    }

    /// Whether the node lays its children out along a line: horizontal, or wrapping.
    pub fn lays_out_in_a_line(&self) -> bool {
        self.layout.wrap || self.layout.axis == super::layout::Axis::Horizontal
    }

    /// Whether the node is the plain number box of its row ([`super::layout::value_box_width`]).
    pub fn is_value_box(&self) -> bool {
        super::layout::value_box_width(self.kind, self.layout).is_some()
    }
}

/// The one titled rule: a node is titled when it has a text that shows something.
fn titled<T>(text: Option<T>, is_blank: impl FnOnce(T) -> bool) -> bool {
    text.is_some_and(|text| !is_blank(text))
}

/// The native component each node kind becomes in one library (an AppKit class, a Win32
/// window class, a QML type). Structure, order, spacing and color are not here.
pub trait Profile {
    /// How the library names a native component.
    type Role;
    /// Up to this core-owned count, a radio control is a radio group; past it, a popup.
    /// Each profile applies the same count under this rule.
    const FEW_OPTIONS: usize = Measure::FEW_OPTIONS;

    fn role(kind: NodeKind) -> Self::Role;

    /// The component of the node at `site`. A library whose component depends on where the
    /// node sits or on its layout (the footer of a dialog against the footer of a window, a
    /// group that only arranges its children) overrides it; the factory and the conformance
    /// check both ask this, never [`Self::role`] alone.
    fn role_at(site: &RoleSite) -> Self::Role {
        Self::role(site.kind)
    }

    /// Whether the operating system, not the library, places the node at `site`: the tray menu
    /// a panel pops up and the desktop notification the session shows. The library realizes the
    /// node but sets no frame for it, so the peer conformance check compares no frame and no
    /// position for it; its role, name and values are still compared.
    fn placed_by_system(_site: &RoleSite) -> bool {
        false
    }

    /// The component of the side navigation.
    fn sidebar_role() -> Self::Role;

    /// Whether the library tints `part` with the accent in force or leaves it to the system
    /// accent. A provider matches every part, so a new one does not build until it answers.
    fn accent_uptake(part: AccentPart) -> AccentUptake;

    /// The component of a single choice among `visible_options` options.
    fn single_choice_role(visible_options: usize) -> Self::Role {
        Self::role(if visible_options <= Self::FEW_OPTIONS {
            NodeKind::Radio
        } else {
            NodeKind::Choice
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::toolkit::names::Measure;

    #[test]
    fn few_options_threshold_is_core_owned() {
        assert_eq!(Measure::FEW_OPTIONS, 5);
    }
}
