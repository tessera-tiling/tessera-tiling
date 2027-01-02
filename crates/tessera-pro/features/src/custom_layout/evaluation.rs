// SPDX-License-Identifier: Elastic-2.0
//! One custom-layout evaluation in flight: describe, extend, evaluate.

use std::collections::VecDeque;
use std::sync::Arc;
use std::thread::JoinHandle;

use tessera_core::layout::{LayoutOptions, Placement, WindowId};
use tessera_protocol::request::{Frame, LayoutChange, LayoutOperation, LayoutRequest};
use tessera_worker::{CustomLayoutError, ValidatedResponse};

use super::evaluator::*;
use super::failure::*;
use super::inputs::*;
use super::{CUSTOM_LAYOUT_CHECK_DEADLINE, CUSTOM_LAYOUT_DEADLINE};
use tessera_app::{ActiveCustomLayout, Description, EvaluationOutcome, source_hash};

type EvaluationResult = Result<ValidatedResponse, CustomLayoutError>;

/// The request a [`PendingEvaluation`] is waiting on.
enum Step {
    Command {
        handle: JoinHandle<EvaluationResult>,
        command: String,
    },
    /// A queued [`LayoutChange`] is being delivered to the layout.
    Change(JoinHandle<EvaluationResult>),
    Describe(JoinHandle<EvaluationResult>),
    Evaluate(JoinHandle<EvaluationResult>),
    /// No window to place: nothing is left to ask the worker.
    Empty,
    /// The geometry could not even be asked for (an unknown `extends`).
    Failed(CustomLayoutFailure),
}

/// A custom-layout evaluation running off the caller's thread.
///
/// It delivers queued changes or a command, describes the layout once per
/// source, and evaluates its geometry; every worker round trip is an
/// [`LayoutEvaluator::evaluate_async`] call, so the owner of the event loop never
/// waits for the sidecar: it calls [`Self::poll`] from its tick instead.
pub struct PendingEvaluation {
    evaluator: Arc<dyn LayoutEvaluator>,
    layout: ActiveCustomLayout,
    inputs: LayoutInputs,
    /// Changes still to be delivered before the geometry is evaluated.
    changes: VecDeque<LayoutChange>,
    step: Step,
}

impl PendingEvaluation {
    /// Evaluates the geometry of `layout` for `inputs`.
    pub fn geometry(
        evaluator: Arc<dyn LayoutEvaluator>,
        layout: ActiveCustomLayout,
        inputs: LayoutInputs,
    ) -> Self {
        Self::geometry_after(evaluator, layout, inputs, Vec::new())
    }

    /// Delivers `changes` to the layout in order (`updateWithChange`), then
    /// evaluates its geometry with the state they produced, so the layout's
    /// internal state is current before the next geometry reevaluation.
    pub fn geometry_after(
        evaluator: Arc<dyn LayoutEvaluator>,
        layout: ActiveCustomLayout,
        inputs: LayoutInputs,
        changes: Vec<LayoutChange>,
    ) -> Self {
        let mut pending = Self {
            evaluator,
            layout,
            inputs,
            changes: changes.into(),
            step: Step::Empty,
        };
        pending.next_change_or_describe();
        pending
    }

    /// Forwards `command` to the layout, then re-evaluates the geometry with
    /// the state the command produced.
    pub fn command(
        evaluator: Arc<dyn LayoutEvaluator>,
        layout: ActiveCustomLayout,
        command: &str,
        focused: Option<WindowId>,
        inputs: LayoutInputs,
    ) -> Self {
        let operation = LayoutOperation::Command {
            command: command.to_owned(),
            focused_window: focused.map(|window| window.raw().to_string()),
        };
        let request = request(&layout, operation, &inputs, None);
        let step = match Self::submit(&evaluator, request) {
            Ok(handle) => Step::Command {
                handle,
                command: command.to_owned(),
            },
            Err(failure) => Step::Failed(failure),
        };
        Self {
            evaluator,
            layout,
            inputs,
            changes: VecDeque::new(),
            step,
        }
    }

