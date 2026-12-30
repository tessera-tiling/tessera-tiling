// SPDX-License-Identifier: GPL-3.0-or-later
//! Candidate enumeration and freshness for a refused exchange.

use crate::CoreError;
use crate::commands::stage_swap;
use crate::error::ExchangeRefusal;
use crate::model::{ArrangementMode, LayoutChoice, OutputId, Session};

use super::{LayoutId, SwapChoice, WindowId};

/// The affected arrangements and window facts captured when a swap was refused.
#[derive(Clone, Debug, PartialEq)]
pub struct SwapWitness {
    before: Session,
    outputs: Vec<OutputId>,
}

impl SwapWitness {
    /// Whether the affected arrangements and windows still match the refusal.
    pub fn is_current(&self, state: &Session) -> bool {
        self.matches(state, false, false)
    }

    /// Tracks the same arrangement while its requested frames are being observed.
    pub fn is_current_after_motion(&self, state: &Session) -> bool {
        self.matches(state, true, false)
    }
    /// Whether only geometry or limits changed while the arrangement was applied.
    pub fn has_same_arrangement(&self, state: &Session) -> bool {
        self.matches(state, true, true)
    }

    /// Captures these same outputs in another state of the same operation.
    pub fn rebase(&self, state: &Session) -> Self {
        Self {
            before: state.clone(),
            outputs: self.outputs.clone(),
        }
    }

    /// The outputs whose arrangements this operation affects.
    pub fn outputs(&self) -> &[OutputId] {
        &self.outputs
    }

