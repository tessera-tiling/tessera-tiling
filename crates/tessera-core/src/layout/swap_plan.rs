// SPDX-License-Identifier: GPL-3.0-or-later
//! Candidate enumeration and freshness for a refused exchange.

use crate::CoreError;
use crate::commands::stage_swap;
use crate::error::ExchangeRefusal;
use crate::model::{ArrangementMode, OutputId, Session};

use super::{LayoutId, SwapChoice};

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

/// The isolated candidate inputs for one refused exchange.
pub struct SwapSearchPlan {
    pub staged: Session,
    pub outputs: Vec<OutputId>,
    pub choices: Vec<(SwapChoice, usize)>,
    pub witness: SwapWitness,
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
        })
    }
}
