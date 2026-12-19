// SPDX-License-Identifier: GPL-3.0-or-later
//! Folder sync on the controller: export after a synced save, poll the other
//! machines' snapshots, merge them against the last common base, apply,
//! reload once, and record what both sides changed for the user.
//!
//! The base is one JSON file, `<state>/sync/base/snapshot.json`: the files
//! of the last snapshot exported or imported and the generation seen of each
//! machine. A conflict is one file under `<state>/sync/conflicts/`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use tessera_config::RawValue;
use tessera_config::sync::{apply_shared, decode_shared, encode_shared, shared_keys};
use tessera_config::sync_state::{SyncSettings, SyncState};
use tessera_core::sync::folder::{MANIFEST_FILE, SyncFolder};
use tessera_core::sync::merge::{Conflict, merge_maps};
use tessera_core::sync::snapshot::{
    FORMAT, FileDigest, Manifest, SHARED_FILE, cap_of, next_generation,
};

use super::App;
use super::session_component::{SessionComponent, SessionContext};
use crate::AppError;

/// How long an export waits after a save, so a burst of saves is one snapshot.
pub(super) const EXPORT_DEBOUNCE: Duration = Duration::from_secs(5);
/// How often the other machines' snapshots are read while sync is on.
pub(super) const POLL_INTERVAL: Duration = Duration::from_secs(60);
/// Polls that found a machine's snapshot incomplete before it shows as
/// waiting for its sync client.
const WAITING_AFTER: u32 = 3;
const BASE_FILE: &str = "snapshot.json";

mod error;
mod pane;
pub use error::SyncError;
use error::file_error;

/// The files of the last snapshot this machine exported or imported, and the
/// generation seen of each machine (this one included).
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
struct Base {
    seen: BTreeMap<String, u64>,
    files: BTreeMap<String, String>,
}

/// A key or file both machines changed differently; the local value stays.
#[derive(Clone, Debug, Deserialize, Serialize)]
struct ConflictRecord {
    key: String,
    local: Option<serde_json::Value>,
    remote: Option<serde_json::Value>,
    /// Id, label and generation of the snapshot the remote value came from.
    machine: String,
    label: String,
    generation: u64,
}

/// The state folder, the settings, this machine's id and, while sync is on,
/// the folder it publishes to.
pub(super) struct SyncLink {
    state: SyncState,
    settings: SyncSettings,
    machine: String,
    folders: crate::SyncFolderFactory,
    folder: Option<Box<dyn SyncFolder>>,
}

/// The follower: timers, counters and the link; off until a state folder opens.
#[derive(Default)]
pub(super) struct SyncFollower {
    link: Option<SyncLink>,
    export_due: Option<Instant>,
    /// `None` while on: the next tick polls (start, reload, sync now).
    next_poll: Option<Instant>,
    saves_seen: u64,
    incomplete: BTreeMap<String, u32>,
    last_error: Option<String>,
    /// The catalog id of `last_error`, for the preferences window.
    last_error_id: Option<tessera_i18n::Message>,
    /// Unix seconds of the last snapshot this machine published and imported, for display.
    last_export: Option<u64>,
    last_import: Option<u64>,
}

impl SyncFollower {
    fn active(&self) -> bool {
        self.link.as_ref().is_some_and(|link| link.folder.is_some())
    }
}

impl SessionComponent for SyncFollower {
    /// Schedules the export of a save the follower has not seen.
    fn tick(&mut self, ctx: &mut SessionContext<'_>) -> Result<(), AppError> {
        let saves = ctx.store.successful_saves();
        if saves != self.saves_seen {
            self.saves_seen = saves;
            self.export_due = Some(ctx.clock.now() + EXPORT_DEBOUNCE);
        }
        Ok(())
    }

    /// The other machines may have published since the file was last read.
    fn on_config_changed(&mut self, _ctx: &mut SessionContext<'_>) {
        self.next_poll = None;
    }
}

fn unix_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.as_secs())
}

fn escape(key: &str) -> String {
    key.replace('%', "%25").replace('/', "%2F")
}

fn read_json<T: for<'de> Deserialize<'de>>(file: &Path) -> Option<T> {
    serde_json::from_slice(&std::fs::read(file).ok()?).ok()
}