    /// Temporary diagnostic: names the captured facts that differ in `state`, without any
    /// window identity, title or value.
    pub fn changed_facts(&self, state: &Session) -> Vec<(Option<WindowId>, &'static str)> {
        let before = &self.before;
        let mut facts = Vec::new();
        let mut note = |window: Option<WindowId>, fact: &'static str, differs: bool| {
            if differs {
                facts.push((window, fact));
            }
        };
        note(None, "epoch", before.epoch != state.epoch);
        note(None, "validity", before.validity != state.validity);
        note(None, "workspace", before.workspace != state.workspace);
        note(None, "policy", before.policy != state.policy);
        for &output in &self.outputs {
            let old_key = before.area_key(before.workspace, output);
            let new_key = state.area_key(state.workspace, output);
            let (old, new) = (before.areas.get(&old_key), state.areas.get(&new_key));
            note(None, "area-key", old_key != new_key);
            note(None, "area-presence", old.is_some() != new.is_some());
            note(None, "rank", old.map(|a| &a.rank) != new.map(|a| &a.rank));
            note(
                None,
                "weights",
                old.map(|a| &a.weights) != new.map(|a| &a.weights),
            );
            note(None, "bsp", old.map(|a| &a.bsp) != new.map(|a| &a.bsp));
            note(
                None,
                "previous-main",
                old.map(|a| a.previous_main) != new.map(|a| a.previous_main),
            );
            note(
                None,
                "output",
                before.output(output) != state.output(output),
            );
            note(
                None,
                "work-area",
                before.output_work_area(output) != state.output_work_area(output),
            );
            note(
                None,
                "layout",
                before.effective(Some(output)) != state.effective(Some(output)),
            );
            let members = before.tiled_window_ids(output);
            note(None, "members", members != state.tiled_window_ids(output));
            for id in members {
                let (Some(old), Some(new)) = (before.window(id), state.window(id)) else {
                    note(Some(id), "presence", true);
                    continue;
                };
                let (a, b) = (&old.observed, &new.observed);
                for (fact, differs) in [
                    ("observed.output", a.output != b.output),
                    ("observed.membership", a.membership != b.membership),
                    ("observed.frame", a.frame != b.frame),
                    ("observed.client", a.client != b.client),
                    ("observed.extents", a.extents != b.extents),
                    ("observed.identity", a.identity != b.identity),
                    ("observed.own_process", a.own_process != b.own_process),
                    ("observed.minimized", a.minimized != b.minimized),
                    ("observed.off_space", a.off_space != b.off_space),
                    ("observed.fullscreen", a.fullscreen != b.fullscreen),
                    ("observed.maximized", a.maximized != b.maximized),
                    ("observed.parent", a.parent != b.parent),
                    ("observed.modal", a.modal != b.modal),
                    ("observed.fixed_size", a.fixed_size != b.fixed_size),
                    ("observed.minimum_size", a.minimum_size != b.minimum_size),
                    ("observed.maximum_size", a.maximum_size != b.maximum_size),
                    ("intent", old.intent != new.intent),
                    ("model", old.model != new.model),
                ] {
                    note(Some(id), fact, differs);
                }
            }
        }
        facts
    }

    /// Reverses the operation's still-owned changes without discarding later window or output edits.
    pub fn rollback_unconfirmed(
        &self,
        after: &Self,
        current: &Session,
        pair: [WindowId; 2],
    ) -> (Session, bool) {
        self.rollback_unconfirmed_except(after, current, pair, None)
    }

    /// Reverses still-owned changes while leaving a window under an explicit gesture alone.
    pub fn rollback_unconfirmed_except(
        &self,
        after: &Self,
        current: &Session,
        pair: [WindowId; 2],
        preserve: Option<WindowId>,
    ) -> (Session, bool) {
        let mut restored = current.clone();
        let mut complete = true;
        let old_outputs = pair.map(|id| self.before.window(id).map(|window| window.output()));
        if old_outputs[0] != old_outputs[1] {
            for (id, target) in pair.into_iter().zip(old_outputs) {
                if preserve == Some(id) {
                    continue;
                }
                let Some(target) = target else {
                    continue;
                };
                let Some((now, expected)) = current.window(id).zip(after.before.window(id)) else {
                    continue;
                };
                if now.output() == expected.output()
                    && now.observed.identity == expected.observed.identity
                    && now.output() != target
                    && (current.output(target).is_none()
                        || restored.move_window_to_output(id, target).is_err())
                {
                    complete = false;
                }
            }
        }
        for &output in &self.outputs {
            let key = self.before.area_key(self.before.workspace, output);
            if key != after.before.area_key(after.before.workspace, output)
                || key != current.area_key(current.workspace, output)
            {
                continue;
            }
            let old = self.before.areas.get(&key);
            let expected = after.before.areas.get(&key);
            let actual = current.areas.get(&key);
            if old_outputs.contains(&Some(output)) {
                let old_rank = old.map(|area| area.rank.as_slice()).unwrap_or_default();
                let expected_rank = expected
                    .map(|area| area.rank.as_slice())
                    .unwrap_or_default();
                let actual_rank = actual.map(|area| area.rank.as_slice()).unwrap_or_default();
                let still_here = |id: &WindowId| {
                    if preserve == Some(*id) {
                        return false;
                    }
                    current
                        .window(*id)
                        .zip(after.before.window(*id))
                        .is_some_and(|(window, expected)| {
                            window.output() == output
                                && current.is_window_tiled(window)
                                && window.observed.identity == expected.observed.identity
                        })
                };
                let expected_known: Vec<_> = expected_rank
                    .iter()
                    .copied()
                    .filter(|id| old_rank.contains(id) && still_here(id))
                    .collect();
                let actual_known: Vec<_> = actual_rank
                    .iter()
                    .copied()
                    .filter(|id| old_rank.contains(id) && still_here(id))
                    .collect();
                if expected_known == actual_known {
                    let ordered: Vec<_> = old_rank
                        .iter()
                        .copied()
                        .filter(|id| {
                            if preserve == Some(*id) {
                                return false;
                            }
                            restored
                                .areas
                                .get(&key)
                                .is_some_and(|area| area.rank.contains(id))
                                && restored
                                    .window(*id)
                                    .zip(after.before.window(*id))
                                    .is_some_and(|(window, expected)| {
                                        window.output() == output
                                            && restored.is_window_tiled(window)
                                            && window.observed.identity
                                                == expected.observed.identity
                                    })
                        })
                        .collect();
                    let mut ordered_ids = ordered.iter().copied();
                    if let Some(area) = restored.areas.get_mut(&key) {
                        for id in &mut area.rank {
                            if ordered.contains(id)
                                && let Some(next) = ordered_ids.next()
                            {
                                *id = next;
                            }
                        }
                    }
                }
            }
            if let Some(area) = restored.areas.get_mut(&key) {
                if actual.map(|area| &area.weights) == expected.map(|area| &area.weights) {
                    area.weights = old.map(|area| area.weights.clone()).unwrap_or_default();
                }
                if actual.and_then(|area| area.bsp.as_ref())
                    == expected.and_then(|area| area.bsp.as_ref())
                {
                    area.bsp = old.and_then(|area| area.bsp.clone());
                }
                if actual.and_then(|area| area.previous_main)
                    == expected.and_then(|area| area.previous_main)
                {
                    area.previous_main = old.and_then(|area| area.previous_main);
                }
            }
            let slot = self.before.layout_slot(Some(output));
            if slot == after.before.layout_slot(Some(output))
                && slot == current.layout_slot(Some(output))
                && current.layouts.get(&slot) == after.before.layouts.get(&slot)
            {
                match self.before.layouts.get(&slot) {
                    Some(layout) => {
                        restored.layouts.insert(slot, layout.clone());
                    }
                    None => {
                        restored.layouts.remove(&slot);
                    }
                }
            }
        }
        (restored, complete)
    }
    fn matches(&self, state: &Session, motion: bool, ignore_limits: bool) -> bool {
        let before = &self.before;
        if before.epoch != state.epoch
            || before.validity != state.validity
            || before.workspace != state.workspace
            || before.policy != state.policy
        {
            return false;
        }
        self.outputs.iter().all(|&output| {
            let old_key = before.area_key(before.workspace, output);
            let new_key = state.area_key(state.workspace, output);
            let old_area = before
                .areas
                .get(&old_key)
                .map(|area| (&area.rank, &area.weights, &area.bsp, area.previous_main));
            let new_area = state
                .areas
                .get(&new_key)
                .map(|area| (&area.rank, &area.weights, &area.bsp, area.previous_main));
            let old_members = before.tiled_window_ids(output);
            old_key == new_key
                && before.output(output) == state.output(output)
                && before.output_work_area(output) == state.output_work_area(output)
                && before.effective(Some(output)) == state.effective(Some(output))
                && old_area == new_area
                && old_members == state.tiled_window_ids(output)
                && old_members
                    .iter()
                    .all(|id| match (before.window(*id), state.window(*id)) {
                        (Some(old), Some(now)) if motion => {
                            let mut old_observed = old.observed.clone();
                            let mut new_observed = now.observed.clone();
                            old_observed.frame = None;
                            new_observed.frame = None;
                            old_observed.client = None;
                            new_observed.client = None;
                            old_observed.output = new_observed.output;
                            if ignore_limits {
                                old_observed.minimum_size = None;
                                new_observed.minimum_size = None;
                                old_observed.maximum_size = None;
                                new_observed.maximum_size = None;
                            }
                            old.output() == now.output()
                                && (ignore_limits || old.model == now.model)
                                && old_observed == new_observed
                        }
                        (old, now) => old == now,
                    })
        })
    }
}

