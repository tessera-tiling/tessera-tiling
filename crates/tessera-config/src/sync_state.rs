// SPDX-License-Identifier: GPL-3.0-or-later
//! The local folder-sync state: `settings.json` (the chosen folder, the machine
//! label, whether sync is on), the `machine-id`, and the `base/` and `conflicts/`
//! folders. It lives in the state folder and is never synced. Files are written
//! through a temporary file and a rename.

use std::io::Write;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use tessera_core::sync::folder::is_machine_id;

/// What the user chose for folder sync on this machine.
#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(default)]
pub struct SyncSettings {
    /// The sync folder; `None` before one is chosen.
    pub folder: Option<PathBuf>,
    /// The label other machines see for this one.
    pub machine_label: String,
    /// Whether this machine exports and imports.
    pub enabled: bool,
}

/// Why the sync state could not be read or written.
#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error)]
pub enum SyncStateError {
    /// The file system refused an operation on `path`.
    #[error("{} failed: {kind}", path.display())]
    Io {
        /// The path the operation named.
        path: PathBuf,
        /// What the file system answered.
        kind: std::io::ErrorKind,
    },
    /// The settings file is not valid; it is left as it is.
    #[error("{} is malformed", .0.display())]
    Malformed(PathBuf),
}

fn io_error(path: &Path) -> impl FnOnce(std::io::Error) -> SyncStateError + '_ {
    |error| SyncStateError::Io {
        path: path.to_path_buf(),
        kind: error.kind(),
    }
}

/// The `<state>/sync/` folder.
#[derive(Clone, Debug)]
pub struct SyncState {
    dir: PathBuf,
}

impl SyncState {
    /// The folder `dir`, created with its `base/` and `conflicts/` folders.
    ///
    /// # Errors
    /// [`SyncStateError::Io`] when a folder cannot be created.
    pub fn open(dir: &Path) -> Result<Self, SyncStateError> {
        let state = Self {
            dir: dir.to_path_buf(),
        };
        for folder in [state.base_dir(), state.conflicts_dir()] {
            std::fs::create_dir_all(&folder).map_err(io_error(&folder))?;
        }
        Ok(state)
    }

    /// The last merged snapshot of each machine.
    pub fn base_dir(&self) -> PathBuf {
        self.dir.join("base")
    }

    /// The conflicts waiting for the user.
    pub fn conflicts_dir(&self) -> PathBuf {
        self.dir.join("conflicts")
    }

    fn settings_file(&self) -> PathBuf {
        self.dir.join("settings.json")
    }

    /// The saved settings, or the defaults when none were saved.
    ///
    /// # Errors
    /// [`SyncStateError`] when the file cannot be read or is malformed.
    pub fn settings(&self) -> Result<SyncSettings, SyncStateError> {
        let file = self.settings_file();
        match std::fs::read(&file) {
            Ok(bytes) => {
                serde_json::from_slice(&bytes).map_err(|_| SyncStateError::Malformed(file))
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                Ok(SyncSettings::default())
            }
            Err(error) => Err(io_error(&file)(error)),
        }
    }

    /// Saves `settings` in one atomic write.
    ///
    /// # Errors
    /// [`SyncStateError::Io`] when the file cannot be written.
    pub fn save_settings(&self, settings: &SyncSettings) -> Result<(), SyncStateError> {
        let bytes = serde_json::to_vec_pretty(settings).map_err(std::io::Error::other);
        self.write(&self.settings_file(), &bytes.map_err(io_error(&self.dir))?)
    }

    fn machine_id_file(&self) -> PathBuf {
        self.dir.join("machine-id")
    }

    /// An id from the 128 bits `random` gives; it is not saved.
    ///
    /// # Errors
    /// [`SyncStateError::Io`] when `random` fails.
    pub fn new_machine_id(
        &self,
        random: impl FnOnce() -> std::io::Result<[u8; 16]>,
    ) -> Result<String, SyncStateError> {
        let bits = random().map_err(io_error(&self.machine_id_file()))?;
        Ok(bits.iter().map(|byte| format!("{byte:02x}")).collect())
    }

    /// Makes `id` the id of this machine.
    ///
    /// # Errors
    /// [`SyncStateError::Io`] when the file cannot be written.
    pub fn save_machine_id(&self, id: &str) -> Result<(), SyncStateError> {
        self.write(&self.machine_id_file(), id.as_bytes())
    }

    /// This machine's id, made once from the 128 bits `random` gives and kept in
    /// `machine-id`. A file that holds no id is replaced.
    ///
    /// # Errors
    /// [`SyncStateError::Io`] when `random` fails or the file cannot be read or written.
    pub fn machine_id(
        &self,
        random: impl FnOnce() -> std::io::Result<[u8; 16]>,
    ) -> Result<String, SyncStateError> {
        let path = self.machine_id_file();
        match std::fs::read(&path) {
            Ok(bytes) => {
                if let Ok(id) = std::str::from_utf8(&bytes)
                    && is_machine_id(id.trim())
                {
                    return Ok(id.trim().to_owned());
                }
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(io_error(&path)(error)),
        }
        let id = self.new_machine_id(random)?;
        self.save_machine_id(&id)?;
        Ok(id)
    }

    fn write(&self, file: &Path, bytes: &[u8]) -> Result<(), SyncStateError> {
        let mut temp = tempfile::NamedTempFile::new_in(&self.dir).map_err(io_error(&self.dir))?;
        temp.write_all(bytes).map_err(io_error(file))?;
        temp.as_file().sync_all().map_err(io_error(file))?;
        crate::replace_file(temp, file).map_err(io_error(file))
    }
}