fn write_atomic(file: &Path, bytes: &[u8]) -> Result<(), SyncError> {
    use std::io::Write;
    let dir = file.parent().unwrap_or(Path::new("."));
    std::fs::create_dir_all(dir).map_err(file_error(dir))?;
    let mut temp = tempfile::NamedTempFile::new_in(dir).map_err(file_error(dir))?;
    temp.write_all(bytes).map_err(file_error(file))?;
    temp.as_file().sync_all().map_err(file_error(file))?;
    temp.persist(file)
        .map(drop)
        .map_err(|error| file_error(file)(error.error))
}

fn to_json<T: Serialize>(value: &T) -> Option<serde_json::Value> {
    serde_json::to_value(value).ok()
}

impl SyncLink {
    fn open(dir: &Path, folders: crate::SyncFolderFactory) -> Result<Self, SyncError> {
        let state = SyncState::open(dir)?;
        let settings = state.settings()?;
        let machine = state.machine_id(crate::platform::machine_id_bits)?;
        let mut link = Self {
            state,
            settings,
            machine,
            folders,
            folder: None,
        };
        link.connect();
        Ok(link)
    }

    fn connect(&mut self) {
        self.folder = match (&self.settings.folder, self.settings.enabled) {
            (Some(folder), true) => (self.folders)(folder, &self.machine),
            _ => None,
        };
    }

    fn base(&self) -> Base {
        read_json(&self.state.base_dir().join(BASE_FILE)).unwrap_or_default()
    }

    fn save_base(&self, base: &Base) -> Result<(), SyncError> {
        let bytes = serde_json::to_vec_pretty(base).unwrap_or_default();
        write_atomic(&self.state.base_dir().join(BASE_FILE), &bytes)
    }

    fn conflicts(&self) -> Vec<ConflictRecord> {
        let Ok(entries) = std::fs::read_dir(self.state.conflicts_dir()) else {
            return Vec::new();
        };
        let mut records: Vec<ConflictRecord> = entries
            .filter_map(|entry| read_json(&entry.ok()?.path()))
            .collect();
        records.sort_by(|a, b| a.key.cmp(&b.key));
        records
    }

    fn conflict_file(&self, key: &str) -> PathBuf {
        self.state
            .conflicts_dir()
            .join(format!("{}.json", escape(key)))
    }

    fn record(&self, record: &ConflictRecord) -> Result<(), SyncError> {
        let bytes = serde_json::to_vec_pretty(record).unwrap_or_default();
        write_atomic(&self.conflict_file(&record.key), &bytes)
    }
}

/// The complete snapshot to import: the newest unseen one, by generation then
/// machine id.
struct Candidate {
    manifest: Manifest,
    files: BTreeMap<String, String>,
}

impl App {
    /// Opens the sync state in `dir`; `None`, or a state that cannot be read,
    /// leaves sync off. A folder that is on is polled at the next tick.
    pub fn open_sync(&mut self, dir: Option<PathBuf>) {
        self.sync = SyncFollower {
            saves_seen: self.store.successful_saves(),
            ..SyncFollower::default()
        };
        let Some(dir) = dir else { return };
        match SyncLink::open(&dir, self.extensions.sync_folder.clone()) {
            Ok(link) => self.sync.link = Some(link),
            Err(error) => tracing::warn!(%error, "folder sync state not opened"),
        }
    }

    /// Whether the follower runs: sync is on and Pro allows it. Without Pro
    /// the folder, base and conflicts stay as they are.
    fn following_sync(&self) -> bool {
        self.sync.active()
            && self
                .require(crate::extensions::Feature::CONFIG_SYNC)
                .is_ok()
    }

    /// When sync next has work: at once after an unseen save, else the
    /// export or the poll due.
    pub(super) fn sync_deadline(&self) -> Option<Instant> {
        if !self.following_sync() {
            return None;
        }
        if self.store.successful_saves() != self.sync.saves_seen {
            return Some(self.clock.now());
        }
        let poll = self.sync.next_poll.unwrap_or_else(|| self.clock.now());
        Some(self.sync.export_due.map_or(poll, |due| due.min(poll)))
    }

    /// Runs what is due: schedules the export of a new save, polls, exports.
    pub(super) fn follow_sync(&mut self) -> Result<(), AppError> {
        if !self.following_sync() {
            return Ok(());
        }
        let now = self.clock.now();
        self.sync.tick(&mut SessionContext {
            clock: &*self.clock,
            store: &mut self.store,
            diagnostics: &mut self.diagnostics,
            commands: &mut Vec::new(),
        })?;
        if self.sync.next_poll.is_none_or(|poll| poll <= now) {
            let result = self.sync_poll();
            self.sync.next_poll = Some(self.clock.now() + POLL_INTERVAL);
            self.sync_outcome(result);
        }
        if self.sync.export_due.is_some_and(|due| due <= now) {
            self.sync.export_due = None;
            let result = self.sync_export().map(drop);
            self.sync_outcome(result);
        }
        Ok(())
    }

