// SPDX-License-Identifier: Elastic-2.0
//! The custom layouts the session hosts: the discovered scripts, the ones that
//! arrange an output, the sidecar evaluations in flight and the changes
//! each of them has not heard yet.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use tessera_backend::BackendEvent;
use tessera_core::layout::{MAX_QUEUED_LAYOUT_CHANGES, WindowId};
use tessera_core::{Effect, OutputId};
use tessera_protocol::request::LayoutChange;

use tessera_core::Session;
use tessera_i18n::Localizer;

use super::CustomLayoutErrorCode;
use super::evaluation::LoadCheck;

use crate::custom_layout::{
    CustomLayoutFailure, CustomLayoutScript, LayoutEvaluator, PendingEvaluation, ScriptLoadError,
    discover_layout_scripts, layout_inputs,
};
use tessera_app::{
    ActiveCustomLayout, AppError, CustomLayoutPort, FinishedLayoutJob, LayoutResult, message_ids,
};

const LOG_CUSTOM_LAYOUT_LOAD_FAILED: &str = "log-warning-custom-layout-load-failed";
const LOG_CUSTOM_LAYOUT_TOO_LARGE: &str = "log-warning-custom-layout-too-large";

/// Wake-up callback of the loop.
type Waker = tessera_app::LayoutWaker;

/// Whether an evaluation finished since it was last waited for, with a condvar to wait on.
#[derive(Default)]
struct Finished {
    raised: std::sync::Mutex<bool>,
    changed: std::sync::Condvar,
}

impl Finished {
    fn raise(&self) {
        *self.raised.lock().unwrap() = true;
        self.changed.notify_all();
    }

    fn wait(&self, timeout: std::time::Duration) -> bool {
        let (mut raised, _) = self
            .changed
            .wait_timeout_while(self.raised.lock().unwrap(), timeout, |raised| !*raised)
            .unwrap();
        std::mem::take(&mut *raised)
    }
}

/// A custom-layout evaluation in flight for one output.
struct PendingLayoutJob {
    output: OutputId,
    evaluation: PendingEvaluation,
    /// Whether the result carries layout state: a command's or the one
    /// produced by delivered `LayoutChange`s.
    carries_state: bool,
    /// The output was asked to retile while this job ran.
    retile_again: bool,
    /// The changes this job delivers; a failure puts them back.
    changes: Vec<LayoutChange>,
    /// The job is a second try, or runs a command: its failure is final.
    ///
    /// shortcut: a second try inside the pause of the worker client is refused at once instead of
    /// waiting for its end; wait for it when a script is seen to stay unarranged after a pause.
    last_try: bool,
    /// Custom commands that arrived while this job ran, in order.
    deferred_commands: Vec<Effect>,
}

impl PendingLayoutJob {
    fn runs(&self, key: &str) -> bool {
        self.evaluation.layout().key == key
    }

    fn writes_state_of(&self, key: &str) -> bool {
        self.carries_state && self.runs(key)
    }
}

/// The custom-layout side of the session.
///
/// It holds the scripts,
/// the layouts in use, the jobs and the queued changes, so the bookkeeping on
/// them lives here. It reads no core state and places nothing: the session
/// hands it the inputs of an evaluation and plans the geometry it answers.
pub struct CustomLayoutHost {
    /// Per-key JS state of custom layouts; which key is active lives in `Session::layouts`.
    states: BTreeMap<String, ActiveCustomLayout>,
    /// User `.js` layouts found next to the configuration file.
    scripts: Vec<CustomLayoutScript>,
    /// The sidecar as given, so a waker can wrap it again.
    sidecar: Arc<dyn LayoutEvaluator>,
    /// The sidecar, wrapped to raise `finished` and, when a waker was installed, wake the loop.
    evaluator: Arc<dyn LayoutEvaluator>,
    /// Raises `finished` and wakes the loop, as each request of `evaluator` does when it ends.
    wake: Waker,
    /// Whether `evaluator` wakes the loop by itself.
    waking: bool,
    /// Raised each time an evaluation finishes, for [`Self::wait_finished`].
    finished: Arc<Finished>,
    /// Custom-layout evaluations the sidecar is still answering, at most one
    /// per output. They are polled from the tick, never waited for.
    jobs: Vec<PendingLayoutJob>,
    trials: Vec<(u64, OutputId, PendingEvaluation)>,
    /// Window, focus, space and layout changes each custom layout has not
    /// been told about yet, by key. They are delivered (`updateWithChange`) ahead
    /// of its next geometry evaluation.
    changes: BTreeMap<String, Vec<LayoutChange>>,
    /// The scripts whose load is still to be answered; `check` runs the first one.
    unchecked: VecDeque<ActiveCustomLayout>,
    check: Option<LoadCheck>,
    /// The outputs whose last evaluation failed for the first time, with its layout.
    failed_once: BTreeSet<(OutputId, String)>,
}

