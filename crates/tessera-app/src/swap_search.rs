// SPDX-License-Identifier: GPL-3.0-or-later
//! Coordinates isolated custom-layout candidates for a refused exchange.
use std::collections::{BTreeMap, BTreeSet, VecDeque};

use crate::{ActiveCustomLayout, AppError, CustomLayoutPort, LayoutResult};
use tessera_core::error::ExchangeRefusal;
use tessera_core::layout::{
    Placement, SwapCandidateOutput, SwapChoice, SwapRanking, SwapSearchPlan, SwapSearchResult,
    SwapWitness, WindowId, score_swap_candidate,
};
use tessera_core::{OutputId, Session};
use tessera_i18n::Localizer;

/// A completed search and the refusal it answers.
#[derive(Clone, Debug, PartialEq)]
pub struct SwapSearchOutcome {
    pub refusal: ExchangeRefusal,
    pub result: SwapSearchResult,
    pub id: String,
    pub witness: Option<SwapWitness>,
    pub(crate) before_frames: BTreeMap<OutputId, Vec<Placement>>,
    pub(crate) after_frames: BTreeMap<OutputId, Vec<Placement>>,
    pub(crate) scripts: Vec<ScriptRevision>,
    pub(crate) original_scripts: Vec<ScriptRevision>,
}
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ScriptRevision {
    layout: ActiveCustomLayout,
    active: bool,
}

impl ScriptRevision {
    fn capture(port: &dyn CustomLayoutPort, localizer: &Localizer, key: &str) -> Option<Self> {
        let active = port.layout(key).cloned();
        let layout = active.clone().or_else(|| port.load(key, localizer).ok())?;
        Some(Self {
            layout,
            active: active.is_some(),
        })
    }

    pub(crate) fn is_current(&self, port: &dyn CustomLayoutPort, localizer: &Localizer) -> bool {
        let disk = port.load(&self.layout.key, localizer).ok();
        let active = port.layout(&self.layout.key);
        disk.is_some_and(|layout| layout.source == self.layout.source)
            && match (self.active, active) {
                (false, None) => true,
                (true, Some(layout)) => {
                    layout.source == self.layout.source && layout.state == self.layout.state
                }
                _ => false,
            }
    }
}

impl SwapSearchOutcome {
    pub(crate) fn requires_custom_access(&self) -> bool {
        !self.scripts.is_empty()
            || matches!(&self.result, SwapSearchResult::Found(SwapChoice::Custom(_)))
    }

    pub(crate) fn is_current(
        &self,
        state: &Session,
        port: &dyn CustomLayoutPort,
        localizer: &Localizer,
    ) -> bool {
        self.witness
            .as_ref()
            .is_some_and(|witness| witness.is_current(state))
            && self
                .scripts
                .iter()
                .all(|script| script.is_current(port, localizer))
    }
}
struct Candidate {
    choice: SwapChoice,
    session: Session,
    waiting: BTreeMap<OutputId, ActiveCustomLayout>,
    frames: BTreeMap<OutputId, Vec<Placement>>,
    mains: BTreeMap<OutputId, Option<WindowId>>,
    scripts: Vec<ScriptRevision>,
}

/// One in-memory search. Candidate jobs never write a live layout or session.
pub struct SwapSearch {
    plan: SwapSearchPlan,
    refusal: ExchangeRefusal,
    old_frames: BTreeMap<OutputId, Vec<Placement>>,
    ranking: SwapRanking,
    queued: VecDeque<SwapChoice>,
    baseline_scripts: Vec<ScriptRevision>,
    candidate_scripts: BTreeMap<SwapChoice, Vec<ScriptRevision>>,
    best_frames: Option<BTreeMap<OutputId, Vec<Placement>>>,
    restored_candidate: Option<Session>,
    active: Option<Candidate>,
    generation: u64,
    allow_custom: bool,
    incomplete: bool,
    invalidated: bool,
}

impl SwapSearch {
    pub(crate) fn requires_custom_access(&self) -> bool {
        self.allow_custom
    }

