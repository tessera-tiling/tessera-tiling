// SPDX-License-Identifier: GPL-3.0-or-later
//! Schedule a single notice while startup and shortcut registration settle.
use super::{App, AppError, preferences::model::preferences_model};
use std::time::Instant;
use tessera_ui::preferences::problems::{Problem, notice, present_problems};

#[derive(Default)]
pub(super) struct ProblemNotices {
    start_end: Option<Instant>,
    due: Option<Instant>,
    held: bool,
    told: Vec<Problem>,
    pub(super) first_failure: Option<String>,
    /// The file is correct again and the user does not know yet.
    pub(super) recovered: bool,
}

impl ProblemNotices {
    pub(super) fn start(&mut self, now: Instant) {
        self.start_end = Some(now + tessera_core::timing::START_NOTICE_WAIT);
        self.due = self.start_end;
    }
    pub(super) fn found(&mut self, now: Instant) {
        self.due
            .get_or_insert(self.start_end.map_or(now, |end| end.max(now)));
    }
    pub(super) fn deadline(&self, presenting: bool) -> Option<Instant> {
        self.due.filter(|_| !presenting)
    }
}

impl App {
    pub(super) fn report_scheduled_save(&mut self, result: Result<(), AppError>) {
        if let Err(error) = result {
            // The retry of another change is not about the window sizes.
            let other = self.store.last_write_failure.is_some() && !self.store.window_sizes_unsaved;
            self.report_write_failure(&error);
            self.store.window_sizes_unsaved = !other && error.is_write_refused();
        }
    }
    pub(super) fn record_first_failure(&mut self, error: &AppError) {
        if !self.accessibility_withheld() && error.permission_notice(&self.localizer).is_none() {
            self.record_preferences_change(tessera_ui::SessionChange::Values);
            let id = if error.message_id() == crate::message_ids::OPERATION_CONFIRMATION_TIMEOUT {
                tessera_i18n::ids::UI_PROBLEM_NO_ANSWER
            } else {
                error.message_id()
            };
            self.problems.first_failure = Some(self.localizer.text(id));
        }
    }
    /// Says that the corrected file is in force, once its arrangement is done. The other
    /// problems wait again, so none of them covers this notice.
    pub(super) fn tell_recovery(&mut self) {
        if !std::mem::take(&mut self.problems.recovered) {
            return;
        }
        self.push_feedback(self.localizer.text(if self.state.policy.tiling_enabled {
            "ui-config-back"
        } else {
            "ui-config-off"
        }));
        self.problems.start(self.clock.now());
    }
    pub(super) fn tell_problems(&mut self) {
        // The notice that says why tiling is paused stays alone: another one would cover it.
        if self.allow_arrangement().is_err() || self.problems.recovered {
            self.problems.due = None;
            return;
        }
        let now = self.clock.now();
        if self
            .shortcuts
            .registration
            .as_ref()
            .is_some_and(|collisions| {
                collisions.iter().any(|collision| {
                    use tessera_backend::BindingOwner;
                    !matches!(
                        collision.owner,
                        BindingOwner::System | BindingOwner::Unresolved { .. }
                    )
                })
            })
            && !self.problems.told.contains(&Problem::Shortcuts)
            || self.problems.start_end.is_some()
                && !self.store.file_warnings.is_empty()
                && !self.problems.told.contains(&Problem::Settings)
        {
            self.problems.found(now);
        }
        let Some(due) = self.problems.due else { return };
        if self.state.presentation_mode {
            self.problems.held = true;
            return;
        }
        if now < due {
            return;
        }
        self.problems.due = None;
        let held = std::mem::take(&mut self.problems.held);
        let model = preferences_model(self);
        let mut pending = present_problems(&model);
        pending.retain(|kind| match kind {
            Problem::Save => !self.store.save_told,
            _ => !self.problems.told.contains(kind),
        });
        if pending.is_empty() {
            return;
        }
        let message = notice(
            &model,
            &pending,
            Some(due) == self.problems.start_end,
            held,
            self.store.failed_change_is_open(),
            &self.localizer,
        );
        for kind in pending {
            if kind == Problem::Save {
                self.store.save_told = true;
            } else {
                self.problems.told.push(kind);
            }
        }
        self.push_feedback(message);
    }
}

#[cfg(test)]
mod tests;
