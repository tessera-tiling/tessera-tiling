// SPDX-License-Identifier: GPL-3.0-or-later
//! Stage proposed commands until each active script answers for the candidate.

use std::collections::VecDeque;

use tessera_core::layout::{LayoutError, Placement};

use crate::{FinishedLayoutJob, LayoutResult};

use super::*;

type ScriptOutputs = VecDeque<(OutputId, ActiveCustomLayout)>;
pub(crate) type ControlSwapResult = std::rc::Rc<std::cell::RefCell<Option<Result<(), AppError>>>>;
#[derive(Default)]
struct ControlSwapCompletion {
    result: ControlSwapResult,
}

impl Drop for ControlSwapCompletion {
    fn drop(&mut self) {
        let mut result = self.result.borrow_mut();
        if result.is_none() {
            *result = Some(Err(AppError::new(crate::message_ids::COMMAND_UNAVAILABLE)));
        }
    }
}

pub(super) struct ScriptExchange {
    before: Session,
    candidate: Session,
    effects: Vec<Effect>,
    waiting: ScriptOutputs,
    replies: Vec<(OutputId, ActiveCustomLayout, Vec<Placement>)>,
    overflow: Option<overflow::PendingOverflowMove>,
    pair: Option<[WindowId; 2]>,
    is_swap: bool,
    control_result: Option<ControlSwapCompletion>,
    started: bool,
}

pub(crate) fn is_swap(command: &Command) -> bool {
    match command {
        Command::OnOutput { command, .. } => is_swap(command),
        Command::SwapWindows { .. }
        | Command::Swap(_)
        | Command::SwapMain
        | Command::SwapFocused { .. }
        | Command::SwapCardinal(_) => true,
        _ => false,
    }
}
pub(super) fn is_exchange(command: &Command) -> bool {
    match command {
        Command::OnOutput { command, .. } => is_exchange(command),
        Command::SwapWindows { .. }
        | Command::Swap(_)
        | Command::SwapMain
        | Command::SwapFocused { .. }
        | Command::SwapCardinal(_)
        | Command::FlipBspSplit => true,
        _ => false,
    }
}

pub(super) fn script_placements_fit(
    state: &Session,
    output: OutputId,
    placements: &[Placement],
) -> bool {
    state.script_frames_refusal(output, placements).is_none()
}

pub(super) fn same_script(current: &ActiveCustomLayout, expected: &ActiveCustomLayout) -> bool {
    current.key == expected.key
        && current.source == expected.source
        && current.state == expected.state
}

pub(super) fn trial_is_current(expected: &mut Session, current: &Session) -> bool {
    // An identical inventory advances the sequence without changing any script input.
    expected.observed_seq = current.observed_seq;
    *expected == *current
}

/// Temporary diagnostic: the solver inputs of one offer, without window identities.
fn trace_swap_inputs(state: &Session, outputs: &[tessera_core::OutputId]) {
    for &output in outputs {
        tracing::debug!(
            ?output,
            work_area = ?state.output_work_area(output),
            layout = ?state.effective(Some(output)),
            cycle = ?state.configured_layouts(),
            rank = ?state.tiled_window_ids(output),
            "swap inputs of an output"
        );
        for id in state.tiled_window_ids(output) {
            let Some(window) = state.window(id) else {
                continue;
            };
            tracing::debug!(
                ?id,
                frame = ?window.observed.frame,
                extents = ?window.observed.extents,
                floor = ?state.minimum_floor(id),
                declared = ?window.model.declared_minimum,
                learned = ?window.model.learned_minimum,
                observed_minimum = ?window.observed.minimum_size,
                observed_maximum = ?window.observed.maximum_size,
                "swap inputs of a window"
            );
        }
    }
}

impl App {
    /// The most recent completed search for a refused exchange.
    pub fn swap_search_outcome(&self) -> Option<&crate::swap_search::SwapSearchOutcome> {
        self.swap_search_outcome.as_ref().filter(|outcome| {
            (!outcome.requires_custom_access()
                || self
                    .require(crate::extensions::Feature::CUSTOM_LAYOUTS)
                    .is_ok())
                && outcome.is_current(&self.state, self.layouts.as_ref(), &self.localizer)
        })
    }
    pub(super) fn dismiss_swap_offer(&mut self, token: &str) {
        if self
            .swap_search_outcome()
            .is_some_and(|offer| offer.id == token)
        {
            self.swap_search_outcome = None;
            self.record_preferences_change(tessera_ui::SessionChange::Values);
        }
    }