impl CustomLayoutHost {
    /// A host whose sidecar is `evaluator`, waking the loop through `waker`.
    pub fn new(evaluator: Arc<dyn LayoutEvaluator>, waker: Option<Waker>) -> Self {
        let finished = Arc::new(Finished::default());
        let waking = waker.is_some();
        let wake = Self::announcing(waker, &finished);
        Self {
            evaluator: Self::waking(&evaluator, &wake),
            wake,
            sidecar: evaluator,
            states: BTreeMap::new(),
            scripts: Vec::new(),
            waking,
            finished,
            jobs: Vec::new(),
            trials: Vec::new(),
            changes: BTreeMap::new(),
            unchecked: VecDeque::new(),
            check: None,
            failed_once: BTreeSet::new(),
        }
    }

    /// What a finished evaluation calls: it raises `finished` and then wakes the loop.
    fn announcing(waker: Option<Waker>, finished: &Arc<Finished>) -> Waker {
        let finished = Arc::clone(finished);
        Arc::new(move || {
            finished.raise();
            if let Some(waker) = &waker {
                waker();
            }
        })
    }

    /// The sidecar, wrapped so each finished request calls `wake`.
    fn waking(sidecar: &Arc<dyn LayoutEvaluator>, wake: &Waker) -> Arc<dyn LayoutEvaluator> {
        Arc::new(crate::custom_layout::WakingEvaluator::new(
            Arc::clone(sidecar),
            Arc::clone(wake),
        ))
    }
}

impl CustomLayoutHost {
    /// The job in flight for `output`, if any.
    fn job_for(&mut self, output: OutputId) -> Option<&mut PendingLayoutJob> {
        self.jobs.iter_mut().find(|job| job.output == output)
    }

    /// The job in flight that will write the state of the layout `key` back, if any.
    ///
    /// At most one exists for each layout: two writers would each start from
    /// the same state.
    fn stateful_job(&mut self, key: &str) -> Option<&mut PendingLayoutJob> {
        self.jobs.iter_mut().find(|job| job.writes_state_of(key))
    }

    /// Stores a started job. One that has its result already is announced here, because no
    /// request will do it.
    fn push_job(&mut self, job: PendingLayoutJob) {
        let ended = job.evaluation.needs_no_answer();
        self.jobs.push(job);
        if ended {
            (self.wake)();
        }
    }

    /// The discovered script with `key`.
    fn script(&self, key: &str) -> Option<&CustomLayoutScript> {
        self.scripts.iter().find(|script| script.key == key)
    }

    /// Loads again each script in use whose file changed. One that cannot be read keeps its last
    /// source, and the first such failure is the feedback.
    fn reload_edited(&mut self, localizer: &Localizer) -> Option<String> {
        let mut unreadable = None;
        for key in self.states.keys().cloned().collect::<Vec<_>>() {
            if !self.has_script(&key) {
                continue;
            }
            match self.load(&key, localizer) {
                Ok(read) if read.source != self.states[&key].source => self.activate(read),
                Ok(_) => {}
                Err(error) => {
                    unreadable.get_or_insert_with(|| error.render(localizer));
                }
            }
        }
        unreadable
    }

    /// Runs the check of the first script that waits for one, in a worker of its own: a script
    /// that ends its worker changes neither the next answer nor a layout in use.
    fn check_first(&mut self) {
        self.check = self.unchecked.front().map(|script| {
            let evaluator = self
                .evaluator
                .isolated()
                .unwrap_or_else(|| Arc::clone(&self.evaluator));
            LoadCheck::start(&evaluator, script)
        });
    }

