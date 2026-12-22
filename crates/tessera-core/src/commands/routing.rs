// SPDX-License-Identifier: GPL-3.0-or-later
//! Output arbitration and command routing: which output a command runs on, whether a
//! deferred effect is kept, and what follows a completed job.

use super::Effect;
use crate::model::OutputId;

/// What the arbitration of one output's custom layout needs to know.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct OutputState {
    /// A custom layout owns the arrangement.
    pub layout_active: bool,
    /// Tiling is enabled.
    pub tiling: bool,
    /// An evaluation for this output is in flight.
    pub job_in_flight: bool,
    /// An evaluation that writes the state of this output's layout back is in flight, on any output.
    pub stateful_job_in_flight: bool,
    /// The output has windows to lay out.
    pub has_windows: bool,
    /// The layout has changes waiting for it.
    pub has_changes: bool,
}

/// What to do for one output's placements.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum OutputAction {
    /// No custom layout: use the native placements.
    Native,
    /// Tiling is off: no placements.
    Empty,
    /// A job runs for the output: mark it to retile when it ends.
    Retile,
    /// Wait for the stateful job in flight, then retile.
    Defer,
    /// Start an evaluation; `deliver` hands the queued changes to the layout.
    Start { deliver: bool },
}

/// Decides what happens to one output's placements. The order is fixed: no
/// layout, tiling off, job on this output, windows behind a stateful job.
#[must_use]
pub fn arbitrate_output(state: OutputState) -> OutputAction {
    if !state.layout_active {
        return OutputAction::Native;
    }
    if !state.tiling {
        return OutputAction::Empty;
    }
    if state.job_in_flight {
        return OutputAction::Retile;
    }
    // An output without windows leaves the changes for one that has them.
    let deliver = state.has_windows && state.has_changes;
    // The job in flight took the changes with it: before it writes the state back, this
    // output would be placed by a layout that has not heard them, and stay so.
    if state.has_windows && state.stateful_job_in_flight {
        return OutputAction::Defer;
    }
    OutputAction::Start { deliver }
}

/// Where a layout command goes.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CommandRoute {
    /// No custom layout: the command is ignored.
    Ignore,
    /// Queue it behind the job in flight.
    Defer,
    /// Start its evaluation now.
    Start,
}

/// Routes a layout command: a job on the output first, then any stateful job,
/// because a command writes the layout state back.
#[must_use]
pub fn command_route(
    layout_active: bool,
    job_in_flight: bool,
    stateful_job_in_flight: bool,
) -> CommandRoute {
    if !layout_active {
        CommandRoute::Ignore
    } else if job_in_flight || stateful_job_in_flight {
        CommandRoute::Defer
    } else {
        CommandRoute::Start
    }
}

/// Whether an effect queued behind the job of `job_output` still runs. Only
/// `Retile` and `ForwardToCustomLayout` are ever queued; both fail on a
/// vanished output.
#[must_use]
pub fn keep_deferred(effect: &Effect, job_output: OutputId, output_present: bool) -> bool {
    output_present
        || !matches!(effect, Effect::Retile { output }
            | Effect::ForwardToCustomLayout { output, .. } if *output == job_output)
}

/// What a finished job was.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CompletionPrev {
    /// The result carries layout state.
    pub carries_state: bool,
    /// The output was asked to retile while the job ran.
    pub retile_again: bool,
    /// A failure is final: the job was a second try, or ran a command.
    pub last_try: bool,
}

/// What is true when a job finishes.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CompletionNow {
    /// The evaluation succeeded.
    pub ok: bool,
    /// The output still exists.
    pub output_present: bool,
    /// The output's windows are the ones the job was given, in order. Read
    /// only when `ok && output_present`.
    pub windows_unchanged: bool,
}

/// A step to run after a job finished, in order.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Next {
    /// Keep the layout state the job produced.
    StoreState,
    /// Plan the frames the job produced.
    Plan,
    /// Queue a retile of the output.
    PushRetile,
}

/// Orders the steps after a job finished: state, then plan or retile, then
/// the retile that was asked for while it ran. A first failure is followed by one more try.
#[must_use]
pub fn completion(prev: CompletionPrev, now: CompletionNow) -> Vec<Next> {
    let mut steps = Vec::new();
    if now.ok {
        if prev.carries_state {
            steps.push(Next::StoreState);
        }
        if now.output_present {
            steps.push(if now.windows_unchanged {
                Next::Plan
            } else {
                Next::PushRetile
            });
        }
    }
    let try_again = !now.ok && !prev.last_try;
    if (prev.retile_again || try_again) && now.output_present {
        steps.push(Next::PushRetile);
    }
    steps
}
