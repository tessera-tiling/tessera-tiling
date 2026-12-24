// SPDX-License-Identifier: GPL-3.0-or-later
//! The snapshot under the id of this machine. A cloud program can put an older one back in its
//! place, and a machine that was copied with its state folder writes there too.
use super::*;

/// How many of its own snapshots a machine remembers.
const REMEMBERED: usize = 64;

impl Base {
    /// Whether `manifest`, found under the id of this machine, is the last one it wrote. A record
    /// that names none is of an older version, which wrote it.
    fn is_last(&self, manifest: &Manifest) -> bool {
        self.own
            .last_key_value()
            .is_none_or(|last| last == (&manifest.generation, &manifest.identity()))
    }

    /// Whether this machine published nothing yet under the id `machine`.
    fn is_new(&self, machine: &str) -> bool {
        self.own.is_empty() && !self.seen.contains_key(machine)
    }

    /// Whether another machine with the same id wrote `manifest`.
    fn is_foreign(&self, manifest: &Manifest) -> bool {
        if self.is_new(&manifest.machine) {
            return true;
        }
        let forgotten = self
            .own
            .first_key_value()
            .is_some_and(|(oldest, _)| manifest.generation < *oldest);
        !self.is_last(manifest)
            && !forgotten
            && self.own.get(&manifest.generation) != Some(&manifest.identity())
    }

    /// Remembers `manifest` before it is published, so that a crash after that leaves no
    /// snapshot this machine does not know. The first one comes after generation 0, which stands
    /// for all before it: this machine wrote none of them.
    pub(super) fn remember(&mut self, manifest: &Manifest) {
        if self.is_new(&manifest.machine) {
            self.own.insert(0, String::new());
        }
        self.own.insert(manifest.generation, manifest.identity());
        while self.own.len() > REMEMBERED {
            self.own.pop_first();
        }
    }

    /// The generation of the first snapshot of `theirs`, all under the id `machine` of this one,
    /// that it did not write. One older than those it remembers may be its own.
    fn first_foreign(&self, machine: &str, theirs: &Snapshots) -> Option<u64> {
        let oldest = match self.own.first_key_value() {
            Some((oldest, _)) => *oldest,
            None if self.is_new(machine) => 0,
            None => return None,
        };
        theirs
            .iter()
            .filter(|(identity, generation)| {
                **generation >= oldest && self.own.get(generation) != Some(identity)
            })
            .map(|(_, generation)| *generation)
            .min()
    }

    /// Remembers the snapshots that `manifest` brings to `machine`.
    pub(super) fn include_snapshots(&mut self, machine: &str, manifest: &Manifest) {
        let read = BTreeMap::from([(manifest.machine.clone(), manifest.lineage())]);
        for (other, snapshots) in manifest.included.iter().chain(&read) {
            if other == machine {
                continue;
            }
            let known = self.included.entry(other.clone()).or_default();
            known.extend(snapshots.clone());
            while known.len() > 2 * REMEMBERED {
                let oldest = known.iter().min_by_key(|(_, generation)| **generation);
                let oldest = oldest.map(|(identity, _)| identity.clone());
                known.remove(&oldest.unwrap_or_default());
            }
        }
    }

    /// Goes on as the machine `new`; another one has the id `old` and wrote the snapshots of
    /// `theirs` that this one does not know. What this machine changed after the last snapshot
    /// before they parted is an edit of the new one.
    fn leave(&mut self, old: &str, new: &str, theirs: &Snapshots) {
        let parted = self.first_foreign(old, theirs).unwrap_or(0);
        let both = |(generation, identity): &(&u64, &String)| {
            **generation < parted && theirs.contains_key(*identity)
        };
        let common = self.own.iter().rev().find(both).map_or(0, |(at, _)| *at);
        let now = next_generation(self.seen.values().copied());
        for clock in self.edits.values_mut() {
            if clock.get(old).is_some_and(|edit| *edit > common) {
                clock.insert(old.to_owned(), common);
                clock.insert(new.to_owned(), now);
            }
        }
        self.read
            .get_or_insert_with(|| self.seen.clone())
            .remove(old);
        let mut own = std::mem::take(&mut self.own);
        own.retain(|generation, _| *generation <= common);
        self.included
            .entry(old.to_owned())
            .or_default()
            .extend(own.into_iter().map(|(at, identity)| (identity, at)));
    }
}

