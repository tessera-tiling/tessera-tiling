// SPDX-License-Identifier: GPL-3.0-or-later
//! A state-based double of the custom-layout port: fixed scripts, evaluations
//! that start and never finish, unless the test hands over their answer.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::rc::Rc;
use std::time::Duration;

use tessera_app::{
    ActiveCustomLayout, AppError, CustomLayoutPort, FinishedLayoutJob, LayoutResult, LayoutWaker,
    message_ids,
};
use tessera_backend::BackendEvent;
use tessera_core::{Effect, OutputId, Session};
use tessera_i18n::Localizer;

/// The final answers a test gives for the evaluation of a script on an output, taken at the next
/// tick.
pub type LayoutAnswers = Rc<RefCell<Vec<(OutputId, String, LayoutResult)>>>;

/// Custom layouts whose scripts are given up front, keyed by name. An
/// evaluation it starts stays in flight until [`CustomLayoutPort::clear_pending`]
/// or a new activation drops it.
#[derive(Default)]
pub struct FakeCustomLayouts {
    scripts: BTreeMap<String, String>,
    layouts: BTreeMap<String, ActiveCustomLayout>,
    in_flight: Vec<OutputId>,
    waking: bool,
    /// Scripts that are discovered and cannot be read.
    unreadable: Vec<String>,
    /// Scripts whose load was asked for and not taken yet; every one of them loads.
    unchecked: Vec<ActiveCustomLayout>,
    answers: LayoutAnswers,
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

    /// Finishes the evaluations the test puts in `answers`.
    pub fn answering(mut self, answers: &LayoutAnswers) -> Self {
        self.answers = Rc::clone(answers);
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
    }

    fn has_waker(&self) -> bool {
        self.waking
    }

    fn wait_finished(&self, _timeout: Duration) -> bool {
        false
    }

    fn clear_pending(&mut self) {
        self.in_flight.clear();
    }

    fn pending_jobs(&self) -> usize {
        self.in_flight.len()
    }

    fn job_in_flight(&self, output: OutputId) -> bool {
        self.in_flight.contains(&output)
    }

    fn has_stateful_job(&self, _key: &str) -> bool {
        false
    }

    fn has_changes(&self, _key: &str) -> bool {
        false
    }

    fn retile_again(&mut self, _output: OutputId) {}

    fn defer(&mut self, _key: &str, _output: Option<OutputId>, _effect: Effect) {}

    fn window_ids(&self, _session: &Session, _output: OutputId) -> Result<Vec<String>, AppError> {
        Ok(Vec::new())
    }

    fn start_geometry(
        &mut self,
        _layout: ActiveCustomLayout,
        output: OutputId,
        _session: &Session,
        _deliver: bool,
    ) -> Result<(), AppError> {
        self.in_flight.push(output);
        Ok(())
    }

    fn start_command(
        &mut self,
        _layout: ActiveCustomLayout,
        output: OutputId,
        _command: &str,
        _session: &Session,
    ) -> Result<(), AppError> {
        self.in_flight.push(output);
        Ok(())
    }

    fn next_finished(
        &mut self,
        _cursor: &mut usize,
        _localizer: &Localizer,
    ) -> Option<FinishedLayoutJob> {
        let (output, key, result) = self.answers.borrow_mut().pop()?;
        self.checks_wait = false;
        Some(FinishedLayoutJob {
            output,
            layout: ActiveCustomLayout::new(&key, &self.scripts[&key]),
            window_ids: Vec::new(),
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
