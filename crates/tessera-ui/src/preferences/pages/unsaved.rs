// SPDX-License-Identifier: GPL-3.0-or-later
//! The input a control shows until the session takes it, and the model the rest of its page
//! follows meanwhile.

use std::borrow::Cow;

use crate::preferences::capture;
use crate::preferences::edit::Edit;
use crate::preferences::window_controller::values::{asked_over, same_setting};
use crate::preferences::{ChangeFailure, PreferencesChange, PreferencesModel};
use crate::toolkit::component::{ChoiceOption, NodeKind, NodeState, TreeNode};
use crate::toolkit::id::NodeId;
use crate::view_model::PreferencesDraft;

/// The input the user gave one control.
struct Unsaved {
    input: Edit,
    /// The key of the option picked: its place moves when the options change.
    option: Option<String>,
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

    fn place(&self, node: &mut TreeNode) {
        match (&self.input, &mut node.state) {
            (Edit::Toggle(on), state) => *state = NodeState::Checked(*on),
            (Edit::Choice(_), _) => {
                let picked = |option: &ChoiceOption| Some(&option.key) == self.option.as_ref();
                if let Some(index) = node.options.iter().position(picked) {
                    node.selected = Some(index);
                }
            }
            (Edit::Number(value), NodeState::Number(number)) => number.value = *value,
            (Edit::Text(text), NodeState::Number(number)) => {
                // The knob follows a text the page took; a refused one stays in the box alone.
                if let (true, Ok(value)) = (self.failed(), text.trim().parse()) {
                    number.value = value;
                }
                number.draft = Some(text.clone());
            }
            (Edit::Text(text), state) => *state = NodeState::Text(text.clone()),
            (Edit::Number(_) | Edit::Press, _) => {}
        }
    }
}

/// The input the user gave each control of a page and the session has not taken yet, the last one
/// last: a change can carry the values of other controls, so the newest one counts.
#[derive(Default)]
pub struct UnsavedInputs(Vec<(NodeId, Unsaved)>);

impl UnsavedInputs {
    fn insert(&mut self, node: NodeId, kept: Unsaved) {
        self.remove(&node);
        self.0.push((node, kept));
    }

    /// `control` shows `input` in place of what it kept before; a radio also takes the place of
    /// the other radios of its row.
    pub(super) fn keep(&mut self, control: &TreeNode, input: Edit) {
        if control.kind == NodeKind::Radio {
            self.0
                .retain(|(node, _)| node.key("row") != control.id.key("row"));
        }
        let option = match input {
            Edit::Choice(index) => control.options.get(index).map(|option| option.key.clone()),
            _ => None,
        };
        self.insert(
            control.id.clone(),
            Unsaved {
                input,
                option,
                failed: None,
            },
        );
    }

    /// The session could not write `change`, which the input of `node` asked for.
    pub(super) fn failed(&mut self, node: &NodeId, change: &PreferencesChange) {
        if let Some((_, kept)) = self.0.iter_mut().find(|(id, _)| id == node) {
            kept.failed = Some(change.clone());
        }
    }

    /// The session answered `change`, which `node` of a page drawn from the model alone asked for:
    /// the page keeps a value the session could not write, and forgets the one before it.
    pub fn answered(
        &mut self,
        node: &NodeId,
        change: &PreferencesChange,
        outcome: &Result<(), ChangeFailure>,
    ) {
        self.remove(node);
        if outcome.as_ref().is_err_and(ChangeFailure::is_not_saved) {
            let kept = Unsaved {
                // The model shows the value: the control has no input of its own to put back.
                input: Edit::Press,
                option: None,
                failed: Some(change.clone()),
            };
            self.insert(node.clone(), kept);
        }
    }

    /// Whether `node` held an input, which is gone now.
    pub fn remove(&mut self, node: &NodeId) -> bool {
        let held = self.0.len();
        self.0.retain(|(id, _)| id != node);
        self.0.len() < held
    }

    fn get(&self, node: &NodeId) -> Option<&Unsaved> {
        let of_node = self.0.iter().find(|(id, _)| id == node);
        of_node.map(|(_, kept)| kept)
    }

    /// Whether the control `node` shows the input it was given.
    #[must_use]
    pub fn shown(&self, node: &NodeId) -> bool {
        self.get(node).is_some_and(Unsaved::shown)
    }

    /// The control whose value the session could not write and `change` asks for again.
    #[must_use]
    pub fn retried(&self, change: &PreferencesChange) -> Option<NodeId> {
        self.0
            .iter()
            .find(|(_, kept)| kept.failed.as_ref() == Some(change))
            .map(|(node, _)| node.clone())
    }

    /// The session went from `before` to `now` on its own: a value it could not write gives way
    /// when its setting is no longer the one it was asked over.
    pub fn follow(&mut self, before: &PreferencesModel, now: &PreferencesModel) {
        self.0.retain_mut(|(_, kept)| {
            let Some(change) = kept.failed.take() else {
                return true;
            };
            let same = same_setting(&change, before, now);
            kept.failed = Some(asked_over(change, now));
            same
        });
    }

    /// `saved` with the values the session could not write: what the page shows, so every control
    /// that depends on another one follows the value the reader sees.
    pub(super) fn over<'a>(&self, saved: &'a PreferencesDraft) -> Cow<'a, PreferencesDraft> {
        let mut shown = Cow::Borrowed(saved);
        if self.0.iter().any(|(_, kept)| kept.failed()) {
            self.apply(&mut shown.to_mut().model.preferences);
        }
        shown
    }

    /// Puts the values the session could not write in `model`.
    pub fn apply(&self, model: &mut PreferencesModel) {
        for change in self.0.iter().filter_map(|(_, kept)| kept.failed.as_ref()) {
            capture::keep(model, change);
        }
    }

    /// The session saved `change`, which the input of `node` asked for, and holds `now`: an older
    /// value it could not write gives way when it would undo that change.
    pub(super) fn saved(
        &mut self,
        node: &NodeId,
        change: &PreferencesChange,
        now: &PreferencesModel,
    ) {
        self.remove(node);
        let mut now = now.clone();
        capture::keep(&mut now, change);
        self.0.retain(|(_, kept)| {
            kept.failed.as_ref().is_none_or(|older| {
                let mut shown = now.clone();
                capture::keep(&mut shown, older);
                let mut again = shown.clone();
                capture::keep(&mut again, change);
                again == shown
            })
        });
    }

    /// Each input goes on the control it was given to; the other radios of that row go off. A
    /// control the user cannot change now shows the value in force.
    pub(super) fn place(&self, node: &mut TreeNode) {
        for child in &mut node.children {
            self.place(child);
        }
        if !node.enabled {
            return;
        }
        if node.kind == NodeKind::Radio {
            let row = node.id.key("row");
            if self
                .0
                .iter()
                .any(|(id, kept)| kept.shown() && id.key("row") == row)
            {
                node.state = NodeState::Checked(self.shown(&node.id));
            }
        }
        if let Some(kept) = self.get(&node.id).filter(|kept| kept.shown()) {
            kept.place(node);
        }
    }
}
