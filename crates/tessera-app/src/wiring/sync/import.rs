// SPDX-License-Identifier: GPL-3.0-or-later
//! Snapshot selection, validation and application.
use super::*;

/// The complete snapshot to import: the newest unseen one, by generation then
/// machine id.
struct Candidate {
    manifest: Manifest,
    files: Files,
}

impl App {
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
        let machines = folder.machines()?;
        self.sync.computers.clear();
        self.sync.incomplete.retain(|id, _| machines.contains(id));
        self.sync.invalid.retain(|id, _| machines.contains(id));
        for machine in machines {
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
                if base.read.as_ref().unwrap_or(&base.seen).get(&machine) >= Some(&meta.generation)
                {
                    self.sync.incomplete.remove(&machine);
                    continue;
                }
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
    pub(super) fn sync_poll(&mut self) -> Result<(), SyncError> {
        let base = self.sync.link.as_ref().ok_or(SyncError::Off)?.base();
        let link = self.sync.link.as_ref().ok_or(SyncError::Off)?;
        for conflict in link.conflicts() {
            if !is_synced_file(&conflict.key)
                && !is_synced_here(&conflict.key, &AppConfig::default())
            {
                remove_file(&link.conflict_file(&conflict.key))?;
            }
        }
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
        for name in &invalid {
            remote.values.remove(*name);
            remote.edits.remove(*name);
        }
        match invalid.first() {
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
        if let Some(updated) = base.updated
            && clock.get(&link.machine) < Some(&updated)
        {
            // The other machine did not read what this one published before its update, so
            // nobody knows which value is newer.
            for (key, value) in &local.values {
                if remote.values.get(key) != Some(value)
                    && (common
                        || (remote.edits.get(key).is_some_and(|edits| !edits.is_empty())
                            && defaults.as_ref().and_then(|d| d.get(key)) != Some(value)))
                {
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
        let merged = merge_with_defaults(&local, &remote, defaults.as_ref());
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
        if let Some(computer) = self.sync.computers.get_mut(&manifest.machine) {
            computer.imported_at = Some(unix_now());
            base.computers
                .insert(manifest.machine.clone(), computer.clone());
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
}
