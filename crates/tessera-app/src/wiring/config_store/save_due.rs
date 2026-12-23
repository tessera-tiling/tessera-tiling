// SPDX-License-Identifier: GPL-3.0-or-later
//! When the next write of the settings file is due: the save that waits for more changes, and the
//! new try of a save that failed.

use std::time::{Duration, Instant};

use super::super::startup::first_start;
use super::{ConfigStore, fault};
use crate::AppError;

/// How long a change whose save failed waits for the next try, when nothing else writes it before.
pub(in crate::wiring) const SAVE_RETRY_DELAY: Duration = Duration::from_secs(60);

impl ConfigStore {
    /// Schedules a save after `tessera_core::commands::REMEMBERED_LAYOUT_SAVE_DELAY`
    /// from `now`, unless one is already scheduled: later changes join it.
    pub(in crate::wiring) fn schedule_save(&mut self, now: Instant) {
        if self.fault.is_some() {
            return;
        }
        let due = now + tessera_core::commands::REMEMBERED_LAYOUT_SAVE_DELAY;
        // A new change does not wait for the retry of an older one.
        self.save_due = Some(self.save_due.map_or(due, |open| open.min(due)));
    }

    /// [`Self::save`] for a change that the session keeps when the save fails: the error goes to
    /// `unsaved` too, and the save is tried again. A change that no file can hold is not kept,
    /// because no later save would work, and [`Self::retry_save`] says when no change is.
    pub(in crate::wiring) fn save_or_retry(&mut self, now: Instant) -> Result<(), AppError> {
        let saved = self.save();
        if let Err(error) = &saved {
            self.failed_change_stays = false;
            if self.config.stored_keys(&self.path).is_ok() {
                self.retry_save(now);
            }
            if self.failed_change_stays {
                self.unsaved = Some(error.clone());
            }
        }
        saved
    }

    /// Notes that the session keeps a change whose save failed, and schedules that save again
    /// while the session holds a change that the file lacks. While the file is broken or the session
    /// is stopped no change applies and no tick tries again, so the change goes back.
    pub(in crate::wiring) fn retry_save(&mut self, now: Instant) {
        self.failed_change_stays = self.allow_arrangement().is_ok();
        if self.failed_change_stays {
            self.save_what_differs(now);
        }
    }

    /// Schedules a save while the session holds a change that the file lacks.
    pub(in crate::wiring) fn save_what_differs(&mut self, now: Instant) {
        if self.unsaved_base.is_some() || self.config != self.layered(&self.base()) {
            self.save_due.get_or_insert(now + SAVE_RETRY_DELAY);
        }
    }

    /// Whether the user has a change that the file lacks and that is no layout. The active profile
    /// can cover it, so this compares what is beneath the profile.
    pub(in crate::wiring) fn a_setting_is_open(&self) -> bool {
        let mut file = self.base();
        file.apply_overrides(&self.overrides);
        self.profile_base().with_layouts_of(&file) != file
    }

    /// Whether the change whose save failed last is in force now and its save is tried again.
    pub(in crate::wiring) fn failed_change_is_open(&self) -> bool {
        self.failed_change_stays && self.save_due.is_some()
    }

    /// Gives up the kept answer to the first question when the person wrote the setting into the
    /// file after it. The retry of the failed save would put the older answer over that text.
    fn yield_to_newer_choice(&mut self) {
        if self.tiling_override().is_some() || first_start::remembered(&self.path).is_none() {
            return;
        }
        let Ok((file, _, text)) = fault::read(&self.path, &self.overrides, false, &self.pause)
        else {
            return;
        };
        if first_start::fallback(&self.path, text.as_deref()).is_none() {
            self.config.tiling_enabled = file.tiling_enabled;
        }
    }

    /// The session reports a failed save without rolling back the visible layout.
    pub(in crate::wiring) fn flush_scheduled_save(
        &mut self,
        now: Instant,
        force: bool,
    ) -> Result<(), AppError> {
        if self.save_due.is_none_or(|due| !force && due > now) {
            return Ok(());
        }
        self.yield_to_newer_choice();
        self.save_due = None;
        self.save()
    }
}