    /// The refused exchange being searched.
    pub fn refusal(&self) -> &ExchangeRefusal {
        &self.refusal
    }
    /// The facts that keep this search current.
    pub fn witness(&self) -> &SwapWitness {
        &self.plan.witness
    }
    pub(crate) fn original_revisions(&self) -> Vec<ScriptRevision> {
        self.baseline_scripts.clone()
    }
    /// The original frames against which the candidates were scored.
    pub fn original_frames(&self) -> &BTreeMap<OutputId, Vec<Placement>> {
        &self.old_frames
    }
    /// The frames of the best fully evaluated candidate.
    pub fn selected_frames(&self) -> Option<&BTreeMap<OutputId, Vec<Placement>>> {
        self.best_frames.as_ref()
    }
    pub(crate) fn restored_candidate_matches(&self, state: &Session) -> bool {
        self.restored_candidate
            .as_ref()
            .is_some_and(|candidate| self.plan.witness.rebase(candidate).is_current(state))
    }
    pub(crate) fn revisions(&self, result: &SwapSearchResult) -> Vec<ScriptRevision> {
        let mut revisions = self.baseline_scripts.clone();
        if let SwapSearchResult::Found(choice) = result
            && let Some(scripts) = self.candidate_scripts.get(choice)
        {
            revisions.extend(scripts.iter().cloned());
        }
        revisions
    }
    pub fn begin(
        port: &mut dyn CustomLayoutPort,
        state: &Session,
        refusal: &ExchangeRefusal,
        localizer: &Localizer,
        generation: u64,
        allow_custom: bool,
    ) -> Result<Self, AppError> {
        Self::begin_inner(
            port,
            state,
            refusal,
            localizer,
            generation,
            allow_custom,
            None,
        )
    }

    /// Rechecks one previously offered choice without evaluating other candidates.
    pub fn begin_for_choice(
        port: &mut dyn CustomLayoutPort,
        state: &Session,
        refusal: &ExchangeRefusal,
        localizer: &Localizer,
        generation: u64,
        allow_custom: bool,
        choice: &SwapChoice,
    ) -> Result<Self, AppError> {
        Self::begin_inner(
            port,
            state,
            refusal,
            localizer,
            generation,
            allow_custom,
            Some((choice, None)),
        )
    }