    /// The inputs this evaluation was started with.
    pub fn inputs(&self) -> &LayoutInputs {
        &self.inputs
    }

    /// The layout as this evaluation left it, with what `Describe` reported.
    pub fn layout(&self) -> &ActiveCustomLayout {
        &self.layout
    }

    fn submit(
        evaluator: &Arc<dyn LayoutEvaluator>,
        request: LayoutRequest,
    ) -> Result<JoinHandle<EvaluationResult>, CustomLayoutFailure> {
        Self::submit_with(evaluator, request, CUSTOM_LAYOUT_DEADLINE)
    }

    fn submit_with(
        evaluator: &Arc<dyn LayoutEvaluator>,
        request: LayoutRequest,
        deadline: std::time::Duration,
    ) -> Result<JoinHandle<EvaluationResult>, CustomLayoutFailure> {
        Arc::clone(evaluator)
            .evaluate_async(request, deadline)
            .map_err(|error| CustomLayoutError::WorkerFailed(error.to_string()).into())
    }

    /// Submits the next queued change, or starts the geometry exchange once
    /// every change was delivered.
    fn next_change_or_describe(&mut self) {
        match self.changes.pop_front() {
            Some(change) => {
                let request = request(
                    &self.layout,
                    LayoutOperation::Change { change },
                    &self.inputs,
                    None,
                );
                self.step = match Self::submit(&self.evaluator, request) {
                    Ok(handle) => Step::Change(handle),
                    Err(failure) => Step::Failed(failure),
                };
            }
            None => self.describe(),
        }
    }

    /// Asks for the description, unless the source was already described,
    /// in which case the geometry is asked for directly.
    fn describe(&mut self) {
        if self.inputs.windows.is_empty() {
            self.step = Step::Empty;
            return;
        }
        match self
            .layout
            .described_extends()
            .map(|extends| extends.map(str::to_owned))
        {
            Some(extends) => {
                if let Err(failure) = self.evaluate(extends.as_deref()) {
                    self.step = Step::Failed(failure);
                }
            }
            None => {
                let request = request(&self.layout, LayoutOperation::Describe, &self.inputs, None);
                self.step = match Self::submit(&self.evaluator, request) {
                    Ok(handle) => Step::Describe(handle),
                    Err(failure) => Step::Failed(failure),
                };
            }
        }
    }

    /// Submits the geometry request, with the native frames `extends` names.
    fn evaluate(&mut self, extends: Option<&str>) -> Result<(), CustomLayoutFailure> {
        let extended_frames = extends
            .map(|extension| native_frames(extension, &self.inputs))
            .transpose()?;
        let request = request(
            &self.layout,
            LayoutOperation::Evaluate,
            &self.inputs,
            extended_frames,
        );
        self.step = Step::Evaluate(Self::submit(&self.evaluator, request)?);
        Ok(())
    }

    /// Whether the result is there without an answer of the worker, so no request wakes the loop.
    pub(super) fn needs_no_answer(&self) -> bool {
        matches!(self.step, Step::Empty | Step::Failed(_))
    }

    /// Advances the evaluation without blocking.
    ///
    /// Returns `None` while the worker is still answering, and the final result
    /// once every round trip finished.
    pub fn poll(&mut self) -> Option<Result<EvaluationOutcome, CustomLayoutFailure>> {
        loop {
            let waiting = match &self.step {
                Step::Command { handle, .. }
                | Step::Change(handle)
                | Step::Describe(handle)
                | Step::Evaluate(handle) => !handle.is_finished(),
                Step::Empty | Step::Failed(_) => false,
            };
            if waiting {
                return None;
            }
            let step = std::mem::replace(&mut self.step, Step::Empty);
            if let Some(result) = self.advance(step) {
                return Some(result);
            }
        }
    }

