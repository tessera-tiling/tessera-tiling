// SPDX-License-Identifier: GPL-3.0-or-later
//! The input a control shows until the session takes it, and the model the rest of its page
//! follows meanwhile.

use std::borrow::Cow;
use std::collections::BTreeMap;

use tessera_i18n::Localizer;

use crate::preferences::PreferencesChange;
use crate::preferences::capture;
use crate::preferences::edit::Edit;
use crate::preferences::navigation::SectionId;
use crate::toolkit::component::{ChoiceOption, NodeKind, NodeState, TreeNode};
use crate::toolkit::id::NodeId;
use crate::view_model::PreferencesDraft;

/// The input the user gave one control.
struct Unsaved {
    input: Edit,
    /// The key of the option picked: its place moves when the options change.
    option: Option<String>,
    failed: Option<Failed>,
}

/// A change the session could not write.
struct Failed {
    /// As the control asked for it, for the answer to its retry.
    asked: PreferencesChange,
    /// As it is asked over the settings the session has now.
    now: PreferencesChange,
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
pub(super) struct UnsavedInputs(Vec<(NodeId, Unsaved)>);

impl UnsavedInputs {
    fn get(&self, node: &NodeId) -> Option<&Unsaved> {
        let of_node = self.0.iter().find(|(id, _)| id == node);
        of_node.map(|(_, kept)| kept)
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
        self.remove(&control.id);
        let kept = Unsaved {
            input,
            option,
            failed: None,
        };
        self.0.push((control.id.clone(), kept));
    }

    /// The session could not write `change`, which the input of `node` asked for.
    pub(super) fn failed(&mut self, node: &NodeId, change: &PreferencesChange) {
        if let Some((_, kept)) = self.0.iter_mut().find(|(id, _)| id == node) {
            kept.failed = Some(Failed {
                asked: change.clone(),
                now: change.clone(),
            });
        }
    }

    /// Whether `node` held an input, which is gone now.
    pub(super) fn remove(&mut self, node: &NodeId) -> bool {
        let held = self.0.len();
        self.0.retain(|(id, _)| id != node);
        self.0.len() < held
    }

    /// Whether the control `node` shows the input it was given.
    pub(super) fn shown(&self, node: &NodeId) -> bool {
        self.get(node).is_some_and(Unsaved::shown)
    }

    /// The control whose value the session could not write and `change` asks for again.
    pub(super) fn retried(&self, change: &PreferencesChange) -> Option<NodeId> {
        self.0
            .iter()
            .find(|(_, kept)| {
                let failed = kept.failed.as_ref();
                failed.is_some_and(|failed| failed.asked == *change)
            })
            .map(|(node, _)| node.clone())
    }

    /// The session went from `before` to `now`. A value it could not write belongs to the one
    /// setting its control was given: it gives way when that setting is no longer the one it was
    /// asked over, and it covers no other setting the session changed.
    pub(super) fn follow(
        &mut self,
        section: SectionId,
        localizer: &Localizer,
        before: &PreferencesDraft,
        now: &PreferencesDraft,
    ) {
        if !self.0.iter().any(|(_, kept)| kept.failed()) {
            return;
        }
        let of_rows = |draft| values(draft, section, localizer);
        let (rows_before, rows_now) = (of_rows(before), of_rows(now));
        self.give_way(|node| {
            let row = node.key("row").unwrap_or_default();
            // A row that comes or goes follows another setting; its own may be the same.
            let held = rows_before.get(row).zip(rows_now.get(row));
            held.is_some_and(|(before, now)| before != now)
        });
        let (before, now) = (&before.model.preferences, &now.model.preferences);
        self.0.retain_mut(|(_, kept)| {
            let Some(failed) = &mut kept.failed else {
                return true;
            };
            let asked = failed.now.asked_over(before, now);
            asked.map(|change| failed.now = change).is_some()
        });
    }

    /// The values the session could not write are gone from the controls whose setting `changed`.
    pub(super) fn give_way(&mut self, changed: impl Fn(&NodeId) -> bool) {
        self.0
            .retain(|(node, kept)| !kept.failed() || !changed(node));
    }

    /// `saved` with the values the session could not write: what the page shows, so every control
    /// that depends on another one follows the value the reader sees.
    pub(super) fn over<'a>(&self, saved: &'a PreferencesDraft) -> Cow<'a, PreferencesDraft> {
        let mut shown = Cow::Borrowed(saved);
        for failed in self.0.iter().filter_map(|(_, kept)| kept.failed.as_ref()) {
            capture::keep(&mut shown.to_mut().model.preferences, &failed.now);
        }
        shown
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