    pub(crate) fn begin_for_restored_choice(
        port: &mut dyn CustomLayoutPort,
        state: &Session,
        refusal: &ExchangeRefusal,
        localizer: &Localizer,
        generation: u64,
        allow_custom: bool,
        candidate: (&SwapChoice, Session),
    ) -> Result<Self, AppError> {
        Self::begin_inner(
            port,
            state,
            refusal,
            localizer,
            generation,
            allow_custom,
            Some((candidate.0, Some(candidate.1))),
        )
    }
    fn begin_inner(
        port: &mut dyn CustomLayoutPort,
        state: &Session,
        refusal: &ExchangeRefusal,
        localizer: &Localizer,
        generation: u64,
        allow_custom: bool,
        candidate: Option<(&SwapChoice, Option<Session>)>,
    ) -> Result<Self, AppError> {
        if !allow_custom && state.policy.custom_layouts {
            return Err(AppError::new(crate::message_ids::COMMAND_UNAVAILABLE));
        }
        let allow_custom = allow_custom && state.policy.custom_layouts;
        let (choice, restored_candidate) =
            candidate.map_or((None, None), |(choice, restored)| (Some(choice), restored));
        let keys = if allow_custom {
            port.keys()
        } else {
            Vec::new()
        };
        let plan =
            SwapSearchPlan::new(state, refusal, keys).map_err(|error| AppError::command(&error))?;
        let mut entries: Vec<_> = plan
            .choices
            .iter()
            .filter(|(candidate, _)| choice.is_none_or(|selected| selected == candidate))
            .cloned()
            .collect();
        if entries.is_empty()
            && restored_candidate.is_some()
            && let Some(choice @ SwapChoice::Builtin(layout)) = choice
            && *layout != tessera_core::layout::LayoutId::Floating
        {
            entries.push((choice.clone(), usize::MAX));
        }
        if entries.is_empty() {
            return Err(AppError::new(crate::message_ids::COMMAND_UNAVAILABLE));
        }
        let mut old_frames = BTreeMap::new();
        let mut incomplete = false;
        for &output in &plan.outputs {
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
        let mut baseline_scripts = Vec::new();
        let mut missing_script = false;
        for &output in &plan.outputs {
            if allow_custom && let Some(key) = state.custom_layout_key(Some(output)) {
                if baseline_scripts
                    .iter()
                    .any(|revision: &ScriptRevision| revision.layout.key == key)
                {
                    continue;
                }
                match ScriptRevision::capture(port, localizer, key) {
                    Some(revision) => baseline_scripts.push(revision),
                    None => missing_script = true,
                }
            }
        }
        let queued = entries.iter().map(|(choice, _)| choice.clone()).collect();
        let ranking = SwapRanking::new(entries);
        port.clear_swap_trials();
        let mut search = Self {
            plan,
            refusal: refusal.clone(),
            old_frames,
            ranking,
            queued,
            baseline_scripts,
            candidate_scripts: BTreeMap::new(),
            best_frames: None,
            restored_candidate,
            active: None,
            generation,
            allow_custom,
            incomplete,
            invalidated: missing_script,
        };
        if !missing_script {
            search.start_next(port, localizer);
        }
        Ok(search)
    }

    fn start_next(&mut self, port: &mut dyn CustomLayoutPort, localizer: &Localizer) {
        while self.active.is_none() {
            let Some(choice) = self.queued.pop_front() else {
                break;
            };
            let session = self.restored_candidate.clone().unwrap_or_else(|| {
                self.plan
                    .candidate(&choice)
                    .expect("choice came from the plan")
            });
            let mut candidate = Candidate {
                choice: choice.clone(),
                session,
                waiting: BTreeMap::new(),
                frames: BTreeMap::new(),
                mains: BTreeMap::new(),
                scripts: Vec::new(),
            };
            let mut failed = false;
            let mut unfit = false;
            for &output in &self.plan.outputs {
                if self.allow_custom
                    && candidate.session.policy.custom_layouts
                    && let Some(script_key) = candidate.session.custom_layout_key(Some(output))
                {
                    let script = port
                        .layout(script_key)
                        .cloned()
                        .or_else(|| port.load(script_key, localizer).ok());
                    let Some(script) = script else {
                        failed = true;
                        break;
                    };
                    candidate.scripts.push(ScriptRevision {
                        active: port.layout(script_key).is_some(),
                        layout: script.clone(),
                    });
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
                        Err(error) => {
                            let session = &candidate.session;
                            tracing::debug!(
                                ?choice,
                                ?output,
                                ?error,
                                order = ?session.tiled_window_ids(output),
                                area = ?session.areas.get(&session.area_key(session.workspace, output)),
                                "swap candidate does not fit"
                            );
                            unfit = true;
                            break;
                        }
                    }
                }
            }
            if failed || self.incomplete {
                tracing::debug!(?choice, failed, "swap candidate was not evaluated");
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
        if !self.plan.witness.is_current(state)
            || !self
                .baseline_scripts
                .iter()
                .all(|script| script.is_current(port, localizer))
            || matches!(&self.ranking.result(), SwapSearchResult::Found(choice) if self.candidate_scripts.get(choice).is_some_and(|scripts| scripts.iter().any(|script| !script.is_current(port, localizer))))
        {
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
            .plan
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
        tracing::debug!(
            generation = self.generation,
            choice = ?candidate.choice,
            ?score,
            frames = ?candidate.frames,
            "swap candidate scored"
        );
        let valid = score.is_some();
        if score.is_some() {
            self.candidate_scripts
                .insert(candidate.choice.clone(), candidate.scripts);
        }
        self.ranking.answer(&candidate.choice, Ok(score));
        if valid && self.ranking.leader() == Some(&candidate.choice) {
            self.best_frames = Some(candidate.frames);
        }
    }
}