    pub(super) fn start_swap_search(&mut self, refusal: &tessera_core::error::ExchangeRefusal) {
        if self.swap_search_outcome.take().is_some() {
            self.record_preferences_change(tessera_ui::SessionChange::Values);
        }
        self.swap_search_generation = self.swap_search_generation.wrapping_add(1);
        let allow_custom = self
            .require(crate::extensions::Feature::CUSTOM_LAYOUTS)
            .is_ok();
        self.layouts.clear_swap_trials();
        match crate::swap_search::SwapSearch::begin(
            self.layouts.as_mut(),
            &self.state,
            refusal,
            &self.localizer,
            self.swap_search_generation,
            allow_custom,
        ) {
            Ok(search) => {
                self.swap_search = Some(search);
                self.poll_swap_search();
            }
            Err(_) => {
                self.swap_search = None;
                self.swap_search_outcome = Some(crate::swap_search::SwapSearchOutcome {
                    refusal: refusal.clone(),
                    result: tessera_core::layout::SwapSearchResult::Incomplete,
                    witness: None,
                    scripts: Vec::new(),
                    original_scripts: Vec::new(),
                    before_frames: Default::default(),
                    after_frames: Default::default(),
                    id: String::new(),
                });
            }
        }
    }

    pub(super) fn poll_swap_search(&mut self) {
        if self.swap_search_outcome.as_ref().is_some_and(|outcome| {
            !outcome.is_current(&self.state, self.layouts.as_ref(), &self.localizer)
                && (!outcome.requires_custom_access()
                    || self
                        .require(crate::extensions::Feature::CUSTOM_LAYOUTS)
                        .is_ok())
        }) {
            tracing::debug!(
                changed = ?self
                    .swap_search_outcome
                    .as_ref()
                    .and_then(|outcome| outcome.witness.as_ref())
                    .map(|witness| witness.changed_facts(&self.state)),
                "swap offer became stale"
            );
            self.swap_search_outcome = None;
            self.record_preferences_change(tessera_ui::SessionChange::Values);
        }
        if self
            .swap_search
            .as_ref()
            .is_some_and(|search| search.requires_custom_access())
            && self
                .require(crate::extensions::Feature::CUSTOM_LAYOUTS)
                .is_err()
        {
            self.layouts.clear_swap_trials();
            self.swap_search = None;
            return;
        }
        let Some(search) = self.swap_search.as_mut() else {
            return;
        };
        let result = search.poll(self.layouts.as_mut(), &self.state, &self.localizer);
        if result != tessera_core::layout::SwapSearchResult::Waiting {
            let scripts = search.revisions(&result);
            let mut random = [0; 16];
            if let Err(error) = getrandom::fill(&mut random) {
                tracing::error!(%error, "could not create a swap offer identity");
                self.swap_search = None;
                return;
            }
            let id = format!("{:032x}", u128::from_be_bytes(random));
            tracing::debug!(
                offer_id = %id,
                generation = self.swap_search_generation,
                ?result,
                "swap offer produced"
            );
            trace_swap_inputs(&self.state, search.witness().outputs());
            let found = matches!(&result, tessera_core::layout::SwapSearchResult::Found(_));
            self.swap_search_outcome = Some(crate::swap_search::SwapSearchOutcome {
                refusal: search.refusal().clone(),
                id,
                result,
                witness: Some(search.witness().clone()),
                scripts,
                original_scripts: search.original_revisions(),
                before_frames: search.original_frames().clone(),
                after_frames: search.selected_frames().cloned().unwrap_or_default(),
            });
            self.swap_search = None;
            self.record_preferences_change(tessera_ui::SessionChange::Values);
            if found {
                self.announce_swap_offer();
            } else {
                self.announce_swap_explanation();
            }
        }
    }
}
impl App {
    pub(crate) fn pending_control_swap(&self) -> Option<ControlSwapResult> {
        Some(
            self.script_exchange
                .as_ref()?
                .control_result
                .as_ref()?
                .result
                .clone(),
        )
    }
    pub(super) fn changed_script_outputs(&self, candidate: &Session) -> ScriptOutputs {
        candidate
            .tiled_outputs()
            .into_iter()
            .filter_map(|output| {
                let script = self.custom_layout_of(Some(output))?;
                let key = candidate.area_key(candidate.workspace, output);
                let before_bsp = self
                    .state
                    .areas
                    .get(&key)
                    .and_then(|area| area.bsp.as_ref());
                let after_bsp = candidate.areas.get(&key).and_then(|area| area.bsp.as_ref());
                let changes_order = candidate.area_members(candidate.workspace, output)
                    != self.state.area_members(self.state.workspace, output);
                (changes_order || before_bsp != after_bsp).then(|| (output, script.clone()))
            })
            .collect()
    }

