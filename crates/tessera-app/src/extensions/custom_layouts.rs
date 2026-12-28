// SPDX-License-Identifier: GPL-3.0-or-later
//! The custom-layout port: the user's scripts and the evaluations that answer
//! them, behind one engine the session drives.
//!
//! The session keeps deciding when an output is retiled, which command goes to
//! the active layout and what a finished evaluation places
//! (`tessera_core::commands::arbitrate_output`, `command_route`, `completion`);
//! the engine owns the scripts, the layout states, the evaluations in flight and
//! the changes the active layout has not heard yet. The core build has none
//! ([`NoCustomLayouts`]).
//!
//! Pattern: Strategy, with a Null Object for the core build.

use std::collections::BTreeSet;
use std::path::Path;
use std::time::Duration;

use serde_json::Value;
use tessera_backend::BackendEvent;
use tessera_core::layout::Placement;
use tessera_core::{Effect, OutputId, Session};
use tessera_i18n::Localizer;

use crate::{AppError, message_ids};

/// Wake-up callback of the loop, called when an evaluation finishes.
pub type LayoutWaker = std::sync::Arc<dyn Fn() + Send + Sync>;

/// The custom layout currently owning an output's arrangement.
#[derive(Clone, Debug, PartialEq)]
pub struct ActiveCustomLayout {
    /// Layout key as written in the configuration (file stem of the script).
    pub key: String,
    /// JavaScript source evaluated by the worker.
    pub source: String,
    /// Layout state threaded between `updateState`/`updateWithChange` calls.
    pub state: Option<Value>,
    /// What `Describe` reported for `source`, so a retile asks for the
    /// geometry alone.
    pub description: Option<Description>,
}

/// The `extends` a `Describe` reported, keyed by the source it described.
///
/// Pattern: none; a plain cache entry. `extends` depends only on the source,
/// so the entry is valid while the source hash matches.
#[derive(Clone, Debug, PartialEq)]
pub struct Description {
    /// [`source_hash`] of the source that was described.
    pub source_hash: u64,
    /// The native layout the source extends, if any.
    pub extends: Option<String>,
}

/// The hash a [`Description`] keys its source by.
pub fn source_hash(source: &str) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    source.hash(&mut hasher);
    hasher.finish()
}

impl ActiveCustomLayout {
    pub fn new(key: impl Into<String>, source: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            source: source.into(),
            state: None,
            description: None,
        }
    }

    /// The `extends` described for the current source, or `None` when it
    /// still has to be described.
    pub fn described_extends(&self) -> Option<Option<&str>> {
        self.description
            .as_ref()
            .filter(|description| description.source_hash == source_hash(&self.source))
            .map(|description| description.extends.as_deref())
    }

    /// Keeps what `other` learned about the same source from `Describe`.
    pub fn adopt_description(&mut self, other: &ActiveCustomLayout) {
        if self.described_extends().is_none()
            && other.source == self.source
            && other.described_extends().is_some()
        {
            self.description = other.description.clone();
        }
    }
}

/// What a finished evaluation produced.
#[derive(Clone, Debug, PartialEq)]
pub struct EvaluationOutcome {
    pub placements: Vec<Placement>,
    /// The first window the script identifies as main, if it names one.
    pub main_window: Option<tessera_core::layout::WindowId>,
    /// Layout state after the evaluation. It only differs from the state the
    /// evaluation started with when a command ran (`updateState`).
    pub state: Option<Value>,
}

/// One evaluation the engine finished, with what the session queued on it while it ran.
pub struct FinishedLayoutJob {
    /// The output the evaluation placed.
    pub output: OutputId,
    /// The layout as the evaluation left it, so the active one keeps what `Describe` learned.
    pub layout: ActiveCustomLayout,
    /// The ids of the windows the evaluation placed, in the order of [`CustomLayoutPort::window_ids`].
    pub window_ids: Vec<String>,
    /// Whether the result carries layout state: a command's or the one
    /// produced by delivered changes.
    pub carries_state: bool,
    /// The output was asked to retile while the evaluation ran.
    pub retile_again: bool,
    /// A failure is final: the evaluation was a second try, or ran a command.
    pub last_try: bool,
    /// Custom commands that arrived while the evaluation ran, in order.
    pub deferred_commands: Vec<Effect>,
    /// What the evaluation answered.
    pub result: LayoutResult,
}

/// What a finished evaluation answered.
#[derive(Clone, Debug, PartialEq)]
pub enum LayoutResult {
    /// The geometry and the layout state.
    Done(EvaluationOutcome),
    /// A failure, with the localized feedback that reports it; nothing falls back to a native layout.
    Failed { feedback: String },
}