    /// Blocks until the evaluation finishes: the counterpart of [`Self::poll`] for a caller that
    /// has nothing else to run while the worker answers.
    pub fn wait(&mut self) -> Result<EvaluationOutcome, CustomLayoutFailure> {
        loop {
            let step = std::mem::replace(&mut self.step, Step::Empty);
            if let Some(result) = self.advance(step) {
                return result;
            }
        }
    }

    /// Consumes a finished step; `None` means another request was submitted.
    fn advance(&mut self, step: Step) -> Option<Result<EvaluationOutcome, CustomLayoutFailure>> {
        match step {
            Step::Empty => Some(Ok(self.outcome(Vec::new(), None))),
            Step::Command { handle, command } => {
                let response = match finished(handle) {
                    Ok(response) => response,
                    Err(failure) => return Some(Err(failure)),
                };
                if !response.commands.contains(&command) {
                    return Some(Err(CustomLayoutFailure::worded(
                        CustomLayoutErrorCode::UnsupportedOperation,
                        "error-layout-missing-command",
                        vec![
                            ("layout", self.layout.key.to_string()),
                            ("command", command.to_string()),
                        ],
                    )));
                }
                self.layout.state = response.state;
                self.describe();
                None
            }
            Step::Change(handle) => {
                let response = match finished(handle) {
                    Ok(response) => response,
                    Err(failure) => return Some(Err(failure)),
                };
                self.layout.state = response.state;
                self.next_change_or_describe();
                None
            }
            Step::Describe(handle) => {
                let description = match finished(handle) {
                    Ok(response) => response,
                    Err(failure) => return Some(Err(failure)),
                };
                self.layout.description = Some(Description {
                    source_hash: source_hash(&self.layout.source),
                    extends: description.extends.clone(),
                });
                match self.evaluate(description.extends.as_deref()) {
                    Ok(()) => None,
                    Err(failure) => Some(Err(failure)),
                }
            }
            Step::Failed(failure) => Some(Err(failure)),
            Step::Evaluate(handle) => Some(finished(handle).map(|response| {
                let main = response.main_window;
                self.outcome(response.into_placements(), main)
            })),
        }
    }

    fn outcome(
        &self,
        placements: Vec<Placement>,
        main_window: Option<WindowId>,
    ) -> EvaluationOutcome {
        EvaluationOutcome {
            placements,
            main_window,
            state: self.layout.state.clone(),
        }
    }
}

/// The load of one script, for its answer alone: it places no window.
pub(super) struct LoadCheck(Result<JoinHandle<EvaluationResult>, CustomLayoutFailure>);

impl LoadCheck {
    pub(super) fn start(evaluator: &Arc<dyn LayoutEvaluator>, script: &ActiveCustomLayout) -> Self {
        let inputs = LayoutInputs {
            windows: Vec::new(),
            screen: Frame::new(0.0, 0.0, 1920.0, 1080.0),
            native_options: LayoutOptions::default(),
        };
        let mut request = request(script, LayoutOperation::Describe, &inputs, None);
        request.timeout_ms =
            u64::try_from(CUSTOM_LAYOUT_CHECK_DEADLINE.as_millis()).unwrap_or(u64::MAX);
        Self(PendingEvaluation::submit_with(
            evaluator,
            request,
            CUSTOM_LAYOUT_CHECK_DEADLINE,
        ))
    }

    pub(super) fn is_finished(&self) -> bool {
        self.0.as_ref().map_or(true, JoinHandle::is_finished)
    }

    pub(super) fn answer(self) -> Result<(), CustomLayoutFailure> {
        finished(self.0?).map(drop)
    }
}

/// Collects a worker thread that already finished.
fn finished(
    handle: JoinHandle<EvaluationResult>,
) -> Result<ValidatedResponse, CustomLayoutFailure> {
    handle
        .join()
        .map_err(|_| {
            CustomLayoutFailure::worded(
                CustomLayoutErrorCode::Internal,
                "error-layout-worker-panicked",
                vec![],
            )
        })?
        .map_err(Into::into)
}
