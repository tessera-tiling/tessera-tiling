// SPDX-License-Identifier: GPL-3.0-or-later
//! A state-based double of the custom-layout port: fixed scripts, evaluations
//! that start and finish only when the test answers them.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tessera_app::{
    ActiveCustomLayout, AppError, CustomLayoutPort, FinishedLayoutJob, LayoutResult, LayoutWaker,
    message_ids,
};
use tessera_backend::BackendEvent;
use tessera_core::{Effect, OutputId, Session};
use tessera_i18n::Localizer;

/// The answers a test gives, each to the running evaluation of its output.
pub type LayoutAnswers = Arc<Mutex<Vec<(OutputId, LayoutResult)>>>;

/// Custom layouts whose scripts are given up front, keyed by name. An
/// evaluation it starts stays in flight until the test answers it
/// ([`Self::answered_by`]), or [`CustomLayoutPort::clear_pending`] or a new
/// activation drops it.
#[derive(Default)]
pub struct FakeCustomLayouts {
    scripts: BTreeMap<String, String>,
    layouts: BTreeMap<String, ActiveCustomLayout>,
    in_flight: Vec<(OutputId, ActiveCustomLayout, Vec<String>)>,
    trials: Vec<(u64, OutputId, ActiveCustomLayout, Vec<String>)>,
    trial_answers: LayoutAnswers,
    answers: LayoutAnswers,
    waking: bool,
    /// Scripts that are discovered and cannot be read.
    unreadable: Vec<String>,
    /// Scripts whose load was asked for and not taken yet; every one of them loads.
    unchecked: Vec<ActiveCustomLayout>,
    /// The load checks answer only after an evaluation finished.
    checks_wait: bool,
}

impl FakeCustomLayouts {
    /// Also discovers `key`, whose file cannot be read.
    pub fn with_unreadable(mut self, key: &str) -> Self {
        self.unreadable.push(key.to_owned());
        self
    }

    /// Offers one script per `(key, source)`.
    pub fn with_scripts(scripts: &[(&str, &str)]) -> Self {
        Self {
            scripts: scripts
                .iter()
                .map(|(key, source)| ((*key).to_owned(), (*source).to_owned()))
                .collect(),
            ..Self::default()
        }
    }

    /// Finishes the running evaluation of an output once `answers` holds its result.
    pub fn answered_by(self, answers: &LayoutAnswers) -> Self {
        Self {
            answers: Arc::clone(answers),
            ..self
        }
    }

    /// Supplies answers for isolated candidate evaluations, separate from live jobs.
    pub fn trial_answered_by(mut self, answers: &LayoutAnswers) -> Self {
        self.trial_answers = Arc::clone(answers);
        self
    }

    /// Answers the load checks only after an evaluation finished.
    pub fn checking_last(mut self) -> Self {
        self.checks_wait = true;
        self
    }

    /// Announces its finished evaluations itself, as an engine given a waker does.
    pub fn waking(self) -> Self {
        Self {
            waking: true,
            ..self
        }
    }
}

impl CustomLayoutPort for FakeCustomLayouts {
    fn discover(&mut self, _directory: &Path, _localizer: &Localizer) -> Option<String> {
        None
    }

    fn keys(&self) -> Vec<String> {
        self.scripts
            .keys()
            .chain(&self.unreadable)
            .cloned()
            .collect()
    }

    fn has_script(&self, key: &str) -> bool {
        self.keys().iter().any(|known| known == key)
    }

    fn load(&self, key: &str, _localizer: &Localizer) -> Result<ActiveCustomLayout, AppError> {
        if self.unreadable.iter().any(|known| known == key) {
            return Err(AppError::with_detail(message_ids::CONFIG_LOAD, key));
        }
        self.scripts
            .get(key)
            .map(|source| ActiveCustomLayout::new(key, source))
            .ok_or_else(|| AppError::new(message_ids::COMMAND_UNAVAILABLE))
    }

    fn activate(&mut self, layout: ActiveCustomLayout) {
        self.layouts.insert(layout.key.clone(), layout);
        self.in_flight.clear();
    }

    fn layout(&self, key: &str) -> Option<&ActiveCustomLayout> {
        self.layouts.get(key)
    }

    fn layout_mut(&mut self, key: &str) -> Option<&mut ActiveCustomLayout> {
        self.layouts.get_mut(key)
    }