    fn sync_outcome(&mut self, result: Result<(), SyncError>) {
        self.sync.last_error_id = result.as_ref().err().map(SyncError::message_id);
        self.sync.last_error = result.err().map(|error| {
            tracing::warn!(%error, "folder sync step failed");
            error.to_string()
        });
    }

    /// The Shared keys and layout files of this machine, as snapshot files.
    fn local_sync_files(&self) -> Result<BTreeMap<String, String>, SyncError> {
        let keys = shared_keys(self.store.path(), &self.store.config)?;
        let mut files = BTreeMap::from([(SHARED_FILE.to_owned(), encode_shared(&keys)?)]);
        let Some(dir) = self.custom_layouts_directory() else {
            return Ok(files);
        };
        let Ok(entries) = std::fs::read_dir(&dir) else {
            return Ok(files);
        };
        for entry in entries.flatten() {
            let name = format!("layouts/{}", entry.file_name().to_string_lossy());
            let Some(cap) = cap_of(&name) else { continue };
            // A file over its cap or not UTF-8 stays on this machine.
            if let Ok(text) = std::fs::read_to_string(entry.path())
                && text.len() as u64 <= cap
            {
                files.insert(name, text);
            }
        }
        Ok(files)
    }

    /// Publishes this machine's files unless they are the base already.
    /// Returns whether a snapshot was written.
    fn sync_export(&mut self) -> Result<bool, SyncError> {
        let files = self.local_sync_files()?;
        let link = self.sync.link.as_ref().ok_or(SyncError::Off)?;
        let folder = link.folder.as_ref().ok_or(SyncError::Off)?;
        let mut base = link.base();
        if base.files == files {
            return Ok(false);
        }
        let generation = next_generation(base.seen.values().copied());
        let mut merged_from = base.seen.clone();
        merged_from.remove(&link.machine);
        let manifest = Manifest {
            format: FORMAT,
            machine: link.machine.clone(),
            label: link.settings.machine_label.clone(),
            generation,
            base: merged_from,
            written_at_unix: unix_now(),
            files: files
                .iter()
                .map(|(path, text)| (path.clone(), FileDigest::of(text.as_bytes())))
                .collect(),
        };
        let bytes = files
            .iter()
            .map(|(path, text)| (path.clone(), text.clone().into_bytes()))
            .collect();
        let manifest = serde_json::to_vec_pretty(&manifest).unwrap_or_default();
        folder.publish(&bytes, &manifest)?;
        base.seen.insert(link.machine.clone(), generation);
        base.files = files;
        link.save_base(&base)?;
        self.sync.last_export = Some(unix_now());
        Ok(true)
    }

    /// The newest complete snapshot no import has seen; counts the
    /// incomplete ones.
    fn sync_candidate(&mut self, base: &Base) -> Result<Option<Candidate>, SyncError> {
        let link = self.sync.link.as_ref().ok_or(SyncError::Off)?;
        let folder = link.folder.as_ref().ok_or(SyncError::Off)?;
        let mut best: Option<Candidate> = None;
        for machine in folder.machines()? {
            if machine == link.machine {
                continue;
            }
            let manifest = folder
                .read(&machine, MANIFEST_FILE)?
                .and_then(|bytes| serde_json::from_slice::<Manifest>(&bytes).ok())
                .filter(|manifest| manifest.machine == machine);
            if let Some(manifest) = &manifest
                && base.seen.get(&machine) >= Some(&manifest.generation)
            {
                self.sync.incomplete.remove(&machine);
                continue;
            }
            let mut files = BTreeMap::new();
            let complete = manifest.filter(|manifest| {
                manifest
                    .verify(|path| {
                        let bytes = folder.read(&machine, path).ok().flatten()?;
                        files.insert(path.to_owned(), String::from_utf8(bytes.clone()).ok()?);
                        Some(bytes)
                    })
                    .is_ok()
            });
            let Some(manifest) = complete else {
                *self.sync.incomplete.entry(machine).or_default() += 1;
                continue;
            };
            self.sync.incomplete.remove(&machine);
            let newer = best.as_ref().is_none_or(|best| {
                (manifest.generation, &manifest.machine)
                    > (best.manifest.generation, &best.manifest.machine)
            });
            if newer {
                best = Some(Candidate { manifest, files });
            }
        }
        Ok(best)
    }

