// SPDX-License-Identifier: GPL-3.0-or-later
//! The session's configuration: the file it reads and writes, the
//! configuration in effect, and when the next write is due.

use super::startup::first_start;
use std::cell::Cell;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use tessera_config::persistence::{
    SaveRequest, SavedSession, SessionSave, is_lost, read_present_config_text, save_with,
};
use tessera_config::sync::apply_shared;
use tessera_config::{
    AppConfig, ConfigDiagnostic, ConfigError, ConfigOverrides, MalformedExtension, MonitorNames,
    RawValue, overlay_for_monitors,
};
use tessera_core::layout::LayoutId;
use tessera_core::profiles::ProfileName;
use tessera_core::rules::WindowRuleSet;
use tessera_i18n::Localizer;
use tessera_settings::{ProfileOverlay, RemovedFloatingRule};

use crate::{AppError, message_ids};

/// The configuration file and the configuration in effect.
///
/// It holds the file's
/// text, its configuration and the command-line overrides, so reading,
/// merging and writing the file are decided here. It knows no session state:
/// the session asks it to save and owns the clock that times a scheduled save.
pub(super) struct ConfigStore {
    pub(super) fault: Option<Box<fault::Fault>>,
    candidate: Option<String>,
    confirmed: Option<String>,
    checked: Option<Instant>,
    pub(super) stopped: bool,

    path: PathBuf,
    /// The configuration in effect: the file's, with the command-line
    /// overrides applied.
    pub(super) config: AppConfig,
    /// The configuration as the file held it when last read or written,
    /// before the overrides.
    file_config: AppConfig,
    /// The file's text when the session last read or wrote it; a save that
    /// finds other text merges its changes over the edit.
    file_text: Option<String>,
    /// When the remembered layouts changed since the last write, the instant
    /// their save is due (at most one write per [`SAVE_DELAY`]). While it is set, the
    /// session holds a change that the file lacks, also after a save that failed.
    pub(super) save_due: Option<Instant>,
    /// The settings of the user beneath the active profile, while they hold a change that the
    /// file lacks. The profile can cover that change, so [`Self::config`] alone does not tell it.
    unsaved_base: Option<AppConfig>,
    /// The command-line overrides. They govern the run and are applied again
    /// on reload, but never written.
    pub(super) overrides: ConfigOverrides,
    /// The malformed layout value was already logged for this reading of the
    /// file, so a stream of layout changes logs it once.
    malformed_reported: bool,
    pub(super) last_write_failure: Option<String>,
    pub(super) window_sizes_unsaved: bool,
    pub(super) file_warnings: Vec<ConfigDiagnostic>,
    pub(super) save_told: bool,
    successful_saves: Cell<u64>,
    /// Why the last change that the session keeps is not in the file, until a caller takes it.
    pub(super) unsaved: Option<AppError>,
    /// The change whose save failed last is in force; one that went back is not.
    failed_change_stays: bool,
    /// A save wrote a file that was missing or empty, until the session takes it
    /// ([`Self::take_brought_back`]).
    brought_back: bool,
    /// What the last save reported about its durability, until the session
    /// takes it ([`Self::take_unsynced`]): the file was replaced but the
    /// directory flush that follows failed.
    unsynced: Option<AppError>,
    /// Flushes the directory after the rename; the platform knows how.
    flush_directory: fn(&Path) -> std::io::Result<()>,
    /// Waits between two looks for a file that is away; a test puts the file back here.
    pause: Box<dyn Fn(Duration)>,
    /// One successful floating-rule removal, with its raw pre-removal document.
    floating_undo: Option<(RemovedFloatingRule, Option<String>)>,
    /// The active profile, layered between the file and the overrides. Its
    /// values govern the run but are never written.
    profile: Option<ProfileName>,
    /// The names of the connected monitors. The configuration in effect has the entry of each one
    /// under its key; the file gets it there with the next save.
    monitors: Vec<MonitorNames>,
}

/// The in-memory layout changes that must be restored if a save fails before replacement.
pub(super) struct LayoutCheckpoint {
    config: AppConfig,
    unsaved_base: Option<AppConfig>,
    save_due: Option<Instant>,
}

impl ConfigStore {
    pub(super) fn layout_checkpoint(&self) -> LayoutCheckpoint {
        LayoutCheckpoint {
            config: self.config.clone(),
            unsaved_base: self.unsaved_base.clone(),
            save_due: self.save_due,
        }
    }

