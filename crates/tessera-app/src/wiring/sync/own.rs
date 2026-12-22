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

    /// Whether another machine with the same id wrote `manifest`.
    fn is_foreign(&self, manifest: &Manifest) -> bool {
        let forgotten = self
            .own
            .first_key_value()
            .is_some_and(|(oldest, _)| manifest.generation < *oldest);
        !self.is_last(manifest)
            && !forgotten
            && self.own.get(&manifest.generation) != Some(&manifest.identity())
    }

    /// Remembers `manifest` before it is published, so that a crash after that leaves no
    /// snapshot this machine does not know.
    pub(super) fn remember(&mut self, manifest: &Manifest) {
        self.own.insert(manifest.generation, manifest.identity());
        while self.own.len() > REMEMBERED {
            self.own.pop_first();
        }
    }

    /// Goes on as the machine `new`; `other` has the id `old` and wrote `manifest`. What this
    /// machine changed after the last snapshot that both know is an edit of the new one.
    fn leave(&mut self, old: &str, new: &str, manifest: &Manifest) {
        let both = self
            .own
            .iter()
            .rev()
            .find(|(generation, identity)| manifest.history.get(generation) == Some(identity));
        let common = both.map_or(0, |(generation, _)| *generation);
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
        self.own.clear();
    }
}

impl SyncLink {
    /// The manifest in the folder under the id of this machine.
    fn own_manifest(&self) -> Option<Manifest> {
        let bytes = self
            .folder
            .as_ref()?
            .read(&self.machine, MANIFEST_FILE)
            .ok()??;
        serde_json::from_slice(&bytes)
            .ok()
            .filter(Manifest::generations_in_range)
    }

    /// Whether the files of `manifest` are in the folder. One file system gives two names that
    /// differ only in case one place, so such a snapshot is never complete there.
    fn is_complete(&self, manifest: &Manifest) -> bool {
        let Some(folder) = &self.folder else {
            return false;
        };
        let places: BTreeSet<String> = manifest.files.keys().map(|n| n.to_lowercase()).collect();
        let read = |path: &str| folder.read(&self.machine, path).ok()?;
        places.len() < manifest.files.len()
            || !matches!(
                manifest.verify(read),
                Err(SnapshotError::Missing(_) | SnapshotError::Mismatch(_))
            )
    }

    /// Whether another machine publishes under the id of this one.
    pub(super) fn shares_its_id(&self, base: &Base) -> bool {
        self.own_manifest()
            .is_some_and(|manifest| base.is_foreign(&manifest))
    }

    /// Takes a new id when another machine publishes under this one: this machine was copied.
    pub(super) fn leave_shared_id(&mut self) -> Result<(), SyncError> {
        let mut base = self.recorded();
        let Some(other) = self.own_manifest().filter(|own| base.is_foreign(own)) else {
            return Ok(());
        };
        let new = self
            .state
            .new_machine_id(crate::platform::machine_id_bits)?;
        base.leave(&self.machine, &new, &other);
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
    pub(super) fn base(&self) -> Base {
        let mut base = self.recorded();
        if let Some(own) = self.own_manifest() {
            base.published = own.format == FORMAT && base.is_last(&own) && self.is_complete(&own);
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
        for conflict in self.conflicts() {
            base.edits
                .entry(conflict.key)
                .or_insert_with(|| Clock::from([(self.machine.clone(), now)]));
        }
        base
    }
}
