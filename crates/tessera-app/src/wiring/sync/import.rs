// SPDX-License-Identifier: GPL-3.0-or-later
//! Snapshot selection, validation and application.
use super::super::config_store::ConfigStore;
use super::*;
use tessera_core::sync::folder::file_name;
use tessera_core::text::{WINDOW_LABEL_MAX_CHARS, sanitize_text};

/// The complete snapshot to import: the newest unseen one, by generation then
/// machine id.
struct Candidate {
    manifest: Manifest,
    files: Files,
    /// The files of the manifest that the folder has no place for.
    absent: Vec<String>,
}

impl App {
    /// The newest complete snapshot this machine did not import, and why another one was
    /// refused; counts the incomplete snapshots.
    fn sync_candidate(
        &mut self,
        base: &Base,
    ) -> Result<(Option<Candidate>, Option<SyncError>), SyncError> {
        let link = self.sync.link.as_ref().ok_or(SyncError::Off)?;
        let folder = link.folder.as_ref().ok_or(SyncError::Off)?;
        let mut best: Option<Candidate> = None;
        let refused = Cell::new(None);
        let machines = folder.machines()?;
        self.sync.computers.clear();
        self.sync.incomplete.retain(|id, _| machines.contains(id));
        self.sync.invalid.retain(|id, _| machines.contains(id));
        for machine in machines {
            if machine == link.machine {
                continue;
            }
            let invalid = |path: &str| SyncError::InvalidSnapshot {
                machine: machine.clone(),
                path: path.to_owned(),
            };
            // What cannot be read stops only the snapshot that holds it.
            let read = |path: &str| {
                folder.read(&machine, path).unwrap_or_else(|error| {
                    refused.set(Some(match error {
                        SyncFolderError::Io { .. } => invalid(path),
                        error => error.into(),
                    }));
                    None
                })
            };
            let manifest = read(MANIFEST_FILE)
                .and_then(|bytes| serde_json::from_slice::<Manifest>(&bytes).ok())
                .filter(|manifest| manifest.machine == machine)
                .map(|manifest| Manifest {
                    label: shown_label(&manifest),
                    ..manifest
                });
            if let Some(meta) = &manifest {
                let computer = SyncComputer {
                    machine: machine.clone(),
                    label: meta.label.clone(),
                    system: meta
                        .system
                        .clone()
                        .filter(|name| matches!(name.as_str(), "macOS" | "Linux" | "Windows")),
                    format: meta.format,
                    written_at_unix: meta.written_at_unix,
                    imported_at: base.computers.get(&machine).and_then(|c| c.imported_at),
                };
                self.sync.computers.insert(machine.clone(), computer);
                if meta.format != FORMAT {
                    self.sync.incomplete.remove(&machine);
                    self.sync.invalid.remove(&machine);
                    continue;
                }
                let is_refused = |name: &&String| cap_of(name).is_some() && !folder.has_place(name);
                if let Some(name) = meta.files.keys().find(is_refused) {
                    let invalid = self.sync.invalid.entry(machine.clone());
                    invalid.or_insert_with(|| name.clone());
                }
                if base.read.as_ref().unwrap_or(&base.seen).get(&machine) >= Some(&meta.generation)
                {
                    self.sync.incomplete.remove(&machine);
                    continue;
                }
            }
            let mut files = BTreeMap::new();
            let mut absent = Vec::new();
            let complete = manifest.filter(|manifest| {
                let verdict = manifest.verify(
                    |path| {
                        let bytes = read(path)?;
                        files.insert(path.to_owned(), String::from_utf8(bytes.clone()).ok()?);
                        Some(bytes)
                    },
                    |path| folder.has_place(path),
                    |path, other| {
                        folder
                            .is_one_place(&machine, path, other)
                            .unwrap_or_default()
                    },
                );
                match &verdict {
                    Err(SnapshotError::TooLarge { path, cap, .. }) => {
                        let error = SyncFolderError::TooLarge {
                            machine: machine.clone(),
                            path: path.clone(),
                            cap: *cap,
                        };
                        refused.set(Some(error.into()));
                    }
                    Err(SnapshotError::GenerationOutOfRange) => {
                        refused.set(Some(invalid(MANIFEST_FILE)));
                    }
                    _ => {}
                }
                verdict.map(|names| absent = names).is_ok()
            });
            let Some(manifest) = complete else {
                *self.sync.incomplete.entry(machine).or_default() += 1;
                continue;
            };
            self.sync.incomplete.remove(&machine);
            if !is_applicable(&files, &self.store) {
                refused.set(Some(invalid(SHARED_FILE)));
                continue;
            }
            let newer = best.as_ref().is_none_or(|best| {
                (manifest.generation, &manifest.machine)
                    > (best.manifest.generation, &best.manifest.machine)
            });
            if newer {
                best = Some(Candidate {
                    manifest,
                    files,
                    absent,
                });
            }
        }
        Ok((best, refused.into_inner()))
    }

