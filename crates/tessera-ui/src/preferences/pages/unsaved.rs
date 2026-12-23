// SPDX-License-Identifier: GPL-3.0-or-later
//! The input a control shows until the session takes it, and the model the rest of its page
//! follows meanwhile.

use std::borrow::Cow;
use std::collections::BTreeMap;

use tessera_i18n::Localizer;

use crate::preferences::capture;
use crate::preferences::edit::{ControlId, Edit};
use crate::preferences::navigation::SectionId;
use crate::preferences::{Margins, PreferencesChange, PreferencesModel};
use crate::toolkit::component::{ChoiceOption, NodeKind, NodeState, TreeNode};
use crate::toolkit::id::NodeId;
use crate::view_model::PreferencesDraft;

/// The input the user gave one control.
struct Unsaved {
    input: Edit,
    /// The key of the option picked: its place moves when the options change.
    option: Option<String>,
    /// The change the session could not write, as the control asked for it. It can carry the values
    /// of other controls, which are never read back from here: see [`give`].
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
/// last: two controls can set the same thing, so the newest one counts.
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
        // One distance for the whole screen takes the place of each side given before it.
        if matches!(change, PreferencesChange::SetPadding(_)) {
            self.forget_padding_before(node);
        }
        if let Some((_, kept)) = self.0.iter_mut().find(|(id, _)| id == node) {
            kept.failed = Some(change.clone());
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
            .find(|(_, kept)| kept.failed.as_ref() == Some(change))
            .map(|(node, _)| node.clone())
    }

    /// The session went from `before` to `now`. A value it could not write belongs to the one
    /// setting its control was given: it gives way when that setting is no longer the one it was
    /// asked over.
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
        self.0.retain(|(node, kept)| {
            let failed = kept.failed.as_ref();
            failed.is_none_or(|change| same_setting(node, change, before, now))
        });
    }

    /// The session saved `change`, which the input of `node` asked for. A side of the padding is
    /// saved together with the other three, as the page showed them.
    pub(super) fn saved(&mut self, node: &NodeId, change: &PreferencesChange) {
        if sets_padding(change) {
            self.forget_padding_before(node);
        }
        self.remove(node);
    }

    /// The distances given before the one of `node` are gone.
    fn forget_padding_before(&mut self, node: &NodeId) {
        let at = self.0.iter().position(|(id, _)| id == node);
        let newer = self.0.split_off(at.unwrap_or(self.0.len()));
        self.0
            .retain(|(_, kept)| !kept.failed.as_ref().is_some_and(sets_padding));
        self.0.extend(newer);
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
        for (node, kept) in &self.0 {
            if let Some(change) = &kept.failed {
                give(&mut shown.to_mut().model.preferences, node, change);
            }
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

/// Gives `model` the one setting that the control `node` was given with `change`. The sides of the
/// padding travel together, and a size is asked for while the margins are on: `model` keeps its
/// own value of what travels along.
fn give(model: &mut PreferencesModel, node: &NodeId, change: &PreferencesChange) {
    let (on, mut sides) = (model.general.window_margins, model.general.screen_padding);
    capture::keep(model, change);
    let general = &mut model.general;
    match change {
        PreferencesChange::SetPaddingSides { .. } => {
            if let (Some(own), Some(given)) = (
                side(node, &mut sides),
                side(node, &mut general.screen_padding),
            ) {
                *own = *given;
                general.screen_padding = sides;
            }
        }
        // A size of zero turns the margins off, so that is its own.
        PreferencesChange::SetMargins(size) if size.top > 0 => general.window_margins = on,
        _ => {}
    }
}

/// Whether the setting the control `node` was given with `change` is the same in `before` and in
/// `now`, where the rows of the page do not say it.
fn same_setting(
    node: &NodeId,
    change: &PreferencesChange,
    before: &PreferencesModel,
    now: &PreferencesModel,
) -> bool {
    let (before, now) = (&before.general, &now.general);
    let (mut was, mut is) = (before.screen_padding, now.screen_padding);
    match change {
        PreferencesChange::SetPaddingSides { .. } => side(node, &mut was) == side(node, &mut is),
        PreferencesChange::SetPadding(_) => was == is,
        // The retry of a size would turn the margins on again.
        PreferencesChange::SetMargins(_) => !before.window_margins || now.window_margins,
        _ => true,
    }
}

const fn sets_padding(change: &PreferencesChange) -> bool {
    matches!(
        change,
        PreferencesChange::SetPadding(_) | PreferencesChange::SetPaddingSides { .. }
    )
}

/// The side of `sides` that the control `node` sets.
fn side<'a>(node: &NodeId, sides: &'a mut Margins) -> Option<&'a mut u32> {
    match ControlId::parse(node.key("row")?)? {
        ControlId::PaddingTop => Some(&mut sides.top),
        ControlId::PaddingRight => Some(&mut sides.right),
        ControlId::PaddingBottom => Some(&mut sides.bottom),
        ControlId::PaddingLeft => Some(&mut sides.left),
        _ => None,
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
