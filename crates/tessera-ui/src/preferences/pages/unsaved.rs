// SPDX-License-Identifier: GPL-3.0-or-later
//! The input a control shows until the session takes it, and the model the rest of its page
//! follows meanwhile.

use std::borrow::Cow;

use crate::preferences::capture;
use crate::preferences::edit::{ControlId, Edit};
use crate::preferences::pages::driver::PageEffect;
use crate::preferences::window_controller::values::asked_over;
use crate::preferences::{ChangeFailure, Margins, PreferencesChange, PreferencesModel};
use crate::toolkit::component::{ChoiceOption, NodeKind, NodeState, TreeNode};
use crate::toolkit::id::NodeId;
use crate::view_model::PreferencesDraft;

/// The input the user gave one control.
struct Unsaved {
    input: Edit,
    /// The key of the option picked: its place moves when the options change.
    option: Option<String>,
    /// The change the session could not write, as its retry asks for it. It can carry the values of
    /// other controls, which are never read back from here: see [`give`].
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
            (Edit::Number(_) | Edit::Step { .. } | Edit::Press, _) => {}
        }
    }
}

/// The input the user gave each control of a page and the session has not taken yet, the last one
/// last: two controls can set the same thing, so the newest one counts.
#[derive(Default)]
pub struct UnsavedInputs {
    kept: Vec<(NodeId, Unsaved)>,
    taken_back: Vec<TakenBack>,
}

/// A change the session could not write, whose value the user took back since: it is not asked
/// again.
#[derive(Clone, Debug, PartialEq)]
pub struct TakenBack {
    pub change: PreferencesChange,
    /// What is still to be asked in its place: the four sides of the padding are written together,
    /// and another one can wait for its retry.
    pub left: Option<PreferencesChange>,
}

impl UnsavedInputs {
    fn insert(&mut self, node: NodeId, kept: Unsaved) {
        self.remove(&node);
        self.kept.push((node, kept));
    }

    /// `control` shows `input` in place of what it kept before; a radio also takes the place of
    /// the other radios of its row.
    pub(super) fn keep(&mut self, control: &TreeNode, input: Edit) {
        if control.kind == NodeKind::Radio {
            self.kept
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
        // One distance for the whole screen takes the place of each side given before it.
        if matches!(change, PreferencesChange::SetPadding(_)) {
            self.forget_padding_before(node);
        }
        if let Some((_, kept)) = self.kept.iter_mut().find(|(id, _)| id == node) {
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
        let held = self.kept.len();
        self.kept.retain(|(id, _)| id != node);
        self.kept.len() < held
    }

    /// The user takes the input of `node` back, over what the session holds in `saved`. The answer
    /// is whether there was one; [`taken_back`](Self::taken_back) says what is not asked again.
    pub fn take_back(&mut self, node: &NodeId, saved: &PreferencesModel) -> bool {
        let failed = self.get(node).and_then(|kept| kept.failed.clone());
        let held = self.remove(node);
        if let Some(change) = failed {
            let left = sets_padding(&change).then(|| self.padding_left(saved));
            self.taken_back.push(TakenBack {
                change,
                left: left.flatten(),
            });
        }
        held
    }

    /// The padding the page still shows without the session holding it. The last control that was
    /// given a part of it hears the answer to its retry.
    fn padding_left(&mut self, saved: &PreferencesModel) -> Option<PreferencesChange> {
        let mut shown = saved.clone();
        self.apply(&mut shown);
        let failed = self.kept.iter_mut().rev().map(|(_, kept)| &mut kept.failed);
        let last = failed.flatten().find(|change| sets_padding(change))?;
        if matches!(last, PreferencesChange::SetPaddingSides { .. }) {
            *last = all_sides(shown.general.screen_padding);
        }
        Some(last.clone())
    }

    /// What the user took back since the last call.
    pub fn taken_back(&mut self) -> impl Iterator<Item = PageEffect> + use<> {
        std::mem::take(&mut self.taken_back)
            .into_iter()
            .map(PageEffect::TakenBack)
    }

    fn get(&self, node: &NodeId) -> Option<&Unsaved> {
        let of_node = self.kept.iter().find(|(id, _)| id == node);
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
        self.kept
            .iter()
            .find(|(_, kept)| kept.failed.as_ref() == Some(change))
            .map(|(node, _)| node.clone())
    }

    /// The session went from `before` to `now`. A value it could not write belongs to the one
    /// setting its control was given: it gives way when that setting is no longer the one it was
    /// asked over.
    pub fn follow(&mut self, before: &PreferencesModel, now: &PreferencesModel) {
        let (mut was, mut is) = (before.general.screen_padding, now.general.screen_padding);
        self.kept.retain_mut(|(node, kept)| {
            let Some(change) = kept.failed.take() else {
                return true;
            };
            let again = asked_over(change.clone(), before, now);
            kept.failed = if matches!(change, PreferencesChange::SetPaddingSides { .. }) {
                // The side can be the one of the file and still cover an older distance.
                let same = side(node, &mut was) == side(node, &mut is);
                same.then(|| again.unwrap_or(all_sides(is)))
            } else {
                again
            };
            kept.failed()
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
        let at = self.kept.iter().position(|(id, _)| id == node);
        let newer = self.kept.split_off(at.unwrap_or(self.kept.len()));
        self.kept
            .retain(|(_, kept)| !kept.failed.as_ref().is_some_and(sets_padding));
        self.kept.extend(newer);
    }

    /// `saved` with the values the session could not write: what the page shows, so every control
    /// that depends on another one follows the value the reader sees.
    pub(super) fn over<'a>(&self, saved: &'a PreferencesDraft) -> Cow<'a, PreferencesDraft> {
        let mut shown = Cow::Borrowed(saved);
        if self.kept.iter().any(|(_, kept)| kept.failed()) {
            self.apply(&mut shown.to_mut().model.preferences);
        }
        shown
    }

    /// Draw a model-backed page from the same snapshot used to retire stale edits.
    /// Keep the unmodified snapshot for the next comparison.
    pub(super) fn refresh(
        &mut self,
        saved: &mut PreferencesModel,
        next: PreferencesModel,
    ) -> PreferencesModel {
        self.follow(saved, &next);
        *saved = next;
        let mut shown = saved.clone();
        self.apply(&mut shown);
        shown
    }

    /// Puts the values the session could not write in `model`.
    pub fn apply(&self, model: &mut PreferencesModel) {
        for (node, kept) in &self.kept {
            if let Some(change) = &kept.failed {
                give(model, node, change);
            }
        }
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
                .kept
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

const fn all_sides(sides: Margins) -> PreferencesChange {
    let Margins {
        top,
        right,
        bottom,
        left,
    } = sides;
    PreferencesChange::SetPaddingSides {
        top,
        right,
        bottom,
        left,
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