impl SyncLink {
    /// The manifest in the folder under the id of this machine.
    pub(super) fn own_manifest(&self) -> Result<Option<Manifest>, SyncError> {
        let Some(folder) = &self.folder else {
            return Ok(None);
        };
        let Some(bytes) = folder.read(&self.machine, MANIFEST_FILE)? else {
            return Ok(None);
        };
        // A cloud program can leave a part of the file. The record tells what was published, so this
        // computer writes the file again.
        Ok(serde_json::from_slice(&bytes)
            .ok()
            .filter(Manifest::generations_in_range))
    }

    /// Whether the files of `manifest` are in the folder, as far as it has a place for them.
    fn is_complete(&self, manifest: &Manifest) -> Result<bool, SyncError> {
        let folder = self.folder.as_ref().ok_or(SyncError::Off)?;
        let failure = Cell::new(None);
        let read = |path: &str| {
            folder.read(&self.machine, path).unwrap_or_else(|error| {
                failure.set(Some(error));
                None
            })
        };
        let one_place = |path: &str, other: &str| {
            folder
                .is_one_place(&self.machine, path, other)
                .unwrap_or_else(|error| {
                    failure.set(Some(error));
                    false
                })
        };
        let checked = manifest.verify(read, |path| folder.has_place(path), one_place);
        if let Some(error) = failure.take() {
            return Err(error.into());
        }
        Ok(!matches!(
            checked,
            Err(SnapshotError::Missing(_) | SnapshotError::Mismatch(_))
        ))
    }

    /// Whether another machine publishes under the id of this one.
    pub(super) fn shares_its_id(&self, base: &Base) -> Result<bool, SyncError> {
        Ok(self
            .own_manifest()?
            .is_some_and(|manifest| base.is_foreign(&manifest)))
    }

    /// Takes a new id when another machine publishes under this one: this machine was copied.
    pub(super) fn leave_shared_id(&mut self) -> Result<(), SyncError> {
        let base = self.recorded()?.base;
        match self.own_manifest()?.filter(|own| base.is_foreign(own)) {
            Some(other) => self.leave_id(base, &other.lineage()),
            None => Ok(()),
        }
    }

    /// Takes a new id when `manifest` includes a snapshot under this one that another machine
    /// wrote. After an import, the edits of that one could not be told from those of this one.
    pub(super) fn leave_id_shared_by(&mut self, manifest: &Manifest) -> Result<(), SyncError> {
        let base = self.recorded()?.base;
        match manifest.included.get(&self.machine) {
            Some(theirs) if base.first_foreign(&self.machine, theirs).is_some() => {
                self.leave_id(base, theirs)
            }
            _ => Ok(()),
        }
    }

    fn leave_id(&mut self, mut base: Base, theirs: &Snapshots) -> Result<(), SyncError> {
        let new = self
            .state
            .new_machine_id(crate::platform::machine_id_bits)?;
        let mine = self
            .own_manifest()?
            .filter(|own| base.own.get(&own.generation) == Some(&own.identity()));
        base.leave(&self.machine, &new, theirs);
        if let (Some(own), Some(read)) = (mine, &mut base.read) {
            // The snapshot that stays under the old id has nothing new for this machine.
            read.insert(self.machine.clone(), own.generation);
        }
        // The record first: with the old one, the new id would publish edits of the old id.
        self.save_base(&base)?;
        self.state.save_machine_id(&new)?;
        tracing::info!("another computer syncs with the same id; this one has a new id");
        self.machine = new;
        self.connect();
        Ok(())
    }

    /// What this machine recorded and the generation it published. A publish whose record
    /// was lost used its generation already.
    pub(super) fn base(&self) -> Result<Records, SyncError> {
        let Records {
            mut base,
            conflicts,
        } = self.recorded()?;
        if let Some(own) = self.own_manifest()? {
            base.published =
                own.format == FORMAT && base.is_last(&own) && self.is_complete(&own)?;
            include(
                &mut base.seen,
                &Clock::from([(self.machine.clone(), own.generation)]),
            );
            // An older version that ran here since then may have changed settings and published
            // nothing.
            let last = base.before_update.get(&self.machine);
            if own.format == FORMAT && last == Some(&own.generation) {
                let changed = Clock::from([(self.machine.clone(), own.generation + 1)]);
                include(&mut base.before_update, &changed);
                include(&mut base.seen, &changed);
            }
        }
        // The user chose neither value of an open conflict, so the one here is an edit that no
        // other computer replaces.
        let now = next_generation(base.seen.values().copied());
        for conflict in &conflicts {
            base.edits
                .entry(conflict.key.clone())
                .or_insert_with(|| Clock::from([(self.machine.clone(), now)]));
        }
        Ok(Records { base, conflicts })
    }
}
