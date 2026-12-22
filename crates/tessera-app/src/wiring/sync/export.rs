// SPDX-License-Identifier: GPL-3.0-or-later
//! Shared configuration, layout and session files on this computer.
use super::*;
impl App {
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
    pub(super) fn put_synced_file(&self, name: &str, text: Option<&str>) -> Result<(), SyncError> {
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
    pub(super) fn local_sync_files(&self) -> Result<Files, SyncError> {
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
    pub(super) fn sync_export(&mut self) -> Result<bool, SyncError> {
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
        if base.published && [&base.exported, &base.imported].contains(&&base.edits) {
            return Ok(false);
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
}
