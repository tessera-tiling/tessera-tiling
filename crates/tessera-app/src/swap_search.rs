// SPDX-License-Identifier: GPL-3.0-or-later
//! Coordinates isolated custom-layout candidates for a refused exchange.
use std::collections::{BTreeMap, BTreeSet, VecDeque};

use crate::{ActiveCustomLayout, AppError, CustomLayoutPort, LayoutResult, message_ids};
use tessera_core::commands::stage_swap;
use tessera_core::error::ExchangeRefusal;
use tessera_core::layout::{
    LayoutId, Placement, SwapCandidateOutput, SwapChoice, SwapRanking, SwapSearchResult, WindowId,
    score_swap_candidate,
};
use tessera_core::model::{ArrangementMode, LayoutChoice};
use tessera_core::{OutputId, Session};
use tessera_i18n::Localizer;

/// A completed search and the refusal it answers.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SwapSearchOutcome {
    pub refusal: ExchangeRefusal,
    pub result: SwapSearchResult,
}
struct Candidate {
    choice: SwapChoice,
    session: Session,
    waiting: BTreeMap<OutputId, ActiveCustomLayout>,
    frames: BTreeMap<OutputId, Vec<Placement>>,
    mains: BTreeMap<OutputId, Option<WindowId>>,
}

/// One in-memory search. Candidate jobs never write a live layout or session.
pub struct SwapSearch {
    before: Session,
    staged: Session,
    refusal: ExchangeRefusal,
    outputs: Vec<OutputId>,
    old_frames: BTreeMap<OutputId, Vec<Placement>>,
    ranking: SwapRanking,
    queued: VecDeque<SwapChoice>,
    active: Option<Candidate>,
    generation: u64,
    incomplete: bool,
    invalidated: bool,
}

impl SwapSearch {
    /// The refused exchange being searched.
    pub fn refusal(&self) -> &ExchangeRefusal {
        &self.refusal
    }
    pub fn begin(
        port: &mut dyn CustomLayoutPort,
        state: &Session,
        refusal: &ExchangeRefusal,
        localizer: &Localizer,
        generation: u64,
        allow_custom: bool,
    ) -> Result<Self, AppError> {
        let [left, right] = refusal.destinations.as_slice() else {
            return Err(AppError::new(message_ids::COMMAND_UNAVAILABLE));
        };
        let staged = stage_swap(state, left.window, right.window)
            .map_err(|error| AppError::command(&error))?;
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
            return Err(AppError::new(message_ids::COMMAND_UNAVAILABLE));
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
        let mut old_frames = BTreeMap::new();
        let mut incomplete = false;
        for &output in &outputs {
            let frames =
                if state.policy.custom_layouts && state.custom_layout_key(Some(output)).is_some() {
                    state
                        .tiled_window_ids(output)
                        .into_iter()
                        .map(|window| {
                            Some(Placement {
                                window,
                                frame: state.window(window)?.observed.frame?,
                            })
                        })
                        .collect::<Option<Vec<_>>>()
                } else {
                    state.placements_for_output(output).ok()
                };
            if let Some(frames) = frames {
                old_frames.insert(output, frames);
            } else {
                incomplete = true;
            }
        }
        let cycle = state.configured_layouts();
        let mut outside = LayoutId::ALL;
        outside.sort_unstable_by_key(|layout| layout.key());
        let mut entries: Vec<_> = cycle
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
        if allow_custom {
            entries.extend(
                port.keys()
                    .into_iter()
                    .map(|key| (SwapChoice::Custom(key), usize::MAX)),
            );
        }
        let queued = entries.iter().map(|(choice, _)| choice.clone()).collect();
        let ranking = SwapRanking::new(entries);
        port.clear_swap_trials();
        let mut search = Self {
            before: state.clone(),
            staged,
            refusal: refusal.clone(),
            outputs,
            old_frames,
            ranking,
            queued,
            active: None,
            generation,
            incomplete,
            invalidated: false,
        };
        search.start_next(port, localizer);
        Ok(search)
    }