    pub(super) fn save_layout_or_restore(
        &mut self,
        checkpoint: LayoutCheckpoint,
    ) -> Result<(), AppError> {
        let saved_before = self.successful_saves();
        let result = self.save_or_restore(checkpoint.config);
        if result.is_err() && self.successful_saves() == saved_before {
            self.unsaved_base = checkpoint.unsaved_base;
            self.save_due = checkpoint.save_due;
        }
        result
    }
}
pub(super) mod fault;
mod floating;
mod monitors;
pub(super) mod save_due;
impl ConfigStore {
    /// The line of the top-level setting `key`: it starts at the first column, unlike a namesake
    /// in a profile. `None` when no line, or more than one, can be it.
    pub(super) fn line_number(&self, key: &str) -> Option<usize> {
        let mut lines = self.file_text.as_deref()?.lines().enumerate();
        let mut own = lines.by_ref().filter(|(_, line)| {
            line.split_once(':')
                .is_some_and(|(name, _)| name.trim_end() == key)
        });
        let (at, _) = own.next()?;
        own.next().is_none().then_some(at + 1)
    }
    pub(super) fn disk_changed(&self) -> Result<bool, AppError> {
        read_present_config_text(&self.path, false, &self.pause)
            .map(|text| text != self.file_text)
            .map_err(|source| {
                AppError::config_error(&ConfigError::Read {
                    path: self.path.clone(),
                    source,
                })
            })
    }
    /// Reads the file at `path` and applies the
    /// overrides; returns the diagnostics the caller must render.
    pub(super) fn load(
        path: PathBuf,
        overrides: &ConfigOverrides,
    ) -> Result<(Self, Vec<ConfigDiagnostic>), AppError> {
        let (file_config, diagnostics, file_text, fault) =
            match fault::read(&path, overrides, false, &std::thread::sleep) {
                Ok((config, diagnostics, text)) => (config, diagnostics, text, None),
                Err(fault) => (Default::default(), Vec::new(), None, Some(fault)),
            };
        let file_present = file_text.is_some();
        let mut config = file_config.clone();
        if fault.is_none()
            && let Some(enabled) = first_start::fallback(&path, file_text.as_deref())
        {
            config.tiling_enabled = enabled;
        }
        config.apply_overrides(overrides);
        config.tiling_enabled &= fault.is_none();
        let store = Self {
            fault,
            candidate: None,
            confirmed: None,
            checked: None,
            stopped: false,
            path,
            config,
            file_config,
            file_text,
            save_due: None,
            unsaved_base: None,
            overrides: overrides.clone(),
            malformed_reported: false,
            last_write_failure: None,
            window_sizes_unsaved: false,
            save_told: false,
            file_warnings: if file_present {
                diagnostics.clone()
            } else {
                vec![]
            },
            successful_saves: Cell::new(0),
            unsaved: None,
            failed_change_stays: false,
            brought_back: false,
            unsynced: None,
            flush_directory: crate::platform::flush_directory,
            pause: Box::new(std::thread::sleep),
            floating_undo: None,
            profile: None,
            monitors: Vec::new(),
        };
        Ok((store, diagnostics))
    }

    /// Reads the file again, through the same resolver as [`Self::load`],
    /// and applies the overrides again. An unreadable or invalid file changes
    /// nothing and is the error.
    pub(super) fn reload(&mut self) -> Result<Vec<ConfigDiagnostic>, AppError> {
        let (file_config, diagnostics, file_text) = match self.confirmed.take() {
            Some(text) => fault::decode(&self.path, &self.overrides, Some(text)),
            None => fault::read(
                &self.path,
                &self.overrides,
                self.file_text.is_some(),
                &self.pause,
            ),
        }
        .map_err(|fault| {
            let error = fault.error.clone();
            if self.fault.is_some() {
                self.fault = Some(fault);
            }
            error
        })?;
        self.fault = None;
        self.candidate = None;
        self.file_config = file_config;
        self.config = self.layered(&self.base());
        if let Some(enabled) = first_start::fallback(&self.path, file_text.as_deref())
            && self.tiling_override().is_none()
        {
            self.config.tiling_enabled = enabled;
        }
        self.file_warnings = if file_text.is_some() {
            diagnostics.clone()
        } else {
            vec![]
        };
        self.file_text = file_text;
        self.malformed_reported = false;
        self.floating_undo = None;
        self.save_due = None;
        self.unsaved_base = None;
        Ok(diagnostics)
    }