/// The custom-layout engine of a session: its scripts, layout states,
/// evaluations in flight and queued changes. It places nothing: the session
/// plans the geometry it answers.
pub trait CustomLayoutPort {
    /// Discovers the scripts in `directory` again and activates each stored layout whose script
    /// changed, wherever it is in use. A missing directory is no
    /// script; any other failure clears them and gives its localized feedback.
    fn discover(&mut self, directory: &Path, localizer: &Localizer) -> Option<String>;
    /// Keys of the discovered scripts, in stable filename order.
    fn keys(&self) -> Vec<String>;
    /// Whether a script with `key` was discovered.
    fn has_script(&self, key: &str) -> bool;
    /// Reads the script `key`: a usage error when none was discovered, a load
    /// error when it cannot be read.
    fn load(&self, key: &str, localizer: &Localizer) -> Result<ActiveCustomLayout, AppError>;
    /// Stores `layout` and tells it that it now owns an arrangement; drops its own
    /// evaluations in flight and queued changes. Other layouts keep theirs.
    fn activate(&mut self, layout: ActiveCustomLayout);
    /// The stored layout `key`.
    fn layout(&self, key: &str) -> Option<&ActiveCustomLayout>;
    /// The stored layout `key`, to update.
    fn layout_mut(&mut self, key: &str) -> Option<&mut ActiveCustomLayout>;
    /// Wakes the loop through `waker` each time an evaluation finishes; the
    /// evaluations in flight are dropped.
    fn set_waker(&mut self, waker: LayoutWaker);
    /// Whether finished evaluations wake the loop by themselves.
    fn has_waker(&self) -> bool;
    /// Blocks until an evaluation finished since the last call or `timeout` passed; whether one did.
    fn wait_finished(&self, timeout: Duration) -> bool;
    /// Drops the evaluations in flight and the queued changes of every layout.
    fn clear_pending(&mut self);
    /// How many evaluations are still running.
    fn pending_jobs(&self) -> usize;
    /// Whether an evaluation of `output` is running.
    fn job_in_flight(&self, output: OutputId) -> bool;
    /// Whether a running evaluation will write the state of the layout `key` back.
    fn has_stateful_job(&self, key: &str) -> bool;
    /// Whether the layout `key` has changes waiting for it.
    fn has_changes(&self, key: &str) -> bool;
    /// Asks the running evaluation of `output` to be followed by a retile.
    fn retile_again(&mut self, output: OutputId);
    /// Queues `effect` behind the running evaluation of `output`, or, without
    /// `output` or one for it, behind the one that writes the state of the layout `key` back.
    fn defer(&mut self, key: &str, output: Option<OutputId>, effect: Effect);
    /// The ids of the windows an evaluation of `output` gets, in tiling order.
    fn window_ids(&self, session: &Session, output: OutputId) -> Result<Vec<String>, AppError>;
    /// Starts the geometry evaluation of `output` with `layout`, delivering the
    /// queued changes first when `deliver` says so.
    fn start_geometry(
        &mut self,
        layout: ActiveCustomLayout,
        output: OutputId,
        session: &Session,
        deliver: bool,
    ) -> Result<(), AppError>;
    /// Starts an isolated, read-only candidate evaluation under `generation`.
    fn start_swap_trial(
        &mut self,
        generation: u64,
        layout: ActiveCustomLayout,
        output: OutputId,
        session: &Session,
    ) -> Result<(), AppError>;
    /// Takes a completed isolated candidate, without consuming live jobs.
    fn next_swap_trial(&mut self, localizer: &Localizer) -> Option<(u64, FinishedLayoutJob)>;
    /// Discards candidate evaluations when the request is replaced.
    fn clear_swap_trials(&mut self);
    /// Starts the evaluation of `command` on `output` with `layout`.
    fn start_command(
        &mut self,
        layout: ActiveCustomLayout,
        output: OutputId,
        command: &str,
        session: &Session,
    ) -> Result<(), AppError>;
    /// Takes the next finished evaluation at or after `cursor`, in order,
    /// moving the cursor past each one still running; `None` once every one
    /// from the cursor on was polled. Nothing waits. The changes a failed
    /// evaluation carried wait for the next one of their layout.
    fn next_finished(
        &mut self,
        cursor: &mut usize,
        localizer: &Localizer,
    ) -> Option<FinishedLayoutJob>;
    /// Queues the layout changes `events` imply for each of the layouts `keys`, the ones in use.
    fn queue_changes(&mut self, keys: &BTreeSet<String>, events: &[BackendEvent]);
    /// Loads each of `scripts` off this thread, one after the other, and places nothing. The
    /// checks of an earlier call are dropped.
    fn check_scripts(&mut self, scripts: Vec<ActiveCustomLayout>);
    /// Whether a script waits for its check or its answer.
    fn checking_scripts(&self) -> bool;
    /// Takes the next finished check: the key of the script, and why it does not load. Nothing
    /// waits.
    fn next_checked(&mut self) -> Option<(String, Result<(), AppError>)>;
}