    fn start_next(&mut self, port: &mut dyn CustomLayoutPort, localizer: &Localizer) {
        while self.active.is_none() {
            let Some(choice) = self.queued.pop_front() else {
                break;
            };
            let mut session = self.staged.clone();
            match &choice {
                SwapChoice::Builtin(layout) => {
                    session.set_layout_choice(Some(self.refusal.output), LayoutChoice::Native);
                    session.set_output_layout(self.refusal.output, *layout);
                }
                SwapChoice::Custom(key) => session.set_layout_choice(
                    Some(self.refusal.output),
                    LayoutChoice::Custom(key.clone()),
                ),
            }
            let mut candidate = Candidate {
                choice: choice.clone(),
                session,
                waiting: BTreeMap::new(),
                frames: BTreeMap::new(),
                mains: BTreeMap::new(),
            };
            let mut failed = false;
            let mut unfit = false;
            for &output in &self.outputs {
                if let Some(script_key) = candidate.session.custom_layout_key(Some(output)) {
                    let script = port
                        .layout(script_key)
                        .cloned()
                        .or_else(|| port.load(script_key, localizer).ok());
                    let Some(script) = script else {
                        failed = true;
                        break;
                    };
                    if port
                        .start_swap_trial(
                            self.generation,
                            script.clone(),
                            output,
                            &candidate.session,
                        )
                        .is_err()
                    {
                        failed = true;
                        break;
                    }
                    candidate.waiting.insert(output, script);
                } else {
                    match candidate.session.placements_for_output(output) {
                        Ok(frames) => {
                            let main = candidate
                                .session
                                .effective(Some(output))
                                .layout()
                                .is_paned()
                                .then(|| frames.first().map(|p| p.window))
                                .flatten();
                            candidate.frames.insert(output, frames);
                            candidate.mains.insert(output, main);
                        }
                        Err(_) => {
                            unfit = true;
                            break;
                        }
                    }
                }
            }
            if failed || self.incomplete {
                port.clear_swap_trials();
                self.ranking.answer(&choice, Err(()));
            } else if unfit {
                port.clear_swap_trials();
                self.ranking.answer(&choice, Ok(None));
            } else {
                let ready = candidate.waiting.is_empty();
                self.active = Some(candidate);
                if ready {
                    self.finish_candidate();
                }
            }
        }
    }

    pub fn poll(
        &mut self,
        port: &mut dyn CustomLayoutPort,
        state: &Session,
        localizer: &Localizer,
    ) -> SwapSearchResult {
        if self.invalidated {
            return SwapSearchResult::Incomplete;
        }
        let mut expected = self.before.clone();
        expected.observed_seq = state.observed_seq;
        if expected != *state {
            self.invalidated = true;
            port.clear_swap_trials();
            self.active = None;
            self.queued.clear();
            return SwapSearchResult::Incomplete;
        }
        while let Some((generation, job)) = port.next_swap_trial(localizer) {
            if generation != self.generation {
                continue;
            }
            let Some(candidate) = self.active.as_mut() else {
                continue;
            };
            let Some(script) = candidate.waiting.remove(&job.output) else {
                continue;
            };
            let current = port.load(&script.key, localizer).ok();
            let still_current = current.is_some_and(|current| current.source == script.source)
                && port.layout(&script.key).is_none_or(|active| {
                    active.source == script.source && active.state == script.state
                });
            let expected_ids: BTreeSet<_> = candidate
                .session
                .tiled_window_ids(job.output)
                .iter()
                .map(|id| id.raw().to_string())
                .collect();
            let actual_ids: BTreeSet<_> = job.window_ids.iter().cloned().collect();
            if !still_current
                || job.layout.source != script.source
                || job.layout.state != script.state
                || expected_ids != actual_ids
            {
                port.clear_swap_trials();
                self.ranking.answer(&candidate.choice, Err(()));
                self.active = None;
                self.start_next(port, localizer);
                continue;
            }
            match job.result {
                LayoutResult::Done(done) => {
                    candidate.mains.insert(job.output, done.main_window);
                    candidate.frames.insert(job.output, done.placements);
                }
                LayoutResult::Failed { .. } => {
                    port.clear_swap_trials();
                    self.ranking.answer(&candidate.choice, Err(()));
                    self.active = None;
                    self.start_next(port, localizer);
                    continue;
                }
            }
            if candidate.waiting.is_empty() {
                self.finish_candidate();
                self.start_next(port, localizer);
            }
        }
        let result = self.ranking.result();
        if self.incomplete && result == SwapSearchResult::NoFit {
            SwapSearchResult::Incomplete
        } else {
            result
        }
    }

    fn finish_candidate(&mut self) {
        let Some(candidate) = self.active.take() else {
            return;
        };
        let plans: Option<Vec<_>> = self
            .outputs
            .iter()
            .map(|output| {
                Some(SwapCandidateOutput {
                    output: *output,
                    before: self.old_frames.get(output)?,
                    after: candidate.frames.get(output)?,
                    main: *candidate.mains.get(output)?,
                })
            })
            .collect();
        let [left, right] = self.refusal.destinations.as_slice() else {
            return;
        };
        let score = plans.and_then(|plans| {
            score_swap_candidate(&candidate.session, &plans, left.window, right.window)
        });
        self.ranking.answer(&candidate.choice, Ok(score));
    }
}
