// SPDX-License-Identifier: GPL-3.0-or-later
//! Folder sync on the controller: export after a synced save, poll the other
//! machines' snapshots, merge the Shared keys, layout scripts and window sessions
//! entry by entry, apply, reload once, and record
//! what both sides changed for the user.
//!
//! What this machine recorded is one JSON file, `<state>/sync/base/snapshot.json`:
//! its files, the edits each entry includes and the generation seen of each
//! machine. A conflict is one file under `<state>/sync/conflicts/`.

use std::cell::Cell;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use tessera_config::sync::{
    apply_shared, decode_shared, encode_shared, is_synced_here, shared_keys,
};
use tessera_config::sync_state::{SyncSettings, SyncState};
use tessera_config::{AppConfig, RawValue, check_session};
use tessera_core::sync::folder::{MANIFEST_FILE, SyncFolder, SyncFolderError};
use tessera_core::sync::merge::{Clock, Conflict, Entries, include, includes, merge};
use tessera_core::sync::snapshot::{
    FORMAT, FileDigest, Manifest, SHARED_FILE, SnapshotError, cap_of, next_generation,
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
const LAYOUTS: &str = "layouts/";
const SESSIONS: &str = "sessions/";

mod error;
mod pane;
pub use error::SyncError;
use error::file_error;

type Files = BTreeMap<String, String>;
/// The edits the value of each Shared key and synced file includes.
type Edits = BTreeMap<String, Clock>;

/// What this machine recorded at its last export or import.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
struct Base {
    /// The generation seen of each machine, this one included.
    seen: Clock,
    /// The generation of the last snapshot of each machine that this one imported itself.
    /// `None` in a base written before this field.
    #[serde(default)]
    read: Option<Clock>,
    files: Files,
    /// Empty in a base written before this field.
    #[serde(default)]
    edits: Edits,
    /// The edits of the last snapshot exported and of the last one imported.
    #[serde(default)]
    exported: Edits,
    #[serde(default)]
    imported: Edits,
    /// The last generation this machine published before its version wrote edits: an entry
    /// without edits may hold an edit up to it.
    #[serde(default)]
    updated: Option<u64>,
}

impl Base {
    /// Records `files`: each entry that differs from the recorded one is an edit of
    /// `machine`. Returns the edited entries with the edits they included before. A key
    /// `config` pins is neither edited nor removed: it has no edits.
    fn commit(
        &mut self,
        machine: &str,
        files: Files,
        path: &Path,
        config: &AppConfig,
    ) -> Result<Edits, SyncError> {
        let generation = next_generation(self.seen.values().copied());
        let (before, now) = (entries(&self.files, path)?, entries(&files, path)?);
        let mut edited = Edits::new();
        for key in before.keys().chain(now.keys()) {
            if before.get(key) == now.get(key) || !is_followed(key, config) {
                continue;
            }
            let edits = self.edits.entry(key.clone()).or_default();
            edited.insert(key.clone(), edits.clone());
            edits.insert(machine.to_owned(), generation);
        }
        self.edits.retain(|key, _| is_followed(key, config));
        self.files = files;
        Ok(edited)
    }
}

/// Whether the entry `name` is a file of a synced folder, not a Shared key.
fn is_synced_file(name: &str) -> bool {
    [LAYOUTS, SESSIONS]
        .iter()
        .any(|folder| name.starts_with(folder))
}

/// Whether this machine exports and imports the entry `name`.
fn is_followed(name: &str, config: &AppConfig) -> bool {
    is_synced_file(name) || is_synced_here(name, config)
}

/// The Shared keys and the synced files of a snapshot in one map. No key holds a `/`.
fn entries(files: &Files, path: &Path) -> Result<BTreeMap<String, RawValue>, SyncError> {
    let mut entries = match files.get(SHARED_FILE) {
        Some(text) => decode_shared(text, path)?,
        None => BTreeMap::new(),
    };
    let synced = files.iter().filter(|(name, _)| is_synced_file(name));
    entries.extend(synced.map(|(name, text)| (name.clone(), RawValue::String(text.clone()))));
    Ok(entries)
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
    /// The edits `remote` includes; `None` in a record written before this field.
    #[serde(default)]
    edits: Option<Clock>,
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
    /// The file that is not a session in the last snapshot imported of each machine.
    invalid: BTreeMap<String, String>,
    last_error: Option<String>,
    /// The catalog id of `last_error` and the file it refused, for the preferences window.
    last_error_shown: Option<(tessera_i18n::Message, Option<String>)>,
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

/// Removes `file`; an absent one is removed already.
fn remove_file(file: &Path) -> Result<(), SyncError> {
    match std::fs::remove_file(file) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(file_error(file)(error)),
        _ => Ok(()),
    }
}

/// Gives the entries that differ their edits when the other machine wrote none, because
/// its version is older. A machine that read the edits of this one's value, or its last
/// snapshot when the value has none, changed the value after it; else nobody knows which
/// value is newer, and that is a conflict.
/// `clock` is what the snapshot includes: its base and its own generation.
fn infer_edits(
    local: &mut Entries<RawValue>,
    remote: &mut Entries<RawValue>,
    machine: &str,
    seen: &Clock,
    manifest: &Manifest,
    clock: &Clock,
) {
    let current = clock.get(machine) >= seen.get(machine);
    let keys: std::collections::BTreeSet<String> = local
        .values
        .keys()
        .chain(remote.values.keys())
        .cloned()
        .collect();
    for key in keys {
        if local.values.get(&key) == remote.values.get(&key) {
            continue;
        }
        let mine = local.edits.entry(key.clone()).or_default();
        let mut theirs = Clock::from([(manifest.machine.clone(), manifest.generation)]);
        if includes(clock, mine) && (current || !mine.is_empty()) {
            include(&mut theirs, mine);
        } else if local.values.contains_key(&key) || !mine.is_empty() {
            mine.entry(machine.to_owned())
                .or_insert_with(|| next_generation(seen.values().copied()));
        }
        remote.edits.insert(key, theirs);
    }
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

    /// What this machine recorded.
    fn recorded(&self) -> Base {
        let file: serde_json::Value =
            read_json(&self.state.base_dir().join(BASE_FILE)).unwrap_or_default();
        let older = file.get("edits").is_none();
        let mut base: Base = serde_json::from_value(file).unwrap_or_default();
        if older {
            base.updated = base.seen.get(&self.machine).copied();
        }
        base
    }

    /// What this machine recorded and the generation it published. A publish whose record
    /// was lost used its generation already.
    fn base(&self) -> Base {
        let mut base = self.recorded();
        let published = self
            .folder
            .as_ref()
            .and_then(|folder| folder.read(&self.machine, MANIFEST_FILE).ok()?)
            .and_then(|bytes| serde_json::from_slice::<Manifest>(&bytes).ok());
        if let Some(own) = published {
            include(
                &mut base.seen,
                &Clock::from([(self.machine.clone(), own.generation)]),
            );
        }
        base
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
    files: Files,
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
            self.sync_outcome(&result);
        }
        if self.sync.export_due.is_some_and(|due| due <= now) {
            self.sync.export_due = None;
            let result = self.sync_export().map(drop);
            self.sync_outcome(&result);
        }
        Ok(())
    }

    fn sync_outcome(&mut self, result: &Result<(), SyncError>) {
        let error = result.as_ref().err();
        self.sync.last_error_shown = error.map(|error| (error.message_id(), error.refused_file()));
        self.sync.last_error = error.map(|error| {
            tracing::warn!(%error, "folder sync step failed");
            error.to_string()
        });
    }

    /// Each folder whose files are synced: its prefix in a snapshot, and where it is on
    /// this machine when it has one.
    fn synced_folders(&self) -> [(&'static str, Option<PathBuf>); 2] {
        [
            (LAYOUTS, self.custom_layouts_directory()),
            (SESSIONS, self.sessions_dir().ok().map(Path::to_path_buf)),
        ]
    }

    /// Writes the synced file `name`, or removes it without a `text`. A machine without
    /// its folder keeps neither.
    fn put_synced_file(&self, name: &str, text: Option<&str>) -> Result<(), SyncError> {
        for (prefix, dir) in self.synced_folders() {
            if let (Some(stem), Some(dir)) = (name.strip_prefix(prefix), dir) {
                let file = dir.join(stem);
                return match text {
                    Some(text) => write_atomic(&file, text.as_bytes()),
                    None => remove_file(&file),
                };
            }
        }
        Ok(())
    }

    /// The Shared keys and synced files of this machine, as snapshot files.
    fn local_sync_files(&self) -> Result<Files, SyncError> {
        let keys = shared_keys(self.store.path(), &self.store.config)?;
        let mut files = BTreeMap::from([(SHARED_FILE.to_owned(), encode_shared(&keys)?)]);
        for (prefix, dir) in self.synced_folders() {
            let Some(Ok(entries)) = dir.map(std::fs::read_dir) else {
                continue;
            };
            for entry in entries.flatten() {
                let name = format!("{prefix}{}", entry.file_name().to_string_lossy());
                let Some(cap) = cap_of(&name) else { continue };
                // A file over its cap or not UTF-8 stays on this machine.
                if let Ok(text) = std::fs::read_to_string(entry.path())
                    && text.len() as u64 <= cap
                {
                    files.insert(name, text);
                }
            }
        }
        Ok(files)
    }

    /// Publishes this machine's files unless its last export or import holds the same
    /// edits. Returns whether a snapshot was written.
    fn sync_export(&mut self) -> Result<bool, SyncError> {
        let files = self.local_sync_files()?;
        let link = self.sync.link.as_ref().ok_or(SyncError::Off)?;
        let folder = link.folder.as_ref().ok_or(SyncError::Off)?;
        let mut base = link.base();
        base.commit(
            &link.machine,
            files.clone(),
            self.store.path(),
            &self.store.config,
        )?;
        if !base.seen.is_empty() && [&base.exported, &base.imported].contains(&&base.edits) {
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
            edits: Some(base.edits.clone()),
        };
        let bytes = files
            .iter()
            .map(|(path, text)| (path.clone(), text.clone().into_bytes()))
            .collect();
        let manifest = serde_json::to_vec_pretty(&manifest).unwrap_or_default();
        folder.publish(&bytes, &manifest)?;
        base.seen.insert(link.machine.clone(), generation);
        base.exported = base.edits.clone();
        link.save_base(&base)?;
        self.sync.last_export = Some(unix_now());
        Ok(true)
    }

    /// The newest complete snapshot this machine did not import, and a file over its limit when
    /// one was refused; counts the incomplete snapshots.
    fn sync_candidate(
        &mut self,
        base: &Base,
    ) -> Result<(Option<Candidate>, Option<SyncFolderError>), SyncError> {
        let link = self.sync.link.as_ref().ok_or(SyncError::Off)?;
        let folder = link.folder.as_ref().ok_or(SyncError::Off)?;
        let mut best: Option<Candidate> = None;
        let refused = Cell::new(None);
        for machine in folder.machines()? {
            if machine == link.machine {
                continue;
            }
            let read = |path: &str| match folder.read(&machine, path) {
                Err(error @ SyncFolderError::TooLarge { .. }) => {
                    refused.set(Some(error));
                    Ok(None)
                }
                answer => answer,
            };
            let manifest = read(MANIFEST_FILE)?
                .and_then(|bytes| serde_json::from_slice::<Manifest>(&bytes).ok())
                .filter(|manifest| manifest.machine == machine);
            // A snapshot without edits, read after a newer edit of a third machine, would be
            // a false conflict: what another machine read of it counts as read.
            let read_before = |manifest: &Manifest| match (&manifest.edits, &base.read) {
                (Some(_), Some(imported)) => imported.get(&machine) >= Some(&manifest.generation),
                _ => base.seen.get(&machine) >= Some(&manifest.generation),
            };
            if manifest.as_ref().is_some_and(read_before) {
                self.sync.incomplete.remove(&machine);
                continue;
            }
            let mut files = BTreeMap::new();
            let complete = manifest.filter(|manifest| {
                let verdict = manifest.verify(|path| {
                    let bytes = read(path).ok().flatten()?;
                    files.insert(path.to_owned(), String::from_utf8(bytes.clone()).ok()?);
                    Some(bytes)
                });
                if let Err(SnapshotError::TooLarge { path, cap, .. }) = &verdict {
                    refused.set(Some(SyncFolderError::TooLarge {
                        machine: machine.clone(),
                        path: path.clone(),
                        cap: *cap,
                    }));
                }
                verdict.is_ok()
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
        Ok((best, refused.into_inner()))
    }

    /// Imports the newest complete snapshot, merges, applies, reloads once,
    /// then exports when the merge left state the others do not have. A refused file
    /// stops only the snapshot that holds it.
    fn sync_poll(&mut self) -> Result<(), SyncError> {
        let base = self.sync.link.as_ref().ok_or(SyncError::Off)?.base();
        let (candidate, refused) = self.sync_candidate(&base)?;
        if let Some(candidate) = candidate {
            self.sync_import(base, candidate)?;
        }
        self.sync_export()?;
        if let Some(error) = refused {
            return Err(error.into());
        }
        match self.sync.invalid.first_key_value() {
            Some((machine, path)) => Err(SyncError::InvalidSession {
                machine: machine.clone(),
                path: path.clone(),
            }),
            None => Ok(()),
        }
    }

    fn sync_import(&mut self, mut base: Base, candidate: Candidate) -> Result<(), SyncError> {
        let path = self.store.path().to_path_buf();
        let link = self.sync.link.as_ref().ok_or(SyncError::Off)?;
        let manifest = &candidate.manifest;
        let mut clock = manifest.base.clone();
        clock.insert(manifest.machine.clone(), manifest.generation);
        let edited = base.commit(
            &link.machine,
            self.local_sync_files()?,
            &path,
            &self.store.config,
        )?;
        let mut local = Entries {
            values: entries(&base.files, &path)?,
            edits: std::mem::take(&mut base.edits),
        };
        let mut remote = Entries {
            values: entries(&candidate.files, &path)?,
            edits: manifest.edits.clone().unwrap_or_default(),
        };
        remote
            .values
            .retain(|name, _| is_followed(name, &self.store.config));
        remote
            .edits
            .retain(|name, _| is_followed(name, &self.store.config));
        let invalid: Vec<&String> = candidate
            .files
            .iter()
            .filter(|(name, text)| {
                name.starts_with(SESSIONS) && check_session(Path::new(name), text).is_err()
            })
            .map(|(name, _)| name)
            .collect();
        // Nothing to merge: a file that is no session, and every session when the other
        // machine has a version that does not sync them.
        let older = manifest.edits.is_none();
        let unsaid: Vec<String> = local
            .values
            .keys()
            .filter(|name| older && name.starts_with(SESSIONS))
            .chain(invalid.iter().copied())
            .cloned()
            .collect();
        for name in unsaid {
            match local.values.get(&name) {
                Some(value) => remote.values.insert(name.clone(), value.clone()),
                None => remote.values.remove(&name),
            };
            match local.edits.get(&name) {
                Some(edits) => remote.edits.insert(name, edits.clone()),
                None => remote.edits.remove(&name),
            };
        }
        match invalid.first() {
            Some(name) => self
                .sync
                .invalid
                .insert(manifest.machine.clone(), (*name).clone()),
            None => self.sync.invalid.remove(&manifest.machine),
        };
        if older {
            infer_edits(
                &mut local,
                &mut remote,
                &link.machine,
                &base.seen,
                manifest,
                &clock,
            );
        } else if let Some(updated) = base.updated
            && clock.get(&link.machine) < Some(&updated)
        {
            // The other machine did not read what this one published before its update, so
            // nobody knows which value is newer.
            for (key, value) in &local.values {
                if remote.values.get(key) != Some(value) {
                    local
                        .edits
                        .entry(key.clone())
                        .or_insert_with(|| Clock::from([(link.machine.clone(), updated)]));
                }
            }
        }
        // An edit to the newer value the other machine already has is no edit.
        for (key, before) in edited {
            let theirs = remote.edits.entry(key.clone()).or_default();
            if local.values.get(&key) == remote.values.get(&key) && includes(theirs, &before) {
                local.edits.insert(key, before);
            }
        }
        let merged = merge(&local, &remote);
        let changed = !merged.apply.is_empty();
        let (files, keys): (BTreeMap<_, _>, BTreeMap<_, _>) = merged
            .apply
            .into_iter()
            .partition(|(name, _)| is_synced_file(name));
        if !keys.is_empty() {
            let previous = self.store.config.clone();
            self.store.config = apply_shared(&path, &previous, &keys)?;
            self.store.save_or_restore(previous)?;
        }
        for (name, text) in &files {
            let text = match text {
                Some(RawValue::String(text)) => Some(text.as_str()),
                _ => None,
            };
            self.put_synced_file(name, text)?;
        }
        let link = self.sync.link.as_ref().ok_or(SyncError::Off)?;
        for Conflict {
            key,
            local,
            remote: theirs,
        } in merged.conflicts
        {
            let edits = Some(remote.edits.get(&key).cloned().unwrap_or_default());
            link.record(&ConflictRecord {
                key,
                local: local.as_ref().and_then(to_json::<RawValue>),
                remote: theirs.as_ref().and_then(to_json::<RawValue>),
                machine: manifest.machine.clone(),
                label: manifest.label.clone(),
                generation: manifest.generation,
                edits,
            })?;
        }
        for key in &merged.settled {
            remove_file(&link.conflict_file(key))?;
        }
        base.read
            .get_or_insert_with(|| base.seen.clone())
            .insert(manifest.machine.clone(), manifest.generation);
        include(&mut base.seen, &clock);
        // As this machine writes them, so its form of a value is not an edit.
        base.files = self.local_sync_files()?;
        base.edits = merged.edits;
        base.imported = remote.edits;
        for edits in [&mut base.edits, &mut base.imported] {
            edits.retain(|_, edits| !edits.is_empty());
        }
        link.save_base(&base)?;
        self.sync.last_import = Some(unix_now());
        if changed {
            self.reload_config()?;
        }
        Ok(())
    }

    /// Syncs through `folder` from now on: checked, saved, then synced at once. The answer
    /// says what was saved; a failed first sync is the last sync error, like a failed poll.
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
        self.sync.invalid.clear();
        match self.sync_now() {
            Err(SyncError::Off) => Err(SyncError::Off),
            _ => Ok(()),
        }
    }

    /// Turns sync off; the folder and the local base stay for a later turn on.
    pub(crate) fn disable_sync(&mut self) -> Result<(), SyncError> {
        let link = self.sync.link.as_mut().ok_or(SyncError::Off)?;
        link.settings.enabled = false;
        link.state.save_settings(&link.settings)?;
        link.connect();
        self.sync.export_due = None;
        self.sync.incomplete.clear();
        self.sync.invalid.clear();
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
        self.sync_outcome(&result);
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
        let files = self.local_sync_files()?;
        let link = self.sync.link.as_ref().ok_or(SyncError::Off)?;
        let mut base = link.base();
        base.commit(&link.machine, files, self.store.path(), &self.store.config)?;
        // The answer is an edit that includes the two values listed, so a machine that holds
        // another one keeps it and lists a conflict.
        let mut answer = record.edits.unwrap_or_else(|| base.seen.clone());
        if let Some(mine) = base.edits.get(&record.key) {
            include(&mut answer, mine);
        }
        answer.insert(
            link.machine.clone(),
            next_generation(base.seen.values().copied()),
        );
        base.edits.insert(record.key, answer);
        link.save_base(&base)?;
        std::fs::remove_file(&file).map_err(file_error(&file))?;
        if self.sync.active() {
            self.sync_export()?;
        }
        Ok(())
    }

    fn take_remote(&mut self, record: &ConflictRecord) -> Result<(), SyncError> {
        if is_synced_file(&record.key) {
            let text = record.remote.as_ref().and_then(serde_json::Value::as_str);
            self.put_synced_file(&record.key, text)?;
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
            "seen": link.map(|link| link.recorded().seen),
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
