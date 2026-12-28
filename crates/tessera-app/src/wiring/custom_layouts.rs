// SPDX-License-Identifier: GPL-3.0-or-later
//! Custom layouts: discovery of the user's `.js` layouts, the sidecar
//! evaluation that answers them, and the geometry they produce.
//!
//! A custom layout owns the arrangement while it is active: native placements
//! are replaced by the geometry the sidecar returns, and a failure is reported
//! instead of falling back to a built-in layout.

use crate::extensions::Feature;
use crate::{CustomLayoutPort, FinishedLayoutJob, LayoutResult};
use tessera_ui::toolkit::component::Level;

use super::*;
use crate::wiring::frame_conciliation::trace::RelayoutCause;
use tessera_core::commands::{
    CommandRoute, CompletionNow, CompletionPrev, ForwardedCommand, Next, OutputAction, OutputState,
    arbitrate_output, command_route, completion, keep_deferred,
};
use tessera_i18n::ids;

pub(super) struct ScriptReadmission {
    before: Session,
    candidate: Session,
    window: WindowId,
    remaining: std::vec::IntoIter<WindowId>,
    deliver: bool,
}

/// Why a discovered script is marked as failing.
pub(super) enum ScriptFailure {
    /// It cannot be read or does not load.
    Load(AppError),
    /// It loads, and its last evaluation failed with this localized feedback.
    Run(String),
}

impl App {
    /// Directory holding the user's `.js` layouts: `layouts/` beside the
    /// configuration file (`~/.config/tessera/layouts/`).
    pub(super) fn custom_layouts_directory(&self) -> Option<PathBuf> {
        Some(self.store.path().parent()?.join("layouts"))
    }

    /// Discovers the user's custom layouts again.
    ///
    /// A missing directory is the normal case. Any other I/O failure is
    /// reported as localized feedback and never aborts the session.
    pub fn refresh_custom_layouts(&mut self) {
        let Some(directory) = self.custom_layouts_directory() else {
            return;
        };
        if let Some(feedback) = self.layouts.discover(&directory, &self.localizer) {
            self.push_feedback(tessera_ui::hud::HudNotice::told(Level::Failure, feedback));
        }
        self.check_custom_layouts();
    }

    /// Forgets whether the discovered scripts load and asks the engine again, for each one that
    /// can be read. A session that may not use custom layouts runs none.
    pub(super) fn check_custom_layouts(&mut self) {
        let allowed = self.require(Feature::CUSTOM_LAYOUTS).is_ok();
        let mut readable = Vec::new();
        self.discovered_layouts = self
            .layouts
            .keys()
            .into_iter()
            .map(|key| match self.layouts.load(&key, &self.localizer) {
                Ok(script) => {
                    readable.push(script);
                    (key, None)
                }
                Err(error) => (key, Some(Err(ScriptFailure::Load(error)))),
            })
            .collect();
        if !allowed {
            readable.clear();
        }
        self.layouts.check_scripts(readable);
    }

    /// Takes the answers of the load checks, and tells an open preferences window.
    fn take_custom_layout_checks(&mut self) {
        while let Some((key, answer)) = self.layouts.next_checked() {
            if let Some((_, loads)) = self
                .discovered_layouts
                .iter_mut()
                .find(|(discovered, _)| *discovered == key)
            {
                // The script loads, and failed on a monitor before this answer came.
                if answer.is_ok() && matches!(loads, Some(Err(ScriptFailure::Run(_)))) {
                    continue;
                }
                *loads = Some(answer.map_err(ScriptFailure::Load));
                self.record_preferences_change(SessionChange::Values);
            }
        }
    }

    /// Marks the script `key` by how its evaluation ended, `failure` being the feedback of one
    /// that failed, and tells an open preferences window. A script that works on one monitor
    /// stays marked while it fails on another.
    fn mark_script(&mut self, key: &str, failure: Option<String>) {
        let fails_elsewhere = || {
            self.failed_layouts.keys().any(|output| {
                self.custom_layout_of(Some(*output))
                    .is_some_and(|layout| layout.key == key)
            })
        };
        if failure.is_none() && fails_elsewhere() {
            return;
        }
        let Some((_, loads)) = self
            .discovered_layouts
            .iter_mut()
            .find(|(discovered, _)| discovered == key)
        else {
            return;
        };
        *loads = match (&*loads, failure) {
            (Some(Err(ScriptFailure::Run(_))), None) => Some(Ok(())),
            (Some(Err(ScriptFailure::Load(_))), _) | (_, None) => return,
            (Some(Err(ScriptFailure::Run(known))), Some(feedback)) if *known == feedback => return,
            (_, Some(feedback)) => Some(Err(ScriptFailure::Run(feedback))),
        };
        self.record_preferences_change(SessionChange::Values);
    }