    /// Puts back the changes of a failed evaluation, ahead of the ones that arrived since.
    fn put_back(&mut self, key: &str, mut undelivered: Vec<LayoutChange>) {
        let queued = self.changes.entry(key.to_owned()).or_default();
        undelivered.append(queued);
        if undelivered.len() > MAX_QUEUED_LAYOUT_CHANGES {
            undelivered = vec![LayoutChange::LayoutChange];
        }
        *queued = undelivered;
    }
}

impl CustomLayoutPort for CustomLayoutHost {
    fn discover(&mut self, directory: &Path, localizer: &Localizer) -> Option<String> {
        match discover_layout_scripts(directory) {
            Ok(scripts) => {
                self.scripts = scripts;
                self.reload_edited(localizer)
            }
            Err(error) => {
                self.scripts = Vec::new();
                Some(
                    CustomLayoutFailure::raw(
                        CustomLayoutErrorCode::Internal,
                        format!("{}: {error}", directory.display()),
                    )
                    .render(localizer),
                )
            }
        }
    }

    fn keys(&self) -> Vec<String> {
        self.scripts
            .iter()
            .map(|script| script.key.clone())
            .collect()
    }

    fn has_script(&self, key: &str) -> bool {
        self.script(key).is_some()
    }

    fn load(&self, key: &str, localizer: &Localizer) -> Result<ActiveCustomLayout, AppError> {
        let script = self
            .script(key)
            .ok_or_else(|| AppError::with_detail(message_ids::USAGE, key))?;
        script.load().map_err(|error| {
            let message_id = match error {
                ScriptLoadError::TooLarge { .. } => LOG_CUSTOM_LAYOUT_TOO_LARGE,
                ScriptLoadError::Io(_) => LOG_CUSTOM_LAYOUT_LOAD_FAILED,
            };
            tracing::warn!(error = %error, path = %tessera_app::path_for_log(&script.path), "{}", localizer.text(message_id));
            AppError::with_detail(message_ids::CONFIG_LOAD, script.path.display().to_string())
        })
    }

    /// Stores `layout` state and notifies it that it now owns an arrangement.
    fn activate(&mut self, layout: ActiveCustomLayout) {
        self.jobs.retain(|job| !job.runs(&layout.key));
        self.failed_once.retain(|(_, key)| *key != layout.key);
        self.changes
            .insert(layout.key.clone(), vec![LayoutChange::LayoutChange]);
        self.states.insert(layout.key.clone(), layout);
    }

    fn layout(&self, key: &str) -> Option<&ActiveCustomLayout> {
        self.states.get(key)
    }

    fn layout_mut(&mut self, key: &str) -> Option<&mut ActiveCustomLayout> {
        self.states.get_mut(key)
    }

    fn set_waker(&mut self, waker: Waker) {
        self.waking = true;
        self.wake = Self::announcing(Some(waker), &self.finished);
        self.evaluator = Self::waking(&self.sidecar, &self.wake);
        self.jobs.clear();
        self.trials.clear();
        self.check_first();
    }

    fn has_waker(&self) -> bool {
        self.waking
    }

    fn wait_finished(&self, timeout: Duration) -> bool {
        self.finished.wait(timeout)
    }

    /// Drops the evaluations in flight and the queued changes of every layout.
    fn clear_pending(&mut self) {
        self.jobs.clear();
        self.trials.clear();
        self.changes.clear();
    }

    fn pending_jobs(&self) -> usize {
        self.jobs.len() + self.trials.len()
    }

    fn job_in_flight(&self, output: OutputId) -> bool {
        self.jobs.iter().any(|job| job.output == output)
    }

    fn has_stateful_job(&self, key: &str) -> bool {
        self.jobs.iter().any(|job| job.writes_state_of(key))
    }

    fn has_changes(&self, key: &str) -> bool {
        self.changes
            .get(key)
            .is_some_and(|changes| !changes.is_empty())
    }

    fn retile_again(&mut self, output: OutputId) {
        if let Some(job) = self.job_for(output) {
            job.retile_again = true;
        }
    }

    fn defer(&mut self, key: &str, output: Option<OutputId>, effect: Effect) {
        let job = match output {
            Some(output) if self.job_in_flight(output) => self.job_for(output),
            Some(_) | None => self.stateful_job(key),
        };
        if let Some(job) = job {
            job.deferred_commands.push(effect);
        }
    }

    fn window_ids(&self, session: &Session, output: OutputId) -> Result<Vec<String>, AppError> {
        Ok(layout_inputs(session, output)?
            .windows
            .into_iter()
            .map(|window| window.id)
            .collect())
    }