    pub(super) fn stage_script_exchange(
        &mut self,
        candidate: Session,
        effects: Vec<Effect>,
        waiting: ScriptOutputs,
        pair: Option<[WindowId; 2]>,
        is_swap: bool,
        interactive: bool,
    ) -> Result<(), EffectFailure> {
        self.stage_script_trial(candidate, effects, waiting, None)?;
        if let Some(trial) = &mut self.script_exchange {
            trial.pair = pair;
            trial.is_swap = is_swap;
            if is_swap && !interactive {
                trial.control_result = Some(Default::default());
            }
        }
        Ok(())
    }

    pub(super) fn stage_script_trial(
        &mut self,
        candidate: Session,
        effects: Vec<Effect>,
        waiting: ScriptOutputs,
        overflow: Option<overflow::PendingOverflowMove>,
    ) -> Result<(), EffectFailure> {
        if self.script_exchange.is_some() {
            return Err(EffectFailure::Transient(
                self.script_room_refusal(waiting[0].0),
            ));
        }
        self.script_exchange = Some(ScriptExchange {
            before: self.state.clone(),
            candidate,
            effects,
            waiting,
            replies: Vec::new(),
            overflow,
            pair: None,
            is_swap: false,
            control_result: None,
            started: false,
        });
        self.advance_script_exchange()
    }

    fn script_room_refusal(&self, output: OutputId) -> AppError {
        self.room_error(output, &CoreError::Layout(LayoutError::FloorsExceedArea))
    }

    fn script_is_current(&self, output: OutputId, script: &ActiveCustomLayout) -> bool {
        self.custom_layout_of(Some(output))
            .is_some_and(|current| same_script(current, script))
    }

    pub(super) fn advance_script_exchange(&mut self) -> Result<(), EffectFailure> {
        let Some(mut trial) = self.script_exchange.take() else {
            if let Some(move_) = self.pending_overflow_moves.pop_front() {
                return self.try_overflow_move(move_);
            }
            return Ok(());
        };
        let Some((output, script)) = trial.waiting.front() else {
            return Ok(());
        };
        if trial.started {
            if self.layouts.job_in_flight(*output) {
                self.script_exchange = Some(trial);
            } else if let Some(move_) = trial.overflow {
                self.push_retile(
                    move_.source,
                    frame_conciliation::trace::RelayoutCause::Overflow,
                );
            }
            return Ok(());
        }
        if !trial_is_current(&mut trial.before, &self.state)
            || !self.script_is_current(*output, script)
        {
            if let Some(move_) = trial.overflow {
                self.push_retile(
                    move_.source,
                    frame_conciliation::trace::RelayoutCause::Overflow,
                );
            }
            return Ok(());
        }
        if !self.layouts.job_in_flight(*output) && !self.layouts.has_stateful_job(&script.key) {
            self.layouts
                .start_geometry(script.clone(), *output, &trial.candidate, false)?;
            trial.started = true;
        }
        self.script_exchange = Some(trial);
        Ok(())
    }

    pub(super) fn is_script_exchange_reply(&self, output: OutputId) -> bool {
        self.script_exchange.as_ref().is_some_and(|trial| {
            trial.started
                && trial
                    .waiting
                    .front()
                    .is_some_and(|(waiting, _)| *waiting == output)
        })
    }

