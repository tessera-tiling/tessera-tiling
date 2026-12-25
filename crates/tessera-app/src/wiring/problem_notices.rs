// SPDX-License-Identifier: GPL-3.0-or-later
//! Schedule a single notice while startup and shortcut registration settle.
use super::{App, AppError, preferences::model::preferences_model};
use std::{collections::BTreeSet, path::PathBuf, time::Instant};
use tessera_ui::hud::HudNotice;
use tessera_ui::preferences::problems::{Problem, notice, present_problems};
use tessera_ui::toolkit::component::Level;

#[derive(Default)]
pub(super) struct ProblemNotices {
    start_end: Option<Instant>,
    due: Option<Instant>,
    held: bool,
    first_page_held: bool,
    told: Vec<Problem>,
    /// What a notice told about the file, in this session or an earlier one ([`told_as`]).
    named: BTreeSet<String>,
    file: Option<PathBuf>,
    pub(super) first_failure: Option<String>,
    /// The file is correct again and the user does not know yet.
    pub(super) recovered: bool,
}

impl ProblemNotices {
    pub(super) fn load(file: Option<PathBuf>) -> Self {
        let named = file
            .as_ref()
            .and_then(|file| std::fs::read(file).ok())
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        Self {
            named,
            file,
            ..Self::default()
        }
    }
    /// Keeps what the file has now, so a setting that comes back is told again.
    fn remember(&mut self, now: BTreeSet<String>) {
        if self.named == now {
            return;
        }
        self.named = now;
        if let Some(file) = &self.file
            && let Ok(bytes) = serde_json::to_vec(&self.named)
            && let Err(error) = super::sync::write_atomic(file, &bytes)
        {
            tracing::debug!(%error, "could not save the settings that were told");
        }
    }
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

/// A warning as the memory of the notices knows it: the setting, the reason and the value, so a
/// wrong value in place of another wrong one is news. The line in the file is not part of it.
fn told_as(warning: &tessera_config::ConfigDiagnostic) -> String {
    let name = warning.field.as_ref().unwrap_or(&warning.code);
    format!("{name}: {}: {}", warning.code, warning.detail)
}

impl App {
    /// Whether the first page or the page about the permission is up or about to open: a notice
    /// would cover it. A first page that cannot open yet holds nothing back.
    pub(super) fn first_page_shows(&self) -> bool {
        let opens = self.login_pending && self.welcome().is_some_and(|w| w.can_arrange);
        opens || self.welcome_visible || self.accessibility_withheld()
    }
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
        let text = self.localizer.text(if self.state.policy.tiling_enabled {
            "ui-config-back"
        } else {
            "ui-config-off"
        });
        self.push_feedback(HudNotice::told(Level::Info, text));
        self.problems.start(self.clock.now());
    }
    pub(super) fn tell_problems(&mut self) {
        // The notice that says why tiling is paused stays alone: another one would cover it.
        if self.allow_arrangement().is_err() || self.problems.recovered {
            self.problems.due = None;
            self.problems.first_page_held = false;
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
                && !self.problems.told.contains(&Problem::Settings)
                && self
                    .store
                    .file_warnings
                    .iter()
                    .any(|warning| !self.problems.named.contains(&told_as(warning)))
        {
            self.problems.found(now);
        }
        let Some(due) = self.problems.due else { return };
        self.problems.held |= self.state.presentation_mode;
        if self.first_page_shows() {
            self.problems.first_page_held = true;
            return;
        }
        if std::mem::take(&mut self.problems.first_page_held) {
            self.problems.start(now);
            return;
        }
        if self.state.presentation_mode {
            return;
        }
        if now < due {
            return;
        }
        self.problems.due = None;
        let held = std::mem::take(&mut self.problems.held);
        let mut model = preferences_model(self);
        let unused = model.debug.file_warnings.len();
        if !self.problems.told.contains(&Problem::Settings) {
            let warnings = &mut model.debug.file_warnings;
            // The model lists the warnings of the file first, then those that name no setting.
            let mut of_file = self.store.file_warnings.iter().map(told_as);
            let all: Vec<_> = warnings
                .iter()
                .map(|w| of_file.next().unwrap_or_else(|| w.name.clone()))
                .collect();
            let mut each = all.iter();
            warnings.retain(|_| {
                each.next()
                    .is_some_and(|told| !self.problems.named.contains(told))
            });
            self.problems.remember(all.into_iter().collect());
        }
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
            model.debug.file_warnings.len() == unused,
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