    fn start_geometry(
        &mut self,
        layout: ActiveCustomLayout,
        output: OutputId,
        session: &Session,
        deliver: bool,
    ) -> Result<(), AppError> {
        let inputs = layout_inputs(session, output)?;
        let changes = if deliver {
            self.changes.remove(&layout.key).unwrap_or_default()
        } else {
            Vec::new()
        };
        let carries_state = !changes.is_empty();
        let last_try = self.failed_once.remove(&(output, layout.key.clone()));
        self.push_job(PendingLayoutJob {
            output,
            evaluation: PendingEvaluation::geometry_after(
                Arc::clone(&self.evaluator),
                layout,
                inputs,
                changes.clone(),
            ),
            carries_state,
            retile_again: false,
            changes,
            last_try,
            deferred_commands: Vec::new(),
        });
        Ok(())
    }

    fn start_swap_trial(
        &mut self,
        generation: u64,
        layout: ActiveCustomLayout,
        output: OutputId,
        session: &Session,
    ) -> Result<(), AppError> {
        let evaluator = self
            .evaluator
            .isolated()
            .ok_or_else(|| AppError::new(message_ids::COMMAND_UNAVAILABLE))?;
        let inputs = layout_inputs(session, output)?;
        let evaluation = PendingEvaluation::geometry_after(evaluator, layout, inputs, Vec::new());
        let ended = evaluation.needs_no_answer();
        self.trials.push((generation, output, evaluation));
        if ended {
            (self.wake)();
        }
        Ok(())
    }

    fn next_swap_trial(&mut self, localizer: &Localizer) -> Option<(u64, FinishedLayoutJob)> {
        for index in 0..self.trials.len() {
            if let Some(result) = self.trials[index].2.poll() {
                let (generation, output, evaluation) = self.trials.remove(index);
                return Some((
                    generation,
                    FinishedLayoutJob {
                        output,
                        layout: evaluation.layout().clone(),
                        window_ids: evaluation
                            .inputs()
                            .windows
                            .iter()
                            .map(|window| window.id.clone())
                            .collect(),
                        carries_state: false,
                        retile_again: false,
                        last_try: true,
                        deferred_commands: Vec::new(),
                        result: match result {
                            Ok(done) => LayoutResult::Done(done),
                            Err(failure) => LayoutResult::Failed {
                                feedback: failure.render(localizer),
                            },
                        },
                    },
                ));
            }
        }
        None
    }

    fn clear_swap_trials(&mut self) {
        self.trials.clear();
    }

    fn start_command(
        &mut self,
        layout: ActiveCustomLayout,
        output: OutputId,
        command: &str,
        session: &Session,
    ) -> Result<(), AppError> {
        let inputs = layout_inputs(session, output)?;
        let evaluation = PendingEvaluation::command(
            Arc::clone(&self.evaluator),
            layout,
            command,
            session.active_window(),
            inputs,
        );
        self.push_job(PendingLayoutJob {
            output,
            evaluation,
            carries_state: true,
            retile_again: false,
            changes: Vec::new(),
            last_try: true,
            deferred_commands: Vec::new(),
        });
        Ok(())
    }

    fn next_finished(
        &mut self,
        cursor: &mut usize,
        localizer: &Localizer,
    ) -> Option<FinishedLayoutJob> {
        while *cursor < self.jobs.len() {
            if let Some(result) = self.jobs[*cursor].evaluation.poll() {
                let job = self.jobs.remove(*cursor);
                if result.is_err() {
                    let key = &job.evaluation.layout().key;
                    if !job.changes.is_empty() {
                        self.put_back(key, job.changes);
                    }
                    if !job.last_try {
                        self.failed_once.insert((job.output, key.clone()));
                    }
                }
                return Some(FinishedLayoutJob {
                    output: job.output,
                    layout: job.evaluation.layout().clone(),
                    window_ids: job
                        .evaluation
                        .inputs()
                        .windows
                        .iter()
                        .map(|window| window.id.clone())
                        .collect(),
                    carries_state: job.carries_state,
                    retile_again: job.retile_again,
                    last_try: job.last_try,
                    deferred_commands: job.deferred_commands,
                    result: match result {
                        Ok(done) => LayoutResult::Done(done),
                        Err(failure) => LayoutResult::Failed {
                            feedback: failure.render(localizer),
                        },
                    },
                });
            }
            *cursor += 1;
        }
        None
    }

