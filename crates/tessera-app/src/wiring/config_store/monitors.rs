// SPDX-License-Identifier: GPL-3.0-or-later
//! The entries of the connected monitors, read under each of their names.

use super::*;

impl ConfigStore {
    /// Saves the gap of the monitor set beneath a profile that supplies its own.
    pub(in crate::wiring) fn restore_monitor_gap(&mut self, gap: u32) {
        if self
            .overlay()
            .is_some_and(|overlay| overlay.window_margin_size.is_some())
        {
            let mut base = self.profile_base();
            base.window_margin_size = gap;
            self.unsaved_base = Some(base);
        } else {
            self.config.window_margin_size = gap;
        }
    }

    /// The configuration of the file with the entry of each connected monitor under its key.
    pub(super) fn base(&self) -> AppConfig {
        let mut base = self.file_config.clone();
        base.adopt_monitor_names(&self.monitors);
        base
    }

    /// What the user has beneath the active profile: the file, or the session while a change waits
    /// for its save.
    pub(super) fn beneath(&self) -> AppConfig {
        self.unsaved_base.clone().unwrap_or_else(|| self.base())
    }

    /// Takes the names of the connected monitors and reads the entry of each one under its key.
    /// With an active profile, a waiting save is written first, because its values are under the
    /// earlier names. Returns whether the names changed.
    pub(in crate::wiring) fn set_monitors(
        &mut self,
        monitors: Vec<MonitorNames>,
        now: Instant,
    ) -> Result<bool, AppError> {
        if self.monitors == monitors {
            return Ok(false);
        }
        let saved = match self.profile {
            Some(_) => self.flush_scheduled_save(now, true),
            None => Ok(()),
        };
        // A change that did not reach the file stays in the session.
        let unsaved = saved.is_err().then(|| self.profile_base());
        self.monitors = monitors;
        if self.profile.is_some() {
            self.unsaved_base = unsaved.map(|mut base| {
                base.adopt_monitor_names(&self.monitors);
                base
            });
            self.config = self.layered(&self.beneath());
        } else {
            self.config.adopt_monitor_names(&self.monitors);
        }
        if saved.is_err() {
            self.retry_save(now);
        }
        saved.map(|()| true)
    }
}
