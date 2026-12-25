// SPDX-License-Identifier: GPL-3.0-or-later
//! Publishing the shared configuration, layout and session files of this computer.
use super::*;
impl App {
    /// Publishes this machine's files unless its last export or import holds the same
    /// edits. Returns why the first file that it left as it was published is not synced.
    pub(super) fn sync_export(&mut self) -> Result<Option<SyncError>, SyncError> {
        self.store.refuse_while_broken()?;
        let link = self.sync.link.as_mut().ok_or(SyncError::Off)?;
        link.leave_shared_id()?;
        let link = self.sync.link.as_ref().ok_or(SyncError::Off)?;
        let folder = link.folder.as_ref().ok_or(SyncError::Off)?;
        let Records {
            mut base,
            conflicts,
        } = link.base()?;
        // A user can choose the previous shared value, producing no outgoing edit.
        // Wait for the scheduled dock save before comparing the file with the restore.
        let overrides = base.monitor_settings.len();
        if overrides != 0 && self.store.save_due().is_none() {
            let saved = self.shared_settings(self.store.saved())?;
            base.monitor_settings
                .retain(|key, (local, _)| saved.get(key) == local.as_ref());
        }
        let local = self.local_sync_files(&base)?;
        let refused = local.first_refusal();
        let folders = base.folders.clone();
        base.commit(&link.machine, &local, self.store.path(), self.store.saved())?;
        if base.published && [&base.exported, &base.imported].contains(&&base.edits) {
            if base.folders != folders || base.monitor_settings.len() != overrides {
                link.save_base(&base)?;
            }
            return Ok(refused);
        }
        let mut merged_from = base.seen.clone();
        merged_from.remove(&link.machine);
        let mut manifest = Manifest {
            format: FORMAT,
            system: Some(crate::platform::sync_system().into()),
            machine: link.machine.clone(),
            label: link.settings.machine_label.clone(),
            generation: base.seen.get(&link.machine).copied().unwrap_or_default(),
            base: merged_from,
            written_at_unix: unix_now(),
            files: base
                .files
                .iter()
                .map(|(path, text)| (path.clone(), FileDigest::of(text.as_bytes())))
                .collect(),
            edits: Some(base.edits.clone()),
            before_update: base.before_update.clone(),
            open: conflicts
                .into_iter()
                .map(|conflict| conflict.key)
                .chain(base.unsure.iter().cloned())
                .collect::<BTreeSet<_>>()
                .into_iter()
                .collect(),
            unsure: base.unsure.iter().cloned().collect(),
            history: base.own.clone(),
            included: base.included.clone(),
        };
        // The snapshot that did not reach the folder is still the same one: with a new generation
        // at each try, this machine would soon forget the ones that others know.
        if base.own.get(&manifest.generation) != Some(&manifest.identity()) {
            manifest.generation = next_generation(base.seen.values().copied());
        }
        let bytes = base
            .files
            .iter()
            .map(|(path, text)| (path.clone(), text.clone().into_bytes()))
            .collect();
        base.remember(&manifest);
        // An older version that runs after a stop here must not use this generation again.
        base.seen.insert(link.machine.clone(), manifest.generation);
        link.save_base(&base)?;
        let manifest = serde_json::to_vec_pretty(&manifest).unwrap_or_default();
        folder.publish(&bytes, &manifest)?;
        base.exported = base.edits.clone();
        link.save_base(&base)?;
        self.sync.last_export = Some(unix_now());
        Ok(refused)
    }
}
