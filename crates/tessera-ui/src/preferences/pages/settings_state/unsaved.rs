// SPDX-License-Identifier: GPL-3.0-or-later
//! The input a row shows until the session takes it: what the user gave, never what the change
//! would do to the model, so a new setting needs no rule here.

use super::*;
use crate::toolkit::component::NodeState;

/// The input the user gave the control `node`.
pub(super) struct Unsaved {
    node: NodeId,
    input: Edit,
    /// The change the session could not write, for the answer to its retry.
    pub(super) failed: Option<PreferencesChange>,
}

impl Unsaved {
    pub(super) const fn failed(&self) -> bool {
        self.failed.is_some()
    }

    /// Whether the control shows the input: a text from the moment it is typed, any other value
    /// once the session could not write it.
    pub(super) const fn shown(&self) -> bool {
        self.failed() || matches!(self.input, Edit::Text(_))
    }
}

impl<P: Profile> SettingsState<P> {
    /// The row of `node` shows `input` in place of what it kept before.
    pub(super) fn keep(&mut self, node: &NodeId, input: Edit) {
        let Some(row) = node.key("row") else {
            return;
        };
        self.unsaved.insert(
            row.to_owned(),
            Unsaved {
                node: node.clone(),
                input,
                failed: None,
            },
        );
    }

    /// The control whose value the session could not write and `change` asks for again.
    pub(super) fn retried(&self, change: &PreferencesChange) -> Option<NodeId> {
        self.unsaved
            .values()
            .find(|kept| kept.failed.as_ref() == Some(change))
            .map(|kept| kept.node.clone())
    }

    /// The value `draft` holds for each control of the page, by row id.
    pub(super) fn values(&self, draft: &PreferencesDraft) -> BTreeMap<String, String> {
        draft
            .pages(&self.localizer)
            .into_iter()
            .filter(|page| page.section == self.section)
            .flat_map(|page| page.controls)
            .map(|control| (control.id, control.value))
            .collect()
    }
}

/// The input of each row goes on the control it was given to; the other radios of that row go
/// off.
pub(super) fn place_unsaved(node: &mut TreeNode, unsaved: &BTreeMap<String, Unsaved>) {
    for child in &mut node.children {
        place_unsaved(child, unsaved);
    }
    let kept = node.id.key("row").and_then(|row| unsaved.get(row));
    let Some(kept) = kept.filter(|kept| kept.shown()) else {
        return;
    };
    let given = node.id == kept.node;
    if node.kind == NodeKind::Radio {
        node.state = NodeState::Checked(given);
    }
    if !given {
        return;
    }
    match (&kept.input, &mut node.state) {
        (Edit::Toggle(on), state) => *state = NodeState::Checked(*on),
        (Edit::Choice(index), _) => node.selected = Some(*index),
        (Edit::Number(value), NodeState::Number(number)) => number.value = *value,
        (Edit::Text(text), NodeState::Number(number)) => {
            // The knob follows a text the page took; a refused one stays in the box alone.
            if let (true, Ok(value)) = (kept.failed(), text.trim().parse()) {
                number.value = value;
            }
            number.draft = Some(text.clone());
        }
        (Edit::Text(text), state) => *state = NodeState::Text(text.clone()),
        (Edit::Number(_) | Edit::Press, _) => {}
    }
}
