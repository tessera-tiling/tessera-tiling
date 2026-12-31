// SPDX-License-Identifier: GPL-3.0-or-later
//! What GTK gives a screen reader of each control of a page.

use std::collections::HashMap;

use gtk4::prelude::*;
use tessera_ui::toolkit::component::{NodeKind, NodeState, Tree, TreeNode};
use tessera_ui::toolkit::id::NodeId;
use tessera_ui_test_support::conformance::{ReaderControl, ReaderState, ReasonRow};

use super::super::audit::reader_name;
use super::super::{accessible_has_state, accessible_state_is, descendants};
use super::shown_reason;

/// The controls of `tree` in a window, whose widgets `control` finds. A role is `true` when it
/// tells a control from a container; the audit of the roles names each one.
pub fn read_controls(
    tree: &Tree,
    control: impl Fn(&NodeId) -> Option<gtk4::Widget>,
) -> HashMap<NodeId, ReaderControl<bool>> {
    tree.realized_nodes(false)
        .filter_map(|node| {
            // The header of a fold is its control.
            let header = (node.kind == NodeKind::Fold).then(|| node.id.child("toggle"));
            let widget = control(header.as_ref().unwrap_or(&node.id))?;
            let window = widget.root().and_downcast::<gtk4::Window>()?;
            let row = ReasonRow {
                line: node.id.child("line"),
                control: node.id.clone(),
            };
            let read = ReaderControl {
                role: !matches!(
                    widget.accessible_role(),
                    gtk4::AccessibleRole::Generic
                        | gtk4::AccessibleRole::Group
                        | gtk4::AccessibleRole::None
                        | gtk4::AccessibleRole::Presentation
                ),
                name: reader_name(&window, &widget),
                description: shown_reason(&row, |id| (*id == node.id).then(|| widget.clone()))
                    .description,
                // GTK gives a button no value: its keys are in the description.
                shortcut_value: None,
                enabled: widget.is_sensitive(),
                state: state(node, &widget),
            };
            Some((node.id.clone(), read))
        })
        .collect()
}

/// The state of a control the core gives one.
fn state(node: &TreeNode, widget: &gtk4::Widget) -> ReaderState {
    let mut read = ReaderState::default();
    if !matches!(node.state, NodeState::Checked(_)) {
        return read;
    }
    let (state, slot) = match node.kind {
        NodeKind::Fold => (gtk4::AccessibleState::Expanded, &mut read.expanded),
        NodeKind::NavItem => (gtk4::AccessibleState::Selected, &mut read.selected),
        NodeKind::Chip => (gtk4::AccessibleState::Pressed, &mut read.selected),
        _ => (gtk4::AccessibleState::Checked, &mut read.checked),
    };
    // GTK publishes the first pressed state when it realizes the button.
    if state == gtk4::AccessibleState::Pressed {
        widget.realize();
    }
    *slot = descendants(widget)
        .iter()
        .find(|part| accessible_has_state(*part, state))
        .map(|part| accessible_state_is(part, state, true));
    read
}