/// The affected pre-exchange state and the confirmed post-exchange state.
#[derive(Clone, Debug, PartialEq)]
pub struct SwapInverse {
    before: SwapWitness,
    after: SwapWitness,
    pair: [WindowId; 2],
}

impl SwapInverse {
    /// Whether the confirmed arrangement still permits this inverse.
    pub fn is_current(&self, current: &Session) -> bool {
        self.after.is_current(current)
    }
    /// The layout previously selected on the affected output.
    pub fn previous_choice(&self, output: OutputId) -> SwapChoice {
        let slot = self.before.before.effective(Some(output));
        match slot.custom_key() {
            Some(key) => SwapChoice::Custom(key.to_owned()),
            None => SwapChoice::Builtin(slot.layout()),
        }
    }
    /// Restores only the affected layout slots and ordering, when the result is still current.
    pub fn restore(&self, current: &Session) -> Result<Session, CoreError> {
        if !self.after.is_current(current) {
            return Err(CoreError::Unhandled);
        }
        let mut restored = stage_swap(current, self.pair[0], self.pair[1])?;
        for &output in &self.before.outputs {
            let key = self
                .before
                .before
                .area_key(self.before.before.workspace, output);
            match self.before.before.areas.get(&key) {
                Some(old) => {
                    let area = restored.areas.entry(key).or_default();
                    area.rank.clone_from(&old.rank);
                    area.weights.clone_from(&old.weights);
                    area.bsp.clone_from(&old.bsp);
                    area.previous_main = old.previous_main;
                }
                None => {
                    if let Some(area) = restored.areas.get_mut(&key) {
                        area.rank.clear();
                        area.weights.clear();
                        area.bsp = None;
                        area.previous_main = None;
                    }
                }
            }
            let slot = self.before.before.layout_slot(Some(output));
            match self.before.before.layouts.get(&slot) {
                Some(old) => {
                    restored.layouts.insert(slot, old.clone());
                }
                None => {
                    restored.layouts.remove(&slot);
                }
            }
        }
        Ok(restored)
    }
}