    /// The rows of the discovered layouts on the Layouts page.
    pub(crate) fn custom_layout_rows(&self) -> Vec<tessera_ui::preferences::CustomLayoutRow> {
        use tessera_ui::preferences::{CustomLayoutRow, CustomLayoutStatus};
        self.discovered_layouts
            .iter()
            .map(|(key, loads)| CustomLayoutRow {
                id: key.clone(),
                name: format!("{key}.js"),
                status: match loads {
                    None => CustomLayoutStatus::Unknown,
                    Some(Ok(())) => CustomLayoutStatus::Loads,
                    Some(Err(ScriptFailure::Load(error))) => {
                        CustomLayoutStatus::Fails(error.render(&self.localizer))
                    }
                    Some(Err(ScriptFailure::Run(feedback))) => {
                        CustomLayoutStatus::Fails(feedback.clone())
                    }
                },
            })
            .collect()
    }

    /// Keys of the discovered custom layouts, in stable filename order.
    pub fn available_custom_layouts(&self) -> Vec<String> {
        self.layouts.keys()
    }

    /// Activates the discovered custom layout `key` on the focused output and
    /// tiles every output again. An unknown key or an unreadable script is
    /// refused and leaves the current arrangement untouched.
    pub(crate) fn select_custom_layout(&mut self, key: &str) -> Result<(), AppError> {
        self.choose_custom_layout(key)?;
        self.flush_effects()
    }

    /// `select_custom_layout` with its retile left in the queue: what it refuses, it refuses
    /// before anything changes.
    pub(super) fn choose_custom_layout(&mut self, key: &str) -> Result<(), AppError> {
        self.store.allow_arrangement()?;
        self.require(Feature::CUSTOM_LAYOUTS)?;
        let layout = self.layouts.load(key, &self.localizer)?;
        self.adopt_custom_layout(layout)?;
        self.persist_output_layouts();
        self.persist_workspace_layouts();
        self.push_retile_all(RelayoutCause::CustomLayout);
        Ok(())
    }

    /// Loads the custom layouts the slots name and the session has not loaded yet. The
    /// slots of one that cannot be loaded go to their built-in layout, and one notice
    /// names it. Without custom layouts the choices stay suspended, and one notice says so.
    /// The caller retiles.
    pub(super) fn resume_custom_layouts(&mut self) {
        let named = self.state.custom_layout_keys();
        let (message, names) = if self.require(Feature::CUSTOM_LAYOUTS).is_ok() {
            let mut lost = Vec::new();
            for key in named {
                if self.layouts.layout(&key).is_some() && self.layouts.has_script(&key) {
                    continue;
                }
                match self.layouts.load(&key, &self.localizer) {
                    Ok(layout) => self.layouts.activate(layout),
                    Err(error) => {
                        tracing::warn!(code = %error.message_id(), "custom layout not restored");
                        self.state.forget_custom_layout(&key);
                        lost.push(key);
                    }
                }
            }
            (ids::UI_CUSTOM_LAYOUT_NOT_RESTORED, lost)
        } else {
            (
                ids::UI_CUSTOM_LAYOUT_NOT_RESTORED_WITHOUT_PRO,
                named.into_iter().collect(),
            )
        };
        if !names.is_empty() {
            let notice = self
                .localizer
                .text_with_pairs(message, &[("names", names.join(", "))]);
            self.push_feedback(tessera_ui::hud::HudNotice::told(Level::Warning, notice));
        }
    }

    /// Replaces the custom-layout engine of this session and discovers the
    /// user's layouts again with it.
    pub fn install_custom_layouts(&mut self, layouts: Box<dyn CustomLayoutPort>) {
        self.layouts = layouts;
        self.refresh_custom_layouts();
    }