    /// Brings back what was lost here, imports the newest complete snapshot, merges, applies,
    /// reloads once, then exports when the merge left state the others do not have. A refused
    /// file stops only the snapshot that holds it, and a file unread here only itself.
    pub(super) fn sync_poll(&mut self) -> Result<(), SyncError> {
        self.restore_lost()?;
        let link = self.sync.link.as_mut().ok_or(SyncError::Off)?;
        link.leave_shared_id()?;
        let base = link.base()?.base;
        let (candidate, refused) = self.sync_candidate(&base)?;
        if let Some(candidate) = candidate {
            let link = self.sync.link.as_mut().ok_or(SyncError::Off)?;
            link.leave_id_shared_by(&candidate.manifest)?;
            let records = link.base()?;
            self.sync_import(records, candidate)?;
        }
        let refused_here = self.sync_export()?;
        if let Some(error) = refused.or(refused_here) {
            return Err(error);
        }
        let link = self.sync.link.as_ref().ok_or(SyncError::Off)?;
        match self.sync.invalid.first_key_value() {
            Some((machine, path)) if !link.has_place(path) => {
                Err(SyncError::NameRefused(file_name(machine, path).into()))
            }
            // Session names have no capital letters, so only a script can lack a place.
            Some((machine, path)) if !path.starts_with(SESSIONS) => {
                Err(SyncError::NameTaken(file_name(machine, path).into()))
            }
            Some((machine, path)) => Err(SyncError::InvalidSession {
                machine: machine.clone(),
                path: path.clone(),
            }),
            None => Ok(()),
        }
    }

    /// Reads the configuration file again when an editor changed it, so the merge sees that
    /// edit as one of this machine. Returns whether it did.
    pub(super) fn take_outside_edit(&mut self) -> Result<bool, SyncError> {
        self.flush_scheduled_save(true);
        let path = self.store.path().to_path_buf();
        let edited = self.store.edited_outside().map_err(file_error(&path))?;
        if edited {
            self.reload_config()?;
        }
        Ok(edited)
    }

