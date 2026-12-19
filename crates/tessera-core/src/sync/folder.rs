// SPDX-License-Identifier: GPL-3.0-or-later
//! The sync folder port: where each machine publishes its snapshot under
//! `Tessera/machines/<machine-id>/` and reads the snapshots of the others. An
//! implementation writes only its own machine's directory, writes the manifest
//! after every other file, and never follows a symlink inside the folder.

use std::collections::BTreeMap;
use std::path::PathBuf;

use super::snapshot::cap_of;

/// The file a machine writes last; a snapshot without it is incomplete.
pub const MANIFEST_FILE: &str = "manifest.json";

/// Why the sync folder refused a request.
#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error)]
pub enum SyncFolderError {
    /// The path is not a snapshot file or the manifest.
    #[error("{0} is not a snapshot path")]
    UnsafePath(String),
    /// A path inside the folder is a symlink; it is never followed.
    #[error("{} is a symlink", .0.display())]
    Symlink(PathBuf),
    /// The chosen folder is not an absolute path.
    #[error("{} is not absolute", .0.display())]
    NotAbsolute(PathBuf),
    /// The chosen folder is not a directory.
    #[error("{} is not a directory", .0.display())]
    NotADirectory(PathBuf),
    /// The chosen folder lies inside Tessera's own configuration or state folder.
    #[error("{} is inside a Tessera folder", .0.display())]
    InsideOwnFolder(PathBuf),
    /// The file system refused an operation on `path`.
    #[error("{} failed: {kind}", path.display())]
    Io {
        /// The path the operation named.
        path: PathBuf,
        /// What the file system answered.
        kind: std::io::ErrorKind,
    },
}

/// The folder every machine publishes to, seen by one machine.
pub trait SyncFolder {
    /// The ids of the machines with a directory in the folder, sorted.
    ///
    /// # Errors
    /// [`SyncFolderError`] when the folder cannot be listed.
    fn machines(&self) -> Result<Vec<String>, SyncFolderError>;

    /// File `path` of `machine`'s directory; `None` when it is absent.
    ///
    /// # Errors
    /// [`SyncFolderError::UnsafePath`] for a path that is not a snapshot file or the
    /// manifest, [`SyncFolderError::Symlink`] for a symlink on the way.
    fn read(&self, machine: &str, path: &str) -> Result<Option<Vec<u8>>, SyncFolderError>;

    /// Writes `files` to this machine's directory, then `manifest`. Nothing is
    /// written when a path is refused.
    ///
    /// # Errors
    /// [`SyncFolderError`] for a refused path or a failed write; the previous
    /// manifest stays until every file is written.
    fn publish(
        &self,
        files: &BTreeMap<String, Vec<u8>>,
        manifest: &[u8],
    ) -> Result<(), SyncFolderError>;

    /// Removes the temporary files an interrupted publish left in this machine's
    /// directory; other machines' directories are never touched.
    ///
    /// # Errors
    /// [`SyncFolderError`] when the directory cannot be cleaned.
    fn clean_stale(&self) -> Result<(), SyncFolderError>;
}

/// Whether `id` names a machine: 32 lowercase hexadecimal digits.
pub fn is_machine_id(id: &str) -> bool {
    id.len() == 32 && id.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// Whether `path` names a file a machine's directory may hold.
pub fn is_folder_path(path: &str) -> bool {
    path == MANIFEST_FILE || cap_of(path).is_some()
}

/// The first path of `files` a machine's directory may not hold.
///
/// # Errors
/// [`SyncFolderError::UnsafePath`] naming that path.
pub fn check_paths<'a>(mut files: impl Iterator<Item = &'a String>) -> Result<(), SyncFolderError> {
    match files.find(|path| !is_folder_path(path)) {
        Some(path) => Err(SyncFolderError::UnsafePath(path.clone())),
        None => Ok(()),
    }
}