    /// Blocks until a custom-layout evaluation finished since the last call or `timeout` passed;
    /// whether one did. For callers with no event loop to be woken by.
    pub fn wait_for_custom_layout(&self, timeout: std::time::Duration) -> bool {
        self.layouts.wait_finished(timeout)
    }

    /// Makes `layout` own the arrangement without retiling; custom commands are
    /// forwarded to it until a native layout is selected. Refused unless the
    /// session may use custom layouts: every activation passes here.
    pub fn adopt_custom_layout(&mut self, layout: ActiveCustomLayout) -> Result<(), AppError> {
        self.require(Feature::CUSTOM_LAYOUTS)?;
        let target = self.state.command_output();
        self.state
            .resolve_scope(target)
            .map_err(|error| AppError::command(&error))?;
        self.activate_custom_layout(layout, target);
        Ok(())
    }

    fn activate_custom_layout(&mut self, layout: ActiveCustomLayout, target: Option<OutputId>) {
        let key = layout.key.clone();
        self.failed_layouts.clear();
        self.layouts.activate(layout);
        self.state
            .set_layout_choice(target, tessera_core::model::LayoutChoice::Custom(key));
    }

    /// Drops the custom layout of `output`, or of the command output when `None`.
    /// An evaluation of it still running is discarded when it ends
    /// ([`Self::complete_custom_job`]), so the other outputs keep theirs.
    pub(crate) fn clear_custom_layout(&mut self, output: Option<OutputId>) {
        self.state.set_layout_choice(
            output.or_else(|| self.state.command_output()),
            tessera_core::model::LayoutChoice::Native,
        );
    }

    /// How many custom-layout evaluations the sidecar is still answering.
    pub fn pending_custom_layouts(&self) -> usize {
        self.layouts.pending_jobs()
    }

    /// Why the custom layout of one of `outputs` left it as it was: its latest evaluation failed.
    pub(crate) fn custom_layout_failure(&self, outputs: &[OutputId]) -> Option<&str> {
        let failed = outputs
            .iter()
            .filter(|id| self.custom_layout_of(Some(**id)).is_some())
            .find_map(|id| self.failed_layouts.get(id))?;
        Some(failed)
    }

    /// The custom layout that arranges `output`, if any. A choice kept while the
    /// session may not use custom layouts is suspended and reads as none.
    pub fn custom_layout_of(&self, output: Option<OutputId>) -> Option<&ActiveCustomLayout> {
        if self.require(Feature::CUSTOM_LAYOUTS).is_err() {
            return None;
        }
        self.layouts.layout(self.state.custom_layout_key(output)?)
    }

    /// Keys of the custom layouts that arrange an output.
    pub(super) fn custom_layouts_in_use(&self) -> std::collections::BTreeSet<String> {
        self.state
            .tiled_outputs()
            .into_iter()
            .filter_map(|output| Some(self.custom_layout_of(Some(output))?.key.clone()))
            .collect()
    }

    /// The custom layout named by the slot of `output`, suspended or not.
    pub fn stored_custom_key(&self, output: Option<OutputId>) -> Option<String> {
        self.state.custom_layout_key(output).map(str::to_owned)
    }