    fn sync_import(&mut self, records: Records, candidate: Candidate) -> Result<(), SyncError> {
        let Records {
            mut base,
            conflicts,
        } = records;
        self.store.refuse_while_broken()?;
        self.take_outside_edit()?;
        let path = self.store.path().to_path_buf();
        let link = self.sync.link.as_ref().ok_or(SyncError::Off)?;
        let manifest = &candidate.manifest;
        let mut clock = manifest.base.clone();
        clock.insert(manifest.machine.clone(), manifest.generation);
        let here = self.local_sync_files(&base)?;
        let recorded = entries(&base.files, &path)?;
        let edited = base.commit(&link.machine, &here, &path, self.store.saved())?;
        let mut local = Entries {
            values: entries(&base.files, &path)?,
            edits: std::mem::take(&mut base.edits),
        };
        let mut remote = Entries {
            values: entries(&candidate.files, &path)?,
            edits: manifest.edits.clone().unwrap_or_default(),
        };
        let is_read = |name: &str| is_followed(name, self.store.saved()) && link.has_place(name);
        remote.values.retain(|name, _| is_read(name));
        remote.edits.retain(|name, _| is_read(name));
        let invalid: Vec<&String> = candidate
            .files
            .iter()
            .filter(|(name, text)| {
                name.starts_with(SESSIONS) && check_session(Path::new(name), text).is_err()
            })
            .map(|(name, _)| name)
            .collect();
        // Neither is removed there: this machine did not read it.
        let not_read: Vec<&String> = invalid.into_iter().chain(&candidate.absent).collect();
        for name in &not_read {
            remote.values.remove(*name);
            remote.edits.remove(*name);
        }
        match not_read.first() {
            Some(name) => self
                .sync
                .invalid
                .insert(manifest.machine.clone(), (*name).clone()),
            None => self.sync.invalid.remove(&manifest.machine),
        };
        let common = manifest.base.contains_key(&link.machine)
            && base
                .read
                .as_ref()
                .unwrap_or(&base.seen)
                .contains_key(&manifest.machine);
        let defaults = (!common)
            .then(|| shared_keys(&path, &AppConfig::default()))
            .transpose()?;
        // A machine that did not read what the other one held at its update cannot know which
        // of two values is newer.
        let met =
            manifest.base.contains_key(&link.machine) || base.seen.contains_key(&manifest.machine);
        let now = next_generation(base.seen.values().copied());
        let here_then = Side {
            machine: (&link.machine, now),
            before_update: &base.before_update,
            seen: &base.seen,
        };
        let there_then = Side {
            machine: (&manifest.machine, manifest.generation),
            before_update: &manifest.before_update,
            seen: &clock,
        };
        let (mine, for_remote) = edits_before_update(
            (&local, &here_then),
            (&remote, &there_then),
            met,
            defaults.as_ref(),
        );
        let (mut theirs, for_local) = edits_before_update(
            (&remote, &there_then),
            (&local, &here_then),
            met,
            defaults.as_ref(),
        );
        // The value that an edit here replaced is no edit there.
        theirs.retain(|name, _| {
            !edited.contains_key(name) || recorded.get(name) != remote.values.get(name)
        });
        for (side, edits) in [
            (&mut local, mine.into_iter().chain(for_local)),
            (&mut remote, theirs.into_iter().chain(for_remote)),
        ] {
            for (name, clock) in edits {
                side.edits.entry(name).or_insert(clock);
            }
        }
        // The other machine has an open conflict on it, so the value here is one of the two that
        // the user has to choose from.
        for name in &manifest.open {
            // Gone or older there, but maybe not by the user: an edit here keeps the text, and
            // both ask.
            if let Some(theirs) = remote.edits.get(name)
                && is_synced_file(name)
                && (!remote.values.contains_key(name) || manifest.unsure.contains(name))
                && local.values.contains_key(name)
                && local.values.get(name) != remote.values.get(name)
            {
                let mine = local.edits.entry(name.clone()).or_default();
                if !includes(mine, theirs) {
                    mine.insert(link.machine.clone(), now);
                }
                continue;
            }
            if remote.edits.contains_key(name) && local.values.get(name) != remote.values.get(name)
            {
                local
                    .edits
                    .entry(name.clone())
                    .or_insert_with(|| Clock::from([(link.machine.clone(), now)]));
            }
        }
        // An edit to the newer value the other machine already has is no edit.
        for (key, before) in edited {
            let theirs = remote.edits.entry(key.clone()).or_default();
            if local.values.get(&key) == remote.values.get(&key)
                && !theirs.is_empty()
                && includes(theirs, &before)
            {
                local.edits.insert(key, before);
            }
        }
        let mut merged = merge_with_defaults(&local, &remote, defaults.as_ref(), |name| {
            here.unread(name).is_some()
        });
        let changed = !merged.apply.is_empty();
        let (files, keys): (BTreeMap<_, _>, BTreeMap<_, _>) = merged
            .apply
            .into_iter()
            .partition(|(name, _)| is_synced_file(name));
        if !keys.is_empty() {
            self.store.import_shared(&keys)?;
            base.monitor_settings
                .retain(|key, _| !keys.contains_key(key));
            // As this machine writes them, so its form of a value is not an edit.
            base.files
                .insert(SHARED_FILE.to_owned(), self.shared_text(&base)?);
        }
        // A rename that changes only the case of a name is a removal and a new file: the new one
        // has no place before the old one is gone.
        let (new, removed): (BTreeMap<_, _>, BTreeMap<_, _>) = files
            .into_iter()
            .partition(|(_, text)| matches!(text, Some(RawValue::String(_))));
        // Saved since `here` was read: the file stays, and the next poll reads both again.
        let mut saved_since = BTreeSet::new();
        for name in removed.keys() {
            if !self.is_as_read(name, &here) {
                saved_since.insert(name.clone());
                continue;
            }
            self.put_synced_file(name, None, &here)?;
            base.files.remove(name);
            base.displaced.remove(name);
        }
        for (name, text) in new {
            if !self.is_as_read(&name, &here) {
                saved_since.insert(name);
                continue;
            }
            if let Some(RawValue::String(text)) = text {
                self.keep_file(&mut base, name, text, &here)?;
            }
        }
        let link = self.sync.link.as_ref().ok_or(SyncError::Off)?;
        for Conflict {
            key,
            local,
            remote: theirs,
        } in merged.conflicts
        {
            let mut edits = remote.edits.get(&key).cloned().unwrap_or_default();
            let theirs = to_json(&theirs);
            let mut local = local.as_ref().and_then(to_json::<RawValue>);
            if let Some(before) = conflicts.iter().find(|record| record.key == key) {
                // The answer to this value is one to every computer that holds it.
                if before.remote == theirs
                    && let Some(previous) = &before.edits
                {
                    include(&mut edits, previous);
                }
                // A plain answer replaces only the value that the conflict began with.
                local.clone_from(&before.local);
            }
            link.record(&ConflictRecord {
                key,
                local,
                remote: theirs,
                machine: manifest.machine.clone(),
                label: manifest.label.clone(),
                generation: manifest.generation,
                edits: Some(edits),
            })?;
        }
        for name in &saved_since {
            match local.edits.remove(name) {
                Some(before) => merged.edits.insert(name.clone(), before),
                None => merged.edits.remove(name),
            };
        }
        let settled = merged.settled.iter();
        for key in settled.filter(|key| !saved_since.contains(*key)) {
            link.forget_conflict(key)?;
            base.unsure.remove(key);
        }
        if let Some(computer) = self.sync.computers.get_mut(&manifest.machine) {
            computer.imported_at = Some(unix_now());
            base.computers
                .insert(manifest.machine.clone(), computer.clone());
        }
        let read = base.read.get_or_insert_with(|| base.seen.clone());
        if saved_since.is_empty() {
            read.insert(manifest.machine.clone(), manifest.generation);
        }
        include(&mut base.seen, &clock);
        include(&mut base.before_update, &manifest.before_update);
        base.include_snapshots(&link.machine, manifest);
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
}

/// What one of the two machines of an import had read.
struct Side<'a> {
    /// Its id and the generation of an edit it makes now.
    machine: (&'a str, u64),
    before_update: &'a Clock,
    seen: &'a Clock,
}

/// The entries of the first machine without edits that hold something else than the second
/// one: each counts as an edit of what the first machine held at its update and the second one
/// did not read. `met` is whether one of them had read the other.
///
/// An entry the first machine lacks was removed there or never read: when it had read what the
/// second one holds, that value counts as an edit too (the second result), so the user decides.
fn edits_before_update(
    (side, own): (&Entries<RawValue>, &Side),
    (other, theirs): (&Entries<RawValue>, &Side),
    met: bool,
    defaults: Option<&BTreeMap<String, RawValue>>,
) -> (Edits, Edits) {
    let (mut edits, mut kept) = (Edits::new(), Edits::new());
    let mut unread = own.before_update.clone();
    unread.retain(|machine, generation| theirs.seen.get(machine) < Some(generation));
    if unread.is_empty() {
        return (edits, kept);
    }
    let none = Clock::new();
    let names: BTreeSet<&String> = side.values.keys().chain(other.values.keys()).collect();
    for name in names {
        let value = side.values.get(name);
        let held = other.edits.get(name).unwrap_or(&none);
        if side.edits.contains_key(name) || value == other.values.get(name) {
            continue;
        }
        if value.is_some() {
            if met || !held.is_empty() && defaults.and_then(|d| d.get(name)) != value {
                edits.insert(name.clone(), unread.clone());
            }
        } else if met
            && (includes(own.seen, held) || held.contains_key(own.machine.0))
            && (is_synced_file(name) || includes(own.seen, theirs.before_update))
        {
            let (machine, generation) = theirs.machine;
            edits.insert(name.clone(), unread.clone());
            kept.insert(
                name.clone(),
                Clock::from([(machine.to_owned(), generation)]),
            );
        }
    }
    (edits, kept)
}

/// The name of the computer of `manifest`, safe to show; the start of its id without one.
fn shown_label(manifest: &Manifest) -> String {
    let label = sanitize_text(&manifest.label, WINDOW_LABEL_MAX_CHARS);
    if label.trim().is_empty() {
        return manifest.machine.chars().take(8).collect();
    }
    label
}

/// Whether every setting of a snapshot is one this version can read and hold.
fn is_applicable(files: &Files, store: &ConfigStore) -> bool {
    entries(files, Path::new(SHARED_FILE)).is_ok_and(|values| {
        let all = values
            .into_iter()
            .map(|(name, value)| (name, Some(value)))
            .collect();
        apply_shared(store.path(), store.saved(), &all).is_ok()
    })
}