    fn set_waker(&mut self, _waker: LayoutWaker) {
        self.waking = true;
        self.in_flight.clear();
        self.trials.clear();
    }

    fn has_waker(&self) -> bool {
        self.waking
    }

    fn wait_finished(&self, _timeout: Duration) -> bool {
        false
    }

    fn clear_pending(&mut self) {
        self.in_flight.clear();
        self.trials.clear();
    }

    fn pending_jobs(&self) -> usize {
        self.in_flight.len() + self.trials.len()
    }

    fn job_in_flight(&self, output: OutputId) -> bool {
        self.in_flight
            .iter()
            .any(|(running, _, _)| *running == output)
    }

    fn has_stateful_job(&self, _key: &str) -> bool {
        false
    }

    fn has_changes(&self, _key: &str) -> bool {
        false
    }

    fn retile_again(&mut self, _output: OutputId) {}

    fn defer(&mut self, _key: &str, _output: Option<OutputId>, _effect: Effect) {}

    fn window_ids(&self, session: &Session, output: OutputId) -> Result<Vec<String>, AppError> {
        Ok(session
            .tiled_window_ids(output)
            .iter()
            .map(|id| id.raw().to_string())
            .collect())
    }

    fn start_geometry(
        &mut self,
        layout: ActiveCustomLayout,
        output: OutputId,
        session: &Session,
        _deliver: bool,
    ) -> Result<(), AppError> {
        self.in_flight
            .push((output, layout, self.window_ids(session, output)?));
        Ok(())
    }

    fn start_swap_trial(
        &mut self,
        generation: u64,
        layout: ActiveCustomLayout,
        output: OutputId,
        session: &Session,
    ) -> Result<(), AppError> {
        let ids = session
            .tiled_window_ids(output)
            .iter()
            .map(|window| window.raw().to_string())
            .collect();
        self.trials.push((generation, output, layout, ids));
        Ok(())
    }

    fn next_swap_trial(&mut self, _localizer: &Localizer) -> Option<(u64, FinishedLayoutJob)> {
        let mut answers = self.trial_answers.lock().unwrap();
        let (trial, answer) =
            self.trials
                .iter()
                .enumerate()
                .find_map(|(trial, (_, output, _, _))| {
                    answers
                        .iter()
                        .position(|(answered, _)| answered == output)
                        .map(|answer| (trial, answer))
                })?;
        let (output, result) = answers.remove(answer);
        let (generation, _, layout, window_ids) = self.trials.remove(trial);
        Some((
            generation,
            FinishedLayoutJob {
                output,
                layout,
                window_ids,
                carries_state: false,
                retile_again: false,
                last_try: true,
                deferred_commands: Vec::new(),
                result,
            },
        ))
    }

    fn clear_swap_trials(&mut self) {
        self.trials.clear();
    }

    fn start_command(
        &mut self,
        layout: ActiveCustomLayout,
        output: OutputId,
        _command: &str,
        _session: &Session,
    ) -> Result<(), AppError> {
        self.in_flight
            .push((output, layout, self.window_ids(_session, output)?));
        Ok(())
    }

    fn next_finished(
        &mut self,
        _cursor: &mut usize,
        _localizer: &Localizer,
    ) -> Option<FinishedLayoutJob> {
        let mut answers = self.answers.lock().unwrap();
        let (job, answer) =
            self.in_flight
                .iter()
                .enumerate()
                .find_map(|(job, (output, _, _))| {
                    let answer = answers
                        .iter()
                        .position(|(answered, _)| answered == output)?;
                    Some((job, answer))
                })?;
        let (output, result) = answers.remove(answer);
        let (_, layout, window_ids) = self.in_flight.remove(job);
        self.checks_wait = false;
        Some(FinishedLayoutJob {
            output,
            layout,
            window_ids,
            carries_state: false,
            retile_again: false,
            last_try: true,
            deferred_commands: Vec::new(),
            result,
        })
    }

    fn queue_changes(&mut self, _keys: &BTreeSet<String>, _events: &[BackendEvent]) {}

    fn check_scripts(&mut self, scripts: Vec<ActiveCustomLayout>) {
        self.unchecked = scripts;
    }

    fn checking_scripts(&self) -> bool {
        !self.unchecked.is_empty()
    }

    fn next_checked(&mut self) -> Option<(String, Result<(), AppError>)> {
        if self.checks_wait {
            return None;
        }
        self.unchecked.pop().map(|script| (script.key, Ok(())))
    }
}
