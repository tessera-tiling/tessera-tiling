// SPDX-License-Identifier: GPL-3.0-or-later
//! Publishing the shared configuration, layout and session files of this computer.
use super::*;
impl App {
    /// Publishes this machine's files unless its last export or import holds the same
    /// edits. Returns the first file it could not read; that one stays as it was published.
    pub(super) fn sync_export(&mut self) -> Result<Option<PathBuf>, SyncError> {
        self.store.refuse_while_broken()?;
        let local = self.local_sync_files()?;
        let unread = local.first_unread();
        let link = self.sync.link.as_ref().ok_or(SyncError::Off)?;
        let folder = link.folder.as_ref().ok_or(SyncError::Off)?;
        let mut base = link.base();
        base.commit(&link.machine, &local, self.store.path(), self.store.saved())?;
        if base.published && [&base.exported, &base.imported].contains(&&base.edits) {
            return Ok(unread);
        }
        let generation = next_generation(base.seen.values().copied());
        let mut merged_from = base.seen.clone();
        merged_from.remove(&link.machine);
        let manifest = Manifest {
            format: FORMAT,
            system: Some(crate::platform::sync_system().into()),
            machine: link.machine.clone(),
            label: link.settings.machine_label.clone(),
            generation,
            base: merged_from,
            written_at_unix: unix_now(),
            files: base
                .files
                .iter()
                .map(|(path, text)| (path.clone(), FileDigest::of(text.as_bytes())))
                .collect(),
            edits: Some(base.edits.clone()),
            before_update: base.before_update.clone(),
            open: link.conflicts().into_iter().map(|c| c.key).collect(),
        };
        let bytes = base
            .files
            .iter()
            .map(|(path, text)| (path.clone(), text.clone().into_bytes()))
            .collect();
        let manifest = serde_json::to_vec_pretty(&manifest).unwrap_or_default();
        folder.publish(&bytes, &manifest)?;
        base.seen.insert(link.machine.clone(), generation);
        base.exported = base.edits.clone();
        link.save_base(&base)?;
        self.sync.last_export = Some(unix_now());
        Ok(unread)
    }
}
