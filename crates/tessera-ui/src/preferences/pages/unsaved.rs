// SPDX-License-Identifier: GPL-3.0-or-later
//! The input a row shows until the session takes it: what the user gave, never what the change
//! would do to the model, so a new setting needs no rule here.

use std::collections::BTreeMap;

use tessera_i18n::Localizer;

use crate::preferences::PreferencesChange;
use crate::preferences::edit::Edit;
use crate::preferences::navigation::SectionId;
use crate::toolkit::component::{NodeKind, NodeState, TreeNode};
use crate::toolkit::id::NodeId;
use crate::view_model::PreferencesDraft;

/// The input the user gave the control `node`.
struct Unsaved {
    node: NodeId,
    input: Edit,
    /// The change the session could not write, for the answer to its retry.
    failed: Option<PreferencesChange>,
}

impl Unsaved {
    const fn failed(&self) -> bool {
        self.failed.is_some()
    }

    /// Whether the control shows the input: a text from the moment it is typed, any other value
    /// once the session could not write it.
    const fn shown(&self) -> bool {
        self.failed() || matches!(self.input, Edit::Text(_))
    }
}

/// The input the user gave each row of a page and the session has not taken yet, by row id.
#[derive(Default)]
pub(super) struct UnsavedInputs(BTreeMap<String, Unsaved>);

impl UnsavedInputs {
    /// The row of `node` shows `input` in place of what it kept before.
    pub(super) fn keep(&mut self, node: &NodeId, input: Edit) {
        let Some(row) = node.key("row") else {
            return;
        };
        self.0.insert(
            row.to_owned(),
            Unsaved {
                node: node.clone(),
                input,
                failed: None,
            },
        );
    }

    /// The session could not write `change`, which the input of `row` asked for.
    pub(super) fn failed(&mut self, row: &str, change: &PreferencesChange) {
        if let Some(kept) = self.0.get_mut(row) {
            kept.failed = Some(change.clone());
        }
    }

    /// Whether `row` held an input, which is gone now.
    pub(super) fn remove(&mut self, row: &str) -> bool {
        self.0.remove(row).is_some()
    }

    /// Whether the control of `row` shows the input it was given.
    pub(super) fn shown(&self, row: &str) -> bool {
        self.0.get(row).is_some_and(Unsaved::shown)
    }

    /// The control whose value the session could not write and `change` asks for again.
    pub(super) fn retried(&self, change: &PreferencesChange) -> Option<NodeId> {
        self.0
            .values()
            .find(|kept| kept.failed.as_ref() == Some(change))
            .map(|kept| kept.node.clone())
    }

    /// The session went from `before` to `now` on its own: a value it could not write gives way
    /// when its setting is no longer the one it was asked over.
    pub(super) fn follow(
        &mut self,
        section: SectionId,
        localizer: &Localizer,
        before: &PreferencesDraft,
        now: &PreferencesDraft,
    ) {
        if self.0.values().any(Unsaved::failed) {
            let values = |draft| values(draft, section, localizer);
            let (before, now) = (values(before), values(now));
            self.0
                .retain(|row, kept| !kept.failed() || before.get(row) == now.get(row));
        }
    }

    /// The input of each row goes on the control it was given to; the other radios of that row
    /// go off.
    pub(super) fn place(&self, node: &mut TreeNode) {
        place_unsaved(node, &self.0);
    }
}

/// The value `draft` holds for each control of the page `section`, by row id.
fn values(
    draft: &PreferencesDraft,
    section: SectionId,
    localizer: &Localizer,
) -> BTreeMap<String, String> {
    draft
        .pages(localizer)
        .into_iter()
        .filter(|page| page.section == section)
        .flat_map(|page| page.controls)
        .map(|control| (control.id, control.value))
        .collect()
}

fn place_unsaved(node: &mut TreeNode, unsaved: &BTreeMap<String, Unsaved>) {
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