/// The custom layouts of the core build: no script, no evaluation.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoCustomLayouts;

impl CustomLayoutPort for NoCustomLayouts {
    fn discover(&mut self, _directory: &Path, _localizer: &Localizer) -> Option<String> {
        None
    }

    fn keys(&self) -> Vec<String> {
        Vec::new()
    }

    fn has_script(&self, _key: &str) -> bool {
        false
    }

    fn load(&self, _key: &str, _localizer: &Localizer) -> Result<ActiveCustomLayout, AppError> {
        Err(AppError::new(message_ids::COMMAND_UNAVAILABLE))
    }

    fn activate(&mut self, _layout: ActiveCustomLayout) {}

    fn layout(&self, _key: &str) -> Option<&ActiveCustomLayout> {
        None
    }

    fn layout_mut(&mut self, _key: &str) -> Option<&mut ActiveCustomLayout> {
        None
    }

    fn set_waker(&mut self, _waker: LayoutWaker) {}

    fn has_waker(&self) -> bool {
        false
    }

    fn wait_finished(&self, _timeout: Duration) -> bool {
        false
    }

    fn clear_pending(&mut self) {}

    fn pending_jobs(&self) -> usize {
        0
    }

    fn job_in_flight(&self, _output: OutputId) -> bool {
        false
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
        _output: OutputId,
        _session: &Session,
        _deliver: bool,
    ) -> Result<(), AppError> {
        Err(AppError::new(message_ids::COMMAND_UNAVAILABLE))
    }

    fn start_swap_trial(
        &mut self,
        _generation: u64,
        _layout: ActiveCustomLayout,
        _output: OutputId,
        _session: &Session,
    ) -> Result<(), AppError> {
        Err(AppError::new(message_ids::COMMAND_UNAVAILABLE))
    }

    fn next_swap_trial(&mut self, _localizer: &Localizer) -> Option<(u64, FinishedLayoutJob)> {
        None
    }

    fn clear_swap_trials(&mut self) {}

    fn start_command(
        &mut self,
        _layout: ActiveCustomLayout,
        _output: OutputId,
        _command: &str,
        _session: &Session,
    ) -> Result<(), AppError> {
        Err(AppError::new(message_ids::COMMAND_UNAVAILABLE))
    }

    fn next_finished(
        &mut self,
        _cursor: &mut usize,
        _localizer: &Localizer,
    ) -> Option<FinishedLayoutJob> {
        None
    }

    fn queue_changes(&mut self, _keys: &BTreeSet<String>, _events: &[BackendEvent]) {}

    fn check_scripts(&mut self, _scripts: Vec<ActiveCustomLayout>) {}

    fn checking_scripts(&self) -> bool {
        false
    }

    fn next_checked(&mut self) -> Option<(String, Result<(), AppError>)> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn described(source: &str, extends: &str) -> ActiveCustomLayout {
        let mut layout = ActiveCustomLayout::new("key", source);
        layout.description = Some(Description {
            source_hash: source_hash(source),
            extends: Some(extends.to_owned()),
        });
        layout
    }

    #[test]
    fn adopt_description_fills_a_missing_description_of_the_same_source_only() {
        let known = described("same source", "tall");

        let mut same = ActiveCustomLayout::new("key", "same source");
        same.adopt_description(&known);
        assert_eq!(same.described_extends(), Some(Some("tall")));

        let mut other_source = ActiveCustomLayout::new("key", "edited source");
        other_source.adopt_description(&known);
        assert_eq!(
            other_source.described_extends(),
            None,
            "a description of another source is not adopted"
        );
        assert!(other_source.description.is_none());

        let mut already = described("same source", "wide");
        already.adopt_description(&known);
        assert_eq!(
            already.described_extends(),
            Some(Some("wide")),
            "a valid description is never replaced"
        );

        let undescribed = ActiveCustomLayout::new("key", "same source");
        let mut empty = ActiveCustomLayout::new("key", "same source");
        empty.adopt_description(&undescribed);
        assert!(empty.description.is_none());
    }

    #[test]
    fn the_core_build_has_no_custom_layout() {
        let mut layouts = NoCustomLayouts;
        let localizer = Localizer::with_locale("en-US");
        assert_eq!(
            layouts.discover(Path::new("/nonexistent"), &localizer),
            None
        );
        assert!(layouts.keys().is_empty());
        layouts.activate(ActiveCustomLayout::new("spiral", "export default {}"));
        assert_eq!(layouts.layout("spiral"), None);
        assert_eq!(
            layouts.load("spiral", &localizer).unwrap_err().message_id(),
            message_ids::COMMAND_UNAVAILABLE
        );
        assert!(!layouts.wait_finished(Duration::from_secs(60)));
        assert_eq!(layouts.pending_jobs(), 0);
    }
}