    /// Queues the layout changes `events` imply for each custom layout of `keys`.
    ///
    /// Nothing is queued without one: a native layout has no state to update.
    ///
    /// Only an output with windows drains a queue, so it is bounded: when
    /// it is full, the backlog is replaced by one `layoutChange`, the change
    /// that tells the layout to rebuild its state from the windows it gets.
    fn queue_changes(&mut self, keys: &BTreeSet<String>, events: &[BackendEvent]) {
        for key in keys {
            queue(self.changes.entry(key.clone()).or_default(), events);
        }
    }

    fn check_scripts(&mut self, scripts: Vec<ActiveCustomLayout>) {
        self.unchecked = scripts.into();
        self.check_first();
    }

    fn checking_scripts(&self) -> bool {
        self.check.is_some()
    }

    fn next_checked(&mut self) -> Option<(String, Result<(), AppError>)> {
        let answer = self.check.take_if(|check| check.is_finished())?.answer();
        let script = self.unchecked.pop_front()?;
        self.check_first();
        Some((script.key, answer.map_err(AppError::from)))
    }
}

/// Appends to `changes` what `events` imply for a layout.
fn queue(changes: &mut Vec<LayoutChange>, events: &[BackendEvent]) {
    let id = |window: WindowId| Some(window.raw().to_string());
    for event in events {
        let change = match event {
            BackendEvent::WindowAppeared(window) => LayoutChange::Add {
                window_id: id(*window),
            },
            BackendEvent::WindowDisappeared(window) => LayoutChange::Remove {
                window_id: id(*window),
            },
            BackendEvent::ActiveWindowChanged(window) => {
                // Only the latest focus matters: keep the queue bounded
                // while no geometry evaluation drains it.
                changes.retain(|queued| !matches!(queued, LayoutChange::FocusChanged { .. }));
                LayoutChange::FocusChanged {
                    window_id: window.and_then(id),
                }
            }
            BackendEvent::WorkspaceChanged(_) => LayoutChange::SpaceChange,
            BackendEvent::WindowFrameChanged { .. }
            | BackendEvent::WindowStateChanged { .. }
            | BackendEvent::WindowMetadataChanged(_)
            | BackendEvent::WindowClicked(_)
            | BackendEvent::PointerEntered(_)
            | BackendEvent::WindowDragged { .. }
            | BackendEvent::WindowDropped { .. }
            | BackendEvent::WindowResizedByMouse { .. }
            | BackendEvent::GeometryReconciled(_)
            | BackendEvent::OutputsChanged
            | BackendEvent::KeyboardLayoutChanged
            | BackendEvent::ShortcutTriggered(_)
            | BackendEvent::WindowPicked { .. }
            | BackendEvent::PickCancelled
            | BackendEvent::CapabilitiesChanged
            | BackendEvent::SessionInvalidated { .. }
            | BackendEvent::SnapshotReady { .. } => continue,
        };
        if changes.len() >= MAX_QUEUED_LAYOUT_CHANGES {
            changes.clear();
            changes.push(LayoutChange::LayoutChange);
        }
        changes.push(change);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::custom_layout::UnavailableEvaluator;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Duration;

    #[test]
    fn a_waker_wraps_the_evaluator_once() {
        let wakes = Arc::new(AtomicUsize::new(0));
        let counter = Arc::clone(&wakes);
        let host = CustomLayoutHost::new(
            Arc::new(UnavailableEvaluator("test".into())),
            Some(Arc::new(move || {
                counter.fetch_add(1, Ordering::SeqCst);
            })),
        );
        let request = tessera_protocol::request::LayoutRequest {
            protocol_version: tessera_protocol::PROTOCOL_VERSION,
            operation: tessera_protocol::request::LayoutOperation::Evaluate,
            source: "export default {}".into(),
            windows: Vec::new(),
            screen_frame: tessera_protocol::request::Frame::new(0.0, 0.0, 1920.0, 1080.0),
            state: None,
            extended_frames: None,
            timeout_ms: 250,
        };
        let _ = host.evaluator.evaluate(request, Duration::from_millis(10));
        assert_eq!(wakes.load(Ordering::SeqCst), 1);
    }
}