    /// The active profile's overlay, read from the file as it is now; `None`
    /// when no profile is active or the file no longer declares it. It names each connected
    /// monitor by its key.
    pub(super) fn overlay(&self) -> Option<ProfileOverlay> {
        let name = self.profile.as_ref()?;
        let (profiles, _) = self.file_config.profiles();
        profiles
            .into_iter()
            .find(|profile| &profile.name == name)
            .map(|profile| overlay_for_monitors(profile.set, &self.monitors))
    }

    /// `base` with the active profile and then the overrides applied.
    fn layered(&self, base: &AppConfig) -> AppConfig {
        let mut config = match self.overlay() {
            Some(overlay) => base.with_profile(&overlay),
            None => base.clone(),
        };
        config.apply_overrides(&self.overrides);
        config.tiling_enabled &= self.fault.is_none();
        config
    }

    /// Names the list of profiles the file holds: an edit addresses one of its entries. A write
    /// of another setting leaves it as it is, so an open editor can still save.
    pub(super) fn profile_revision(&self) -> String {
        use std::hash::{DefaultHasher, Hash, Hasher};
        let mut hash = DefaultHasher::new();
        for entry in self.file_config.profile_entries() {
            entry.to_string().hash(&mut hash);
        }
        format!("{:016x}", hash.finish())
    }
    pub(super) fn profile_base(&self) -> AppConfig {
        self.overlay().map_or_else(
            || self.config.clone(),
            |overlay| self.config.without_profile(&overlay, &self.beneath()),
        )
    }
    /// The user's saved active layout belongs beneath the profile's own cycle.
    pub(super) fn profile_cycle_layout(&self) -> Option<LayoutId> {
        self.overlay()?.layouts?;
        self.config.layouts.first().copied()
    }

    /// The layout that the active profile gives to each monitor, by its key.
    pub(super) fn profile_layouts(&self) -> BTreeMap<String, LayoutId> {
        self.overlay()
            .map(|overlay| AppConfig::default().with_profile(&overlay).output_layouts())
            .unwrap_or_default()
    }
    /// The active profile.
    pub(super) fn profile(&self) -> Option<&ProfileName> {
        self.profile.as_ref()
    }

    /// Makes `profile` the active one and rebuilds the configuration in
    /// effect from the file, or from the session while a change waits for its save.
    pub(super) fn set_profile(&mut self, profile: Option<ProfileName>) {
        let base = match self.save_due {
            Some(_) => self.profile_base(),
            None => self.base(),
        };
        self.profile = profile;
        self.config = self.layered(&base);
        self.unsaved_base = (self.profile.is_some() && self.save_due.is_some()).then_some(base);
    }

    /// The settings the user saved: the file's, without the active profile and the overrides.
    pub(super) fn saved(&self) -> &AppConfig {
        &self.file_config
    }

    pub(super) fn tiling_override(&self) -> Option<bool> {
        self.overrides.tiling_enabled
    }

    /// Whether the file was gone or blank when the session last read it. A broken file is there:
    /// what the user corrects in it stands.
    pub(super) fn file_is_missing(&self) -> bool {
        self.fault.is_none() && is_lost(self.file_text.as_deref())
    }

    /// The text of the file now. One the session knew is waited for before it counts as removed.
    fn present_text(&self) -> std::io::Result<Option<String>> {
        read_present_config_text(&self.path, self.file_text.is_some(), &self.pause)
    }

    /// Whether somebody edited the file since the session read or wrote it. A file that is
    /// gone or blank is no edit: the next write brings it back whole.
    pub(super) fn edited_outside(&mut self) -> std::io::Result<bool> {
        let text = self.present_text()?;
        if is_lost(text.as_deref()) {
            self.file_text.clone_from(&text);
        }
        Ok(text != self.file_text)
    }