impl SwapWitness {
    /// Captures an inverse after the backend has confirmed the exchange.
    pub fn inverse(&self, confirmed: &Session, pair: [WindowId; 2]) -> SwapInverse {
        SwapInverse {
            before: self.clone(),
            after: SwapWitness {
                before: confirmed.clone(),
                outputs: self.outputs.clone(),
            },
            pair,
        }
    }
}
/// The isolated candidate inputs for one refused exchange.
pub struct SwapSearchPlan {
    pub staged: Session,
    pub outputs: Vec<OutputId>,
    pub choices: Vec<(SwapChoice, usize)>,
    pub witness: SwapWitness,
    target: OutputId,
}

impl SwapSearchPlan {
    /// Validates the refused destinations and enumerates the available choices.
    pub fn new(
        state: &Session,
        refusal: &ExchangeRefusal,
        custom_keys: Vec<String>,
    ) -> Result<Self, CoreError> {
        let [left, right] = refusal.destinations.as_slice() else {
            return Err(CoreError::Unhandled);
        };
        let staged = stage_swap(state, left.window, right.window)?;
        if refusal.destinations.iter().any(|destination| {
            staged.window(destination.window).is_none_or(|window| {
                window.output() != destination.output
                    || destination.rank.is_some_and(|rank| {
                        rank.checked_sub(1).and_then(|index| {
                            staged
                                .tiled_window_ids(destination.output)
                                .get(index)
                                .copied()
                        }) != Some(destination.window)
                    })
            })
        }) {
            return Err(CoreError::Unhandled);
        }
        let outputs = match state.policy.arrangement {
            ArrangementMode::Shared => state.tiled_outputs(),
            ArrangementMode::IndependentPerOutput => {
                let mut outputs = vec![refusal.output];
                for destination in &refusal.destinations {
                    if !outputs.contains(&destination.output) {
                        outputs.push(destination.output);
                    }
                }
                outputs
            }
        };
        let cycle = state.configured_layouts();
        let mut outside = LayoutId::ALL;
        outside.sort_unstable_by_key(|layout| layout.key());
        let mut choices: Vec<_> = cycle
            .iter()
            .copied()
            .chain(outside.into_iter().filter(|layout| !cycle.contains(layout)))
            .filter(|layout| {
                *layout != LayoutId::Floating
                    && ((state.policy.custom_layouts
                        && state.custom_layout_key(Some(refusal.output)).is_some())
                        || *layout != refusal.layout)
            })
            .map(|layout| {
                (
                    SwapChoice::Builtin(layout),
                    cycle
                        .iter()
                        .position(|id| *id == layout)
                        .unwrap_or(usize::MAX),
                )
            })
            .collect();
        choices.extend(
            custom_keys
                .into_iter()
                .filter(|_| state.policy.custom_layouts)
                .map(|key| (SwapChoice::Custom(key), usize::MAX)),
        );
        let witness = SwapWitness {
            before: state.clone(),
            outputs: outputs.clone(),
        };
        Ok(Self {
            staged,
            outputs,
            choices,
            witness,
            target: refusal.output,
        })
    }
    /// Builds one eligible candidate without changing the live session.
    pub fn candidate(&self, choice: &SwapChoice) -> Option<Session> {
        if !self
            .choices
            .iter()
            .any(|(available, _)| available == choice)
        {
            return None;
        }
        let mut candidate = self.staged.clone();
        match choice {
            SwapChoice::Builtin(layout) => {
                candidate.set_layout_choice(Some(self.target), LayoutChoice::Native);
                candidate.set_output_layout(self.target, *layout);
            }
            SwapChoice::Custom(key) => {
                candidate.set_layout_choice(Some(self.target), LayoutChoice::Custom(key.clone()))
            }
        }
        Some(candidate)
    }
}
