// SPDX-License-Identifier: GPL-3.0-or-later
//! The session's configuration: the file it reads and writes, the
//! configuration in effect, and when the next write is due.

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
    /// their save is due (at most one write per [`SAVE_DELAY`]).
    save_due: Option<Instant>,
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

pub(super) mod fault;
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
        self.config = self.layered();
        self.file_warnings = if file_text.is_some() {
            diagnostics.clone()
        } else {
            vec![]
        };
        self.file_text = file_text;
        self.malformed_reported = false;
        self.floating_undo = None;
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

    /// The configuration of the file with the entry of each connected monitor under its key.
    fn base(&self) -> AppConfig {
        let mut base = self.file_config.clone();
        base.adopt_monitor_names(&self.monitors);
        base
    }

    /// The file with the active profile and then the overrides applied.
    fn layered(&self) -> AppConfig {
        let mut config = self.base();
        if let Some(overlay) = self.overlay() {
            config = config.with_profile(&overlay);
        }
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
            |overlay| self.config.without_profile(&overlay, &self.base()),
        )
    }
    /// The layout that the active profile still gives to each monitor, by its key: the user has
    /// chosen no other one since the last switch.
    pub(super) fn profile_layouts(&self) -> Vec<(String, LayoutId)> {
        let Some(overlay) = self.overlay() else {
            return Vec::new();
        };
        let profiled = self.base().with_profile(&overlay).output_layout_entries();
        let current = self.config.output_layout_entries();
        profiled
            .into_iter()
            .filter(|(key, entry)| {
                overlay.output_layouts.contains_key(key) && current.get(key) == Some(entry)
            })
            .map(|(key, entry)| (key, entry.layout))
            .collect()
    }
    /// The active profile.
    pub(super) fn profile(&self) -> Option<&ProfileName> {
        self.profile.as_ref()
    }

    /// Makes `profile` the active one and rebuilds the configuration in
    /// effect from the file. Unsaved changes are lost, so the caller writes a
    /// scheduled save first.
    pub(super) fn set_profile(&mut self, profile: Option<ProfileName>) {
        self.profile = profile;
        self.config = self.layered();
    }

    /// Takes the names of the connected monitors and reads the entry of each one under its key.
    /// With an active profile, a waiting save is written first, because its values are under the
    /// earlier names. Returns whether the names changed.
    pub(super) fn set_monitors(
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
        self.monitors = monitors;
        if self.profile.is_some() {
            self.config = self.layered();
        } else {
            self.config.adopt_monitor_names(&self.monitors);
        }
        saved.map(|()| true)
    }

    /// The settings the user saved: the file's, without the active profile and the overrides.
    pub(super) fn saved(&self) -> &AppConfig {
        &self.file_config
    }

    pub(super) fn tiling_override(&self) -> Option<bool> {
        self.overrides.tiling_enabled
    }

    /// Whether the file was gone or blank when the session last read it.
    pub(super) fn file_is_missing(&self) -> bool {
        is_lost(self.file_text.as_deref())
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
    /// is left as it is, with [`ConfigError::ChangedDuringSave`]. Unsaved changes are lost, so
    /// the caller writes a scheduled save first.
    pub(super) fn import_shared(
        &mut self,
        changes: &BTreeMap<String, Option<RawValue>>,
    ) -> Result<(), ConfigError> {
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
        self.config = self.layered();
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
        self.successful_saves
            .set(self.successful_saves.get().wrapping_add(1));
    }

    /// Saves a change the caller already applied to the configuration in
    /// memory. A failure before the file was replaced restores `previous`, so
    /// the session keeps what the file holds. A save whose directory flush
    /// after the replacement failed is a success with a warning: the file
    /// holds the change, so it stays.
    pub(super) fn save_or_restore(&mut self, previous: AppConfig) -> Result<(), AppError> {
        let saves_before = self.successful_saves();
        let saved = self.save();
        if saved.is_err() && self.successful_saves() == saves_before {
            self.config = previous;
        }
        saved
    }

    /// Removes and saves one rule, retaining its template and syntax only after
    /// a successful write. A failed removal leaves the previous undo intact.
    pub(super) fn remove_floating_rule(&mut self, index: usize) -> Result<bool, AppError> {
        let previous = self.config.clone();
        let Some(removed) = self.config.remove_floating_rule(index) else {
            return Ok(false);
        };
        let source = self.file_text.clone();
        self.save_or_restore(previous)?;
        self.floating_undo = Some((removed, source));
        Ok(true)
    }

    /// Uses the saved removal rather than the UI's typed-only row. The source
    /// supplies formatting, never values that could overwrite a later edit.
    pub(super) fn restore_floating_rule(
        &mut self,
        removed: RemovedFloatingRule,
    ) -> Result<(), AppError> {
        let previous = self.config.clone();
        let undo = self.floating_undo.take();
        let matching = undo
            .as_ref()
            .filter(|(saved, _)| saved.index == removed.index && saved.bundle == removed.bundle);
        let (removed, source) = matching.map_or((removed, None), |(saved, source)| {
            (saved.clone(), source.as_deref())
        });
        self.config.restore_floating_rule(removed);
        let result = self.save_from(source, || {});
        if result.is_err() {
            self.config = previous;
            self.floating_undo = undo;
        }
        result
    }

    /// Schedules a save after `tessera_core::commands::REMEMBERED_LAYOUT_SAVE_DELAY`
    /// from `now`, unless one is already scheduled: later changes join it.
    pub(super) fn schedule_save(&mut self, now: Instant) {
        if self.fault.is_some() {
            return;
        }
        self.save_due
            .get_or_insert(now + tessera_core::commands::REMEMBERED_LAYOUT_SAVE_DELAY);
    }

    /// The session reports a failed save without rolling back the visible layout.
    pub(super) fn flush_scheduled_save(
        &mut self,
        now: Instant,
        force: bool,
    ) -> Result<(), AppError> {
        if self.save_due.is_none_or(|due| !force && due > now) {
            return Ok(());
        }
        self.save_due = None;
        self.save()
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
    /// The single path every preference change takes: [`Self::update_prefs`]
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

    /// Mutates preferences, validates, and persists them, rolling back the
    /// in-memory configuration if the write fails before the file is replaced.
    pub(super) fn update_prefs<F>(&mut self, mutate: F) -> Result<(), AppError>
    where
        F: FnOnce(&mut tessera_settings::Preferences),
    {
        let original_config = self.config.clone();
        self.edit_prefs(mutate)?;
        self.save_or_restore(original_config)
    }
}

#[cfg(test)]
mod tests;