    fn report_script_refusal(
        &mut self,
        output: OutputId,
        trial: &ScriptExchange,
        reason: LayoutError,
    ) {
        let mut changed = Vec::new();
        for target in trial.candidate.tiled_outputs() {
            let old = trial.before.area_members(trial.before.workspace, target);
            let new = trial
                .candidate
                .area_members(trial.candidate.workspace, target);
            changed.extend(
                new.iter().enumerate().filter_map(|(rank, &window)| {
                    (old.get(rank) != Some(&window)).then_some(window)
                }),
            );
        }
        if changed.is_empty() {
            changed.extend(trial.candidate.active_window());
        }
        let participants = trial
            .pair
            .as_ref()
            .map_or(changed.as_slice(), |pair| pair.as_slice());
        let error = CoreError::Layout(reason)
            .exchange(&trial.candidate, output, participants)
            .with_exchange_origin(&trial.before);
        if trial.is_swap {
            if let Some(result) = &trial.control_result {
                let error = match &error {
                    CoreError::ExchangeRefused(refusal) => self.swap_error(refusal),
                    _ => AppError::command(&error),
                };
                *result.result.borrow_mut() = Some(Err(error));
                return;
            }
            if let CoreError::ExchangeRefused(refusal) = &error {
                self.start_swap_search(refusal);
            }
        }
        let error = match &error {
            CoreError::ExchangeRefused(refusal) if trial.is_swap => self.swap_error(refusal),
            _ => self.room_error(output, &error),
        };
        if let Some(detail) = error.detail() {
            self.failed_layouts.insert(output, detail.to_owned());
        }
        self.notify_room_error(&error);
    }

    pub(super) fn complete_script_exchange(
        &mut self,
        job: FinishedLayoutJob,
    ) -> Result<(), EffectFailure> {
        let mut trial = self.script_exchange.take().expect("matched exchange reply");
        let (output, script) = trial.waiting.pop_front().expect("started exchange output");
        self.effects.extend(job.deferred_commands);
        if !trial_is_current(&mut trial.before, &self.state)
            || !same_script(&job.layout, &script)
            || !self.script_is_current(output, &script)
            || !trial
                .replies
                .iter()
                .all(|(output, script, _)| self.script_is_current(*output, script))
        {
            if let Some(move_) = trial.overflow {
                self.push_retile(
                    move_.source,
                    frame_conciliation::trace::RelayoutCause::Overflow,
                );
            }
            return Ok(());
        }
        let done = match job.result {
            LayoutResult::Done(done) => done,
            LayoutResult::Failed { feedback } => {
                if let Some(result) = &trial.control_result {
                    *result.result.borrow_mut() =
                        Some(Err(AppError::new(crate::message_ids::COMMAND_UNAVAILABLE)));
                    return Ok(());
                }
                self.failed_layouts.insert(output, feedback.clone());
                self.push_feedback(tessera_ui::hud::HudNotice::told(
                    tessera_ui::toolkit::component::Level::Failure,
                    feedback,
                ));
                return Ok(());
            }
        };
        let windows = trial.candidate.tiled_window_ids(output);
        let refusal = if self.layouts.window_ids(&trial.candidate, output)? != job.window_ids
            || done.placements.len() != windows.len()
        {
            Some(LayoutError::DegenerateGeometry)
        } else {
            trial
                .candidate
                .script_frames_refusal(output, &done.placements)
        };
        if let Some(reason) = refusal {
            if let Some(move_) = trial.overflow {
                return self.try_overflow_move(move_);
            }
            self.report_script_refusal(output, &trial, reason);
            return Ok(());
        }
        trial.replies.push((output, script, done.placements));
        if !trial.waiting.is_empty() {
            trial.started = false;
            self.script_exchange = Some(trial);
            return self.advance_script_exchange();
        }
        trial.candidate.observed_seq = self.state.observed_seq;
        self.state = trial.candidate;
        trial.effects.retain(|effect| {
            !matches!(effect,
                Effect::ApplyFrames { output, .. } | Effect::Retile { output }
                    if trial.replies.iter().any(|(scripted, _, _)| output == scripted)
            )
        });
        self.queue_command_effects(trial.effects, None);
        self.frames.record_membership(&self.state);
        for (output, script, placements) in trial.replies {
            if job.retile_again {
                self.push_retile(
                    output,
                    frame_conciliation::trace::RelayoutCause::CustomLayout,
                );
            }
            self.plan_output_frames(output, placements, Some(&script.key))?;
        }
        if let Some(move_) = trial.overflow {
            self.overflow.record_retile();
            self.overflow.record_retile();
            self.announce_overflow(
                move_.window,
                tessera_core::overflow::OverflowPolicy::MoveToOutput,
            );
        }
        if let Some(result) = trial.control_result {
            *result.result.borrow_mut() = Some(Ok(()));
        }
        Ok(())
    }
}