    /// Native placements for `output`, or the custom layout's geometry when one
    /// owns the arrangement. A custom-layout failure is reported through the HUD
    /// and leaves the windows where they are; it never falls back to a native
    /// layout.
    pub(super) fn output_placements(
        &mut self,
        output: OutputId,
    ) -> Result<Option<Vec<tessera_core::layout::Placement>>, EffectFailure> {
        self.failed_layouts.remove(&output);
        let job_in_flight = self.layouts.job_in_flight(output);
        if !job_in_flight {
            self.script_readmissions.remove(&output);
        }
        // A job in flight needs no window set: the retile waits for it.
        let layout = self.custom_layout_of(Some(output)).cloned();
        let window_ids = if layout.is_some() && self.state.policy.tiling_enabled && !job_in_flight {
            Some(self.layouts.window_ids(&self.state, output)?)
        } else {
            None
        };
        let action = arbitrate_output(OutputState {
            layout_active: layout.is_some(),
            tiling: self.state.policy.tiling_enabled,
            job_in_flight,
            stateful_job_in_flight: layout
                .as_ref()
                .is_some_and(|layout| self.layouts.has_stateful_job(&layout.key)),
            has_windows: window_ids.as_ref().is_some_and(|ids| !ids.is_empty()),
            has_changes: layout
                .as_ref()
                .is_some_and(|layout| self.layouts.has_changes(&layout.key)),
        });
        match action {
            OutputAction::Native => match self.state.placements_for_output(output) {
                Ok(placements) => {
                    self.overflow.note_stuck(output, false);
                    Ok(Some(placements))
                }
                // The windows do not fit the area at all. The policy
                // decides what happens to the window that cannot be tiled;
                // an overlap is never an option. Nothing is placed here: the
                // output keeps its orders, so the frames stay corrected and
                // reported instead of silently dropped, and the retile the
                // policy queues replaces them.
                Err(CoreError::Layout(error)) if error.is_refusal() => {
                    tracing::debug!(
                        event = "LayoutRefused",
                        %error,
                        ?output,
                        layout = ?self.state.effective(Some(output)).layout(),
                        windows = self.state.tiled_window_ids(output).len(),
                        area = ?self.state.output_work_area(output),
                    );
                    self.apply_overflow_policy_for_output(output)?;
                    Ok(None)
                }
                Err(error) => Err(EffectFailure::Fatal(AppError::command(&error))),
            },
            OutputAction::Empty => Ok(Some(Vec::new())),
            // The sidecar answers off this thread: the geometry is applied by
            // `poll_custom_layouts` once the evaluation finishes, so nothing is
            // placed here.
            OutputAction::Retile => {
                self.layouts.retile_again(output);
                Ok(None)
            }
            OutputAction::Defer => {
                frame_conciliation::trace::log_relayout(
                    &self.localizer,
                    output,
                    RelayoutCause::CustomLayout,
                );
                let layout = layout.expect("deferred for an active layout");
                self.layouts
                    .defer(&layout.key, None, Effect::Retile { output });
                Ok(None)
            }
            OutputAction::Start { deliver } => {
                let layout = layout.expect("started for an active layout");
                let candidates = tessera_core::overflow::readmission_candidates(
                    &self.state,
                    output,
                    self.overflow_policy(),
                );
                if self.start_script_readmission(
                    &layout,
                    output,
                    candidates.into_iter(),
                    deliver,
                )? {
                    return Ok(None);
                }
                self.layouts
                    .start_geometry(layout, output, &self.state, deliver)?;
                Ok(None)
            }
        }
    }

    /// Applies the custom-layout evaluations the sidecar has answered.
    ///
    /// Called from the tick; it never waits for an evaluation that is still
    /// running. Returns whether any evaluation completed.
    pub(super) fn poll_custom_layouts(&mut self) -> Result<bool, EffectFailure> {
        self.take_custom_layout_checks();
        let mut completed = false;
        let mut cursor = 0;
        while let Some(job) = self.layouts.next_finished(&mut cursor, &self.localizer) {
            completed = true;
            self.complete_custom_job(job)?;
        }
        self.advance_script_exchange()?;
        if completed {
            self.flush_effects_classified_or_drop_frames()?;
        }
        Ok(completed)
    }

    /// Flushes the queued effects. While the session awaits a validated snapshot the frames
    /// and retiles are dropped silently, as the next snapshot re-plans them; any other
    /// effect is the user's, and dropping it must say so, as the flush does.
    pub(super) fn flush_effects_classified_or_drop_frames(&mut self) -> Result<(), EffectFailure> {
        if self.state.validity.resync_required()
            && self
                .effects
                .iter()
                .all(|effect| matches!(effect, Effect::ApplyFrames { .. } | Effect::Retile { .. }))
        {
            self.effects.clear();
            return Ok(());
        }
        self.flush_effects_classified()
    }

    fn start_script_readmission(
        &mut self,
        layout: &ActiveCustomLayout,
        output: OutputId,
        mut remaining: std::vec::IntoIter<WindowId>,
        deliver: bool,
    ) -> Result<bool, EffectFailure> {
        let Some((window, candidate)) = remaining.find_map(|window| {
            let proposed =
                tessera_core::overflow::readmission_candidate(&self.state, output, window)?;
            Some((window, proposed))
        }) else {
            return Ok(false);
        };
        self.layouts
            .start_geometry(layout.clone(), output, &candidate, false)?;
        self.script_readmissions.insert(
            output,
            ScriptReadmission {
                before: self.state.clone(),
                candidate,
                window,
                remaining,
                deliver,
            },
        );
        Ok(true)
    }