    /// Imports the newest complete snapshot, merges, applies, reloads once,
    /// then exports when the merge left state the others do not have.
    fn sync_poll(&mut self) -> Result<(), SyncError> {
        let base = self.sync.link.as_ref().ok_or(SyncError::Off)?.base();
        if let Some(candidate) = self.sync_candidate(&base)? {
            self.sync_import(base, candidate)?;
        }
        self.sync_export().map(drop)
    }

    fn sync_import(&mut self, mut base: Base, candidate: Candidate) -> Result<(), SyncError> {
        let path = self.store.path().to_path_buf();
        let shared = |files: &BTreeMap<String, String>| match files.get(SHARED_FILE) {
            Some(text) => decode_shared(text, &path),
            None => Ok(BTreeMap::new()),
        };
        let layouts = |files: &BTreeMap<String, String>| -> BTreeMap<String, String> {
            files
                .iter()
                .filter(|(name, _)| name.starts_with("layouts/"))
                .map(|(name, text)| (name.clone(), text.clone()))
                .collect()
        };
        let local = self.local_sync_files()?;
        let keys = merge_maps(
            &shared(&base.files)?,
            &shared_keys(&path, &self.store.config)?,
            &shared(&candidate.files)?,
        );
        let files = merge_maps(
            &layouts(&base.files),
            &layouts(&local),
            &layouts(&candidate.files),
        );
        let manifest = &candidate.manifest;
        let changed = !keys.apply.is_empty() || !files.apply.is_empty();
        if !keys.apply.is_empty() {
            let previous = self.store.config.clone();
            self.store.config = apply_shared(&path, &previous, &keys.apply)?;
            self.store.save_or_restore(previous)?;
        }
        if let Some(dir) = self.custom_layouts_directory() {
            for (name, text) in &files.apply {
                let file = dir.join(name.trim_start_matches("layouts/"));
                match text {
                    Some(text) => write_atomic(&file, text.as_bytes())?,
                    None => match std::fs::remove_file(&file) {
                        Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
                            return Err(file_error(&file)(error));
                        }
                        _ => {}
                    },
                }
            }
        }
        let link = self.sync.link.as_ref().ok_or(SyncError::Off)?;
        let record = |key: String, local, remote| ConflictRecord {
            key,
            local,
            remote,
            machine: manifest.machine.clone(),
            label: manifest.label.clone(),
            generation: manifest.generation,
        };
        for Conflict { key, local, remote } in keys.conflicts {
            link.record(&record(
                key,
                local.as_ref().and_then(to_json::<RawValue>),
                remote.as_ref().and_then(to_json::<RawValue>),
            ))?;
        }
        for Conflict { key, local, remote } in files.conflicts {
            link.record(&record(key, local.map(Into::into), remote.map(Into::into)))?;
        }
        for (machine, generation) in manifest
            .base
            .iter()
            .chain([(&manifest.machine, &manifest.generation)])
        {
            let seen = base.seen.entry(machine.clone()).or_default();
            *seen = (*seen).max(*generation);
        }
        base.files = candidate.files;
        link.save_base(&base)?;
        self.sync.last_import = Some(unix_now());
        if changed {
            self.reload_config()?;
        }
        Ok(())
    }

    /// Syncs through `folder` from now on: checked, saved, then synced at once.
    pub(crate) fn set_sync_folder(&mut self, folder: &Path) -> Result<(), SyncError> {
        let config_dir = self.store.path().parent().map(Path::to_path_buf);
        let link = self.sync.link.as_mut().ok_or(SyncError::Off)?;
        let state_dir = link.state.base_dir();
        let state_dir = state_dir.parent().unwrap_or(&state_dir);
        let own: Vec<&Path> = config_dir
            .as_deref()
            .into_iter()
            .chain([state_dir])
            .collect();
        let folder = crate::platform::validate_sync_folder(folder, &own)?;
        link.settings.folder = Some(folder);
        link.settings.enabled = true;
        link.state.save_settings(&link.settings)?;
        link.connect();
        self.sync.incomplete.clear();
        self.sync_now()
    }

    /// Turns sync off; the folder and the local base stay for a later turn on.
    pub(crate) fn disable_sync(&mut self) -> Result<(), SyncError> {
        let link = self.sync.link.as_mut().ok_or(SyncError::Off)?;
        link.settings.enabled = false;
        link.state.save_settings(&link.settings)?;
        link.connect();
        self.sync.export_due = None;
        self.sync.incomplete.clear();
        Ok(())
    }

    /// Polls and exports now; the next poll is a full interval away.
    pub(crate) fn sync_now(&mut self) -> Result<(), SyncError> {
        if !self.sync.active() {
            return Err(SyncError::Off);
        }
        self.sync.saves_seen = self.store.successful_saves();
        self.sync.export_due = None;
        let result = self.sync_poll();
        self.sync.next_poll = Some(self.clock.now() + POLL_INTERVAL);
        self.sync.last_error = result.as_ref().err().map(ToString::to_string);
        self.sync.last_error_id = result.as_ref().err().map(SyncError::message_id);
        result
    }

    /// Settles the conflict on `key`: the other machine's value is applied
    /// when `take_remote`, then the record goes and the result is exported.
    pub(crate) fn resolve_sync_conflict(
        &mut self,
        key: &str,
        take_remote: bool,
    ) -> Result<(), SyncError> {
        let link = self.sync.link.as_ref().ok_or(SyncError::Off)?;
        let file = link.conflict_file(key);
        let record: ConflictRecord =
            read_json(&file).ok_or_else(|| SyncError::NoConflict(key.to_owned()))?;
        if take_remote {
            self.take_remote(&record)?;
        }
        std::fs::remove_file(&file).map_err(file_error(&file))?;
        if self.sync.active() {
            self.sync_export()?;
        }
        Ok(())
    }

    fn take_remote(&mut self, record: &ConflictRecord) -> Result<(), SyncError> {
        if let Some(name) = record.key.strip_prefix("layouts/") {
            let Some(dir) = self.custom_layouts_directory() else {
                return Ok(());
            };
            let file = dir.join(name);
            match record.remote.as_ref().and_then(serde_json::Value::as_str) {
                Some(text) => write_atomic(&file, text.as_bytes())?,
                None => match std::fs::remove_file(&file) {
                    Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
                        return Err(file_error(&file)(error));
                    }
                    _ => {}
                },
            }
        } else {
            let value = record
                .remote
                .clone()
                .and_then(|value| serde_json::from_value::<RawValue>(value).ok());
            let path = self.store.path().to_path_buf();
            let previous = self.store.config.clone();
            self.store.config = apply_shared(
                &path,
                &previous,
                &BTreeMap::from([(record.key.clone(), value)]),
            )?;
            self.store.save_or_restore(previous)?;
        }
        self.reload_config()?;
        Ok(())
    }

    /// What sync is doing, for `ReadSync`.
    pub fn sync_report(&self) -> serde_json::Value {
        let link = self.sync.link.as_ref();
        let waiting: Vec<&String> = self
            .sync
            .incomplete
            .iter()
            .filter(|(_, polls)| **polls >= WAITING_AFTER)
            .map(|(machine, _)| machine)
            .collect();
        serde_json::json!({
            "enabled": self.sync.active(),
            "folder": link.and_then(|link| link.settings.folder.as_ref()),
            "label": link.map(|link| link.settings.machine_label.as_str()),
            "machine": link.map(|link| link.machine.as_str()),
            "seen": link.map(|link| link.base().seen),
            "incomplete": self.sync.incomplete,
            "waiting": waiting,
            "conflicts": link.map(SyncLink::conflicts).unwrap_or_default().iter().filter_map(to_json).collect::<Vec<_>>(),
            "last_error": self.sync.last_error,
            "last_export": self.sync.last_export,
            "last_import": self.sync.last_import,
        })
    }
}

#[cfg(test)]
mod tests {
    use tessera_app_test_support::assert_eq;

    use super::super::session_component::{FakeSessionContext, SessionComponent};
    use super::*;

    #[test]
    fn a_save_the_follower_has_not_seen_schedules_an_export() {
        let mut fake = FakeSessionContext::new();
        let mut follower = SyncFollower::default();
        follower.tick(&mut fake.context()).unwrap();
        assert_eq!(follower.export_due, None);

        fake.store.save().expect("save");
        let before = Instant::now();
        follower.tick(&mut fake.context()).unwrap();

        assert_eq!(follower.saves_seen, 1);
        assert!(
            follower
                .export_due
                .is_some_and(|due| due >= before + EXPORT_DEBOUNCE)
        );
        let due = follower.export_due;
        follower.tick(&mut fake.context()).unwrap();
        assert_eq!(follower.export_due, due);
    }
}
