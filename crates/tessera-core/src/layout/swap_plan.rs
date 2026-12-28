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
                .map(|area| (&area.rank, &area.weights, &area.bsp));
            let new_area = state
                .areas
                .get(&new_key)
                .map(|area| (&area.rank, &area.weights, &area.bsp));
            let old_members = before.tiled_window_ids(output);
            old_key == new_key
                && before.output(output) == state.output(output)
                && before.output_work_area(output) == state.output_work_area(output)
                && before.effective(Some(output)) == state.effective(Some(output))
                && old_area == new_area
                && old_members == state.tiled_window_ids(output)
                && old_members
                    .iter()
                    .all(|id| before.window(*id) == state.window(*id))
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
                }
                None => {
                    if let Some(area) = restored.areas.get_mut(&key) {
                        area.rank.clear();
                        area.weights.clear();
                        area.bsp = None;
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
            .filter(|layout| *layout != refusal.layout && *layout != LayoutId::Floating)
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