    fn complete_script_readmission(
        &mut self,
        job: FinishedLayoutJob,
        trial: ScriptReadmission,
    ) -> Result<(), EffectFailure> {
        let output = job.output;
        self.effects.extend(job.deferred_commands);
        let Some(layout) = self.custom_layout_of(Some(output)).cloned() else {
            return Ok(());
        };
        if trial.before != self.state
            || layout.key != job.layout.key
            || layout.source != job.layout.source
            || layout.state != job.layout.state
        {
            self.push_retile(output, RelayoutCause::CustomLayout);
            return Ok(());
        }
        if let LayoutResult::Done(done) = job.result
            && self.layouts.window_ids(&trial.candidate, output)? == job.window_ids
            && trial
                .candidate
                .output_work_area(output)
                .is_some_and(|area| {
                    done.placements.iter().all(|placement| {
                        let floor = trial.candidate.minimum_floor(placement.window);
                        trial
                            .candidate
                            .window(placement.window)
                            .is_some_and(|window| {
                                window.output() == output && trial.candidate.is_window_tiled(window)
                            })
                            && area.intersection(placement.frame) == Some(placement.frame)
                            && placement.frame.width() >= floor.width
                            && placement.frame.height() >= floor.height
                    })
                })
            && done.placements.iter().any(|placement| {
                placement.window == trial.window
                    && tessera_core::overflow::accepts_readmission_slot(
                        &self.state,
                        trial.window,
                        tessera_core::overflow::LearnedMinimum {
                            width: placement.frame.width(),
                            height: placement.frame.height(),
                        },
                    )
            })
        {
            let from = self.state.window(trial.window).map(Window::output);
            self.state = trial.candidate;
            if let Some(from) = from.filter(|&from| from != output) {
                self.effects.push(Effect::MoveWindowToOutput {
                    window: trial.window,
                    output,
                });
                self.push_retile(from, RelayoutCause::Overflow);
            }
            self.overflow.sync_readmitted(&self.state);
            self.frames.record_membership(&self.state);
            self.plan_output_frames(output, done.placements, Some(&layout.key))?;
            if trial.deliver || job.retile_again || trial.remaining.len() != 0 {
                self.push_retile(output, RelayoutCause::CustomLayout);
            }
        } else if !self.start_script_readmission(&layout, output, trial.remaining, trial.deliver)? {
            self.layouts
                .start_geometry(layout, output, &self.state, trial.deliver)?;
        }
        Ok(())
    }