    /// Writes the Shared keys another machine changed into the file. The active profile and
    /// the overrides stay on top of them. A file that is no longer the one this session read
    /// is left as it is, with [`ConfigError::ChangedDuringSave`]. So is one that a scheduled save
    /// did not reach yet: the caller writes that save first, and tries again when it failed.
    pub(super) fn import_shared(
        &mut self,
        changes: &BTreeMap<String, Option<RawValue>>,
    ) -> Result<(), ConfigError> {
        if self.save_due.is_some() {
            return Err(ConfigError::ChangedDuringSave {
                path: self.path.clone(),
            });
        }
        // Import has no fresh document against which to retire an answer.
        let answer = first_start::remembered(&self.path);
        let document = apply_shared(&self.path, &self.file_config, changes)?;
        let lost = self.is_lost_now();
        let request = SaveRequest::new(self.file_text.as_deref(), &self.flush_directory);
        let (text, unsynced) = match save_with(&self.path, &document, &request) {
            Ok(text) => (text, None),
            Err(error) => match error.written_text().map(str::to_owned) {
                Some(text) => (text, Some(error)),
                None => return Err(error),
            },
        };
        self.adopt_saved(SavedSession {
            document,
            adopted: None,
            text,
            unsynced,
        });
        self.brought_back |= lost;
        self.config = self.layered(&self.base());
        // Sync rewrote the file without saving the local choice. Renew the
        // record so the next load does not treat that write as a manual edit.
        if let Some(enabled) = answer {
            if let Err(error) = first_start::remember(&self.path, enabled) {
                tracing::warn!(%error, "cannot renew first tiling decision");
            }
            if self.tiling_override().is_none() {
                self.config.tiling_enabled = enabled;
            }
        }
        Ok(())
    }

    /// The configuration file.
    pub(super) fn path(&self) -> &Path {
        &self.path
    }

    /// A Preferences inverse must not cover an edit waiting for reload.
    pub(super) fn changed_on_disk(&self) -> bool {
        match std::fs::read_to_string(&self.path) {
            Ok(text) => self.file_text.as_ref() != Some(&text),
            Err(e) => e.kind() != std::io::ErrorKind::NotFound || self.file_text.is_some(),
        }
    }

    /// How many writes succeeded so far.
    pub(super) fn successful_saves(&self) -> u64 {
        self.successful_saves.get()
    }

    /// Takes the warning produced by the last save when its directory flush
    /// failed, so the caller can report it after projecting the change.
    pub(super) fn take_unsynced(&mut self) -> Option<AppError> {
        self.unsynced.take()
    }

    /// Replaces the post-rename directory-flush callback (defaults to [`crate::platform::flush_directory`]).
    pub(super) fn set_directory_flush(&mut self, flush: fn(&Path) -> std::io::Result<()>) {
        self.flush_directory = flush;
    }

    /// When the scheduled save is due, if one is.
    pub(super) fn save_due(&self) -> Option<Instant> {
        self.save_due
    }

    /// The window rules in effect, normalized. `normalize` memoizes by the
    /// rule set's content, so only a change to a rule input builds them again;
    /// the observation asks on every tick.
    pub(super) fn rule_set(&self) -> Arc<WindowRuleSet> {
        self.config.rule_set().normalize()
    }

    /// Writes the configuration back atomically.
    ///
    /// The command-line overrides stay out of the file: a field still holding
    /// its overridden value is written as the file had it.
    ///
    /// A file edited by someone else since the session last read or wrote it
    /// (an editor, before any `SIGHUP`) is read again first, and the session's
    /// own changes are merged on top of it (`merge_config`), so the edit
    /// survives. An edited file that does not load is left as it is and the
    /// save is refused. Nothing changes unless the write succeeds.
    ///
    /// The merge and the write work from the one text that was read. If the
    /// file changes again before the rename, the save merges the new text and
    /// tries again ([`tessera_config::persistence::SAVE_ATTEMPTS`] times, with no pause:
    /// the retry is the re-read itself, and a pause here would stall the tick
    /// that calls it). The check runs as close to the rename as the filesystem
    /// API allows, but the window between that check and the `rename(2)` is
    /// not closed: a plain editor takes no lock, so an edit landing in that
    /// instant is overwritten.
    pub(super) fn save(&mut self) -> Result<(), AppError> {
        self.save_observing(|| {})
    }

    /// [`Self::save`], calling `before_write` after the file was read and
    /// merged and before it is written: the seam a test uses to edit the file
    /// at that exact point.
    fn save_observing(&mut self, before_write: impl FnMut()) -> Result<(), AppError> {
        self.save_from(None, before_write)
    }

    /// [`Self::save_observing`], with `floating_source` as the formatting
    /// source for a restored floating rule.
    fn save_from(
        &mut self,
        floating_source: Option<&str>,
        before_write: impl FnMut(),
    ) -> Result<(), AppError> {
        self.refuse_while_broken()?;
        // Another program may be replacing the file: a save now would put a new one in its place.
        // An error shows again in the save, which reports it.
        let _ = self.present_text();
        self.config.keep_entries_with_handle(&self.monitors);
        // The profile's values stay out of the file like the overrides do.
        let config = self.profile_base();
        let lost = self.is_lost_now();
        let saved = SessionSave {
            path: &self.path,
            config: &config,
            file_config: &self.file_config,
            file_text: self.file_text.as_deref(),
            overrides: &self.overrides,
            monitors: &self.monitors,
            floating_source,
            flush_directory: &self.flush_directory,
        }
        .save_observing(before_write)
        .map_err(|error| AppError::config_save(&error))?;
        self.adopt_saved(saved);
        if self.tiling_override().is_none() && first_start::remembered(&self.path).is_some() {
            first_start::answered(&self.path);
        }
        self.brought_back |= lost;
        Ok(())
    }

