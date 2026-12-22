// SPDX-License-Identifier: GPL-3.0-or-later
//! The synced files of this computer. A file that could not be read is not a file that the
//! user removed: [`LocalFiles`] keeps the two apart, and gives its texts only together with
//! the recorded ones. A file or a folder that is gone as a whole was lost, not removed, and
//! comes back from the record.
use super::*;

/// The synced files of this computer, as one read found them.
#[derive(Debug, Default)]
pub(super) struct LocalFiles {
    texts: Files,
    /// Where each file or folder (`layouts/`) is that is there and could not be read.
    unread: BTreeMap<String, PathBuf>,
    /// The folders that were lost, by prefix.
    missing: Vec<(&'static str, PathBuf)>,
}

impl LocalFiles {
    /// Where the unread file `name`, or its unread folder, is.
    pub(super) fn unread(&self, name: &str) -> Option<&Path> {
        self.unread
            .iter()
            .find(|(unread, _)| {
                name == *unread || (unread.ends_with('/') && name.starts_with(*unread))
            })
            .map(|(_, path)| path.as_path())
    }

    /// The first file or folder that could not be read.
    pub(super) fn first_unread(&self) -> Option<PathBuf> {
        self.unread.values().next().cloned()
    }

    /// The text of each file: the recorded one for a file that could not be read.
    pub(super) fn known(&self, recorded: &Files) -> Files {
        let mut files = self.texts.clone();
        for (name, text) in recorded {
            let missing = self
                .missing
                .iter()
                .any(|(prefix, _)| name.starts_with(prefix));
            if missing || self.unread(name).is_some() {
                files.insert(name.clone(), text.clone());
            }
        }
        files
    }
}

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

    /// The Shared keys of the configuration file, as this machine writes them.
    pub(super) fn shared_text(&self) -> Result<String, SyncError> {
        let keys = shared_keys(self.store.path(), self.store.saved())?;
        Ok(encode_shared(&keys)?)
    }

    /// The Shared keys and synced files of this machine, as snapshot files. `base` is what it
    /// recorded: the settings of a lost file are the recorded ones until they come back, and a
    /// folder that holds none of its files, of two or more, was lost.
    pub(super) fn local_sync_files(&self, base: &Base) -> Result<LocalFiles, SyncError> {
        let recorded = base.files.get(SHARED_FILE).filter(|_| base.lost);
        let shared = recorded.map_or_else(|| self.shared_text(), |text| Ok(text.clone()))?;
        let mut files = LocalFiles {
            texts: BTreeMap::from([(SHARED_FILE.to_owned(), shared)]),
            ..LocalFiles::default()
        };
        for (prefix, dir) in self.synced_folders() {
            let Some(dir) = dir else {
                files.unread.insert(prefix.to_owned(), prefix.into());
                continue;
            };
            let listed = std::fs::read_dir(&dir).and_then(Iterator::collect::<Result<Vec<_>, _>>);
            let entries = match listed {
                Ok(entries) => entries,
                Err(error) if is_gone(&dir, &error) => {
                    files.missing.push((prefix, dir));
                    continue;
                }
                Err(_) => {
                    files.unread.insert(prefix.to_owned(), dir);
                    continue;
                }
            };
            for entry in entries {
                let name = format!("{prefix}{}", entry.file_name().to_string_lossy());
                let Some(cap) = cap_of(&name) else { continue };
                match read_text(&entry.path(), cap) {
                    Ok(text) => drop(files.texts.insert(name, text)),
                    // Removed since the folder was listed.
                    Err(error) if is_gone(&entry.path(), &error) => {}
                    Err(_) => drop(files.unread.insert(name, entry.path())),
                }
            }
            let recorded: Vec<&str> = base
                .files
                .keys()
                .filter_map(|name| name.strip_prefix(prefix))
                .collect();
            let is_there = |stem: &&str| dir.join(stem).symlink_metadata().is_ok();
            if recorded.len() > 1 && !recorded.iter().any(is_there) {
                files.missing.push((prefix, dir));
            }
        }
        Ok(files)
    }

    /// Records the files that the user removed or renamed in Tessera, so that a folder without
    /// them is not a lost one.
    pub(in crate::wiring) fn record_removed_files(&self) {
        let Some(link) = &self.sync.link else { return };
        let mut base = link.base();
        if base.files.is_empty() {
            return;
        }
        let recorded = self.local_sync_files(&base).and_then(|local| {
            base.commit(&link.machine, &local, self.store.path(), self.store.saved())?;
            link.save_base(&base)
        });
        if let Err(error) = recorded {
            tracing::warn!(%error, "a removed file was not recorded for sync");
        }
    }

    /// Brings back from the record what was lost as a whole: the settings of a configuration
    /// file that was missing, and the files of a synced folder. A setting changed since then
    /// stays. Returns the first thing brought back.
    pub(super) fn restore_lost(&mut self) -> Result<Option<PathBuf>, SyncError> {
        let link = self.sync.link.as_ref().ok_or(SyncError::Off)?;
        let mut base = link.recorded();
        let mut restored = None;
        for (prefix, dir) in self.local_sync_files(&base)?.missing {
            for (name, text) in base
                .files
                .iter()
                .filter(|(name, _)| name.starts_with(prefix))
            {
                self.put_synced_file(name, Some(text))?;
                restored = Some(dir.clone());
            }
        }
        if base.lost {
            let path = self.store.path().to_path_buf();
            let defaults = shared_keys(&path, &AppConfig::default())?;
            let now = shared_keys(&path, self.store.saved())?;
            let mut known = base
                .files
                .get(SHARED_FILE)
                .map_or_else(|| Ok(BTreeMap::new()), |text| decode_shared(text, &path))?;
            let back: BTreeMap<_, _> = known
                .iter()
                .filter(|(key, value)| {
                    now.get(*key) == defaults.get(*key) && now.get(*key) != Some(value)
                })
                .map(|(key, value)| (key.clone(), Some(value.clone())))
                .collect();
            if !back.is_empty() {
                self.store.import_shared(&back)?;
                restored = Some(path);
            }
            // A key without a record was pinned in the lost file: its built-in value is no edit.
            for (key, value) in defaults {
                known.entry(key).or_insert(value);
            }
            base.files
                .insert(SHARED_FILE.to_owned(), encode_shared(&known)?);
            base.lost = false;
            let link = self.sync.link.as_ref().ok_or(SyncError::Off)?;
            link.save_base(&base)?;
        }
        if restored.is_some() {
            self.reload_config()?;
        }
        Ok(restored)
    }
}

/// Whether `error` says that nothing is at `path`. A link to a disk that is not there is there.
fn is_gone(path: &Path, error: &std::io::Error) -> bool {
    error.kind() == std::io::ErrorKind::NotFound && path.symlink_metadata().is_err()
}

/// The text of `file`; one over `cap` bytes or that is not UTF-8 is an error.
fn read_text(file: &Path, cap: u64) -> std::io::Result<String> {
    use std::io::Read;
    let mut text = String::new();
    let read = std::fs::File::open(file)?
        .take(cap + 1)
        .read_to_string(&mut text)?;
    if read as u64 > cap {
        return Err(std::io::ErrorKind::FileTooLarge.into());
    }
    Ok(text)
}