    /// Applies one finished evaluation, reports its failure, and schedules the
    /// work that arrived while it ran.
    fn complete_custom_job(&mut self, job: FinishedLayoutJob) -> Result<(), EffectFailure> {
        if self.is_script_exchange_reply(job.output) {
            return self.complete_script_exchange(job);
        }
        if let Some(trial) = self.script_readmissions.remove(&job.output) {
            return self.complete_script_readmission(job, trial);
        }
        let FinishedLayoutJob {
            output,
            layout,
            window_ids,
            carries_state,
            retile_again,
            last_try,
            deferred_commands,
            result,
        } = job;

        // The output may have another layout by now, whose geometry this is not.
        let still_chosen = self
            .custom_layout_of(Some(output))
            .is_some_and(|current| current.key == layout.key);
        // `extends` depends only on the source: later evaluations skip
        // `Describe` once one reported it.
        if let Some(current) = self.layouts.layout_mut(&layout.key) {
            current.adopt_description(&layout);
        }
        // The output may have been unplugged while the sidecar answered. Its
        // placements and retile mean nothing now; the state the layout wrote
        // and the commands queued for the other outputs still count.
        let output_present = self.state.output_work_area(output).is_some();
        let ok = matches!(result, LayoutResult::Done(_));
        let mut outcome = None;
        match result {
            // A failure never falls back to a native layout. The user hears of one that no
            // second try can heal.
            LayoutResult::Failed { feedback } if still_chosen && last_try => {
                self.failed_layouts.insert(output, feedback.clone());
                self.mark_script(&layout.key, Some(feedback.clone()));
                self.push_feedback(tessera_ui::hud::HudNotice::told(Level::Failure, feedback));
            }
            LayoutResult::Failed { .. } => {}
            LayoutResult::Done(done) => {
                self.failed_layouts.remove(&output);
                self.mark_script(&layout.key, None);
                outcome = Some(done);
            }
        }
        // Windows that changed while the sidecar answered make its
        // placements describe a window set that no longer exists.
        let windows_unchanged = if ok && output_present && still_chosen {
            self.layouts.window_ids(&self.state, output)? == window_ids
        } else {
            false
        };
        let steps = completion(
            CompletionPrev {
                carries_state,
                retile_again,
                last_try,
            },
            CompletionNow {
                ok,
                output_present,
                windows_unchanged,
            },
        );
        let mut new_state = false;
        for step in steps {
            match step {
                Next::StoreState => {
                    if let Some(done) = &outcome
                        && let Some(stored) = self.layouts.layout_mut(&layout.key)
                    {
                        new_state = stored.state != done.state;
                        stored.state = done.state.clone();
                    }
                }
                Next::Plan => {
                    if let Some(done) = outcome.take() {
                        self.plan_output_frames(output, done.placements, Some(&layout.key))?;
                    }
                }
                Next::PushRetile => self.push_retile(output, RelayoutCause::CustomLayout),
            }
        }
        self.effects.extend(
            deferred_commands
                .into_iter()
                .filter(|effect| keep_deferred(effect, output, output_present)),
        );
        if new_state {
            self.retile_others_of_script(&layout.key, output);
        }
        Ok(())
    }

    /// Retiles the outputs other than `placed` that show the script `key`: it has one state for
    /// all of them. One whose retile is queued already is not asked for twice.
    fn retile_others_of_script(&mut self, key: &str, placed: OutputId) {
        for output in self.state.tiled_outputs() {
            let shows_it = output != placed
                && !self.state.tiled_window_ids(output).is_empty()
                && self
                    .custom_layout_of(Some(output))
                    .is_some_and(|layout| layout.key == key);
            if shows_it && !self.effects.contains(&Effect::Retile { output }) {
                self.push_retile(output, RelayoutCause::CustomLayout);
            }
        }
    }

    /// Dispatches a layout command to the active custom layout and applies the
    /// geometry it produces.
    ///
    /// The effect carries `command1`–`command4` and the native main-pane
    /// commands (`expandMain`, `shrinkMain`, `increaseMain`, `decreaseMain`,
    /// the reference implementation's `commands` keys). Without an active
    /// custom layout the command is ignored, as it is for built-in layouts.
    ///
    /// The sidecar answers off this thread; the geometry is applied by
    /// `poll_custom_layouts`. A command that arrives while the output's
    /// evaluation is still running waits for it, so layout state is threaded
    /// through the commands in order.
    pub(super) fn forward_to_custom_layout(
        &mut self,
        command: ForwardedCommand,
        output: OutputId,
        workspace: CoreWorkspaceId,
    ) -> Result<(), EffectFailure> {
        let layout = self.custom_layout_of(Some(output)).cloned();
        let route = command_route(
            layout.is_some(),
            self.layouts.job_in_flight(output),
            layout
                .as_ref()
                .is_some_and(|layout| self.layouts.has_stateful_job(&layout.key)),
        );
        let effect = Effect::ForwardToCustomLayout {
            command,
            output,
            workspace,
        };
        match route {
            CommandRoute::Ignore => {}
            // A command writes the layout state back: it waits for the job
            // that will write it first, whichever output that job belongs to.
            CommandRoute::Defer => {
                let layout = layout.expect("routed as active");
                self.layouts.defer(&layout.key, Some(output), effect);
            }
            CommandRoute::Start => {
                let Effect::ForwardToCustomLayout { command, .. } = effect else {
                    unreachable!("built above");
                };
                let layout = layout.expect("routed as active");
                self.layouts
                    .start_command(layout, output, command.as_ref(), &self.state)?;
            }
        }
        Ok(())
    }
}