    /// Whether the file is missing or empty now.
    fn is_lost_now(&self) -> bool {
        match std::fs::read_to_string(&self.path) {
            Ok(text) => is_lost(Some(&text)),
            Err(error) => error.kind() == std::io::ErrorKind::NotFound,
        }
    }

    /// Whether a save wrote a file that was missing or empty, once.
    pub(super) fn take_brought_back(&mut self) -> bool {
        std::mem::take(&mut self.brought_back)
    }

    /// Records that the file now holds the text `saved` wrote.
    fn adopt_saved(&mut self, saved: SavedSession) {
        self.last_write_failure = None;
        self.save_told = false;
        self.window_sizes_unsaved = false;
        self.file_warnings = tessera_config::persistence::decode_config(&saved.text, &self.path)
            .map(|(_, d)| d)
            .unwrap_or_default();
        self.file_config = saved.document;
        if let Some(mut config) = saved.adopted {
            config.adopt_monitor_names(&self.monitors);
            // shortcut: a profiled value the session changed is lost when an
            // outside edit is merged in the same save; keep it if users hit it.
            self.config = match self.overlay() {
                Some(overlay) => {
                    let mut config = config.with_profile(&overlay);
                    config.apply_overrides(&self.overrides);
                    config
                }
                None => config,
            };
        }
        if let Some(error) = &saved.unsynced {
            self.unsynced = Some(AppError::config_error(error));
        }
        self.file_text = Some(saved.text);
        // Everything a scheduled save was waiting to write is in the file now.
        self.save_due = None;
        self.unsaved_base = None;
        self.successful_saves
            .set(self.successful_saves.get().wrapping_add(1));
    }

    /// Saves an edit of a list of rules, which the caller already applied to the configuration in
    /// memory. Such an edit names a rule by its position, so the retry of the window would do it
    /// twice if the session kept it. A failure before the file was replaced restores `previous`, so
    /// the session keeps what the file holds. A save whose directory flush
    /// after the replacement failed is a success with a warning: the file
    /// holds the change, so it stays.
    pub(super) fn save_or_restore(&mut self, previous: AppConfig) -> Result<(), AppError> {
        let saves_before = self.successful_saves();
        let saved = self.save();
        if saved.is_err() && self.successful_saves() == saves_before {
            self.config = previous;
            self.failed_change_stays = false;
        }
        saved
    }

    /// Applies a layout setter to the configuration in effect and reports
    /// whether the document changed. A malformed stored value cannot hold the
    /// layout: it is kept, logged (once until the file is read again) and
    /// counts as no change, so the save it would have scheduled is skipped.
    pub(super) fn layout_changed(
        &mut self,
        write: impl FnOnce(&mut AppConfig) -> Result<bool, MalformedExtension>,
        localizer: &Localizer,
    ) -> bool {
        match write(&mut self.config) {
            Ok(changed) => changed,
            Err(malformed) => {
                if !std::mem::replace(&mut self.malformed_reported, true) {
                    crate::runtime::hud_controller::report(
                        localizer,
                        &AppError::malformed_layout(&malformed),
                    );
                }
                false
            }
        }
    }

    /// Mutates the preferences in effect and validates them, without saving.
    ///
    /// The single path every preference change takes: `App::update_prefs`
    /// and the effects that toggle a saved preference both go through it.
    pub(super) fn edit_prefs<F>(&mut self, mutate: F) -> Result<(), AppError>
    where
        F: FnOnce(&mut tessera_settings::Preferences),
    {
        let mut prefs = self.config.preferences().unwrap_or_default();
        mutate(&mut prefs);
        prefs
            .validate()
            .map_err(|_| AppError::new(message_ids::PREFERENCES_CONFIG))?;
        self.config
            .set_preferences(&prefs)
            .map_err(|_| AppError::new(message_ids::PREFERENCES_CONFIG))
    }
}

#[cfg(test)]
mod tests;
