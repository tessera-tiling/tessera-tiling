// SPDX-License-Identifier: GPL-3.0-or-later
//! The sync folder port: where each machine publishes its snapshot under
//! `Tessera/machines/<machine-id>/` and reads the snapshots of the others. An
//! implementation writes only its own machine's directory, writes the manifest
//! after every other file, and never follows a symlink inside the folder.

use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use super::snapshot::{MANIFEST_CAP, cap_of};

/// The file a machine writes last; a snapshot without it is incomplete.
pub const MANIFEST_FILE: &str = "manifest.json";

/// The file names that a system can hold.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FileNames {
    /// Every name of a snapshot file.
    Any,
    /// Only the names of plain files on Windows.
    Windows,
}

impl FileNames {
    /// Whether the last part of `path` is one of them.
    pub fn holds(self, path: &str) -> bool {
        self == Self::Any || is_windows_name(path)
    }
}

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
    /// A file is longer than [`folder_cap`] allows; its content is not kept.
    #[error("{} is larger than {cap} bytes", file_name(machine, path))]
    TooLarge {
        /// The machine whose directory holds the file.
        machine: String,
        /// The file in that directory.
        path: String,
        /// The largest size read, in bytes.
        cap: u64,
    },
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
    /// manifest, [`SyncFolderError::Symlink`] for a symlink on the way,
    /// [`SyncFolderError::TooLarge`] for a file over [`folder_cap`].
    fn read(&self, machine: &str, path: &str) -> Result<Option<Vec<u8>>, SyncFolderError>;

    /// Whether the disk takes `path` and `other` of `machine`'s directory, two names that differ
    /// only in upper and lower case, for one: it does not list both.
    ///
    /// # Errors
    /// [`SyncFolderError`] when the directory cannot be listed.
    fn is_one_place(&self, machine: &str, path: &str, other: &str)
    -> Result<bool, SyncFolderError>;

    /// The file names that this computer can hold.
    fn file_names(&self) -> FileNames;

    /// Whether this computer can hold a file named like the snapshot file `path`.
    fn has_place(&self, path: &str) -> bool {
        self.file_names().holds(path)
    }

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

/// The largest size read of `path`, a file a machine's directory may hold.
///
/// # Errors
/// [`SyncFolderError::UnsafePath`] for any other path, and for one that is not in `names`.
pub fn folder_cap(path: &str, names: FileNames) -> Result<u64, SyncFolderError> {
    if path == MANIFEST_FILE {
        return Ok(MANIFEST_CAP);
    }
    let cap = cap_of(path).filter(|_| names.holds(path));
    cap.ok_or_else(|| SyncFolderError::UnsafePath(path.to_owned()))
}

/// Whether the last part of `path` is the name of a plain file on Windows: no drive, stream or
/// device, and nothing that Windows refuses or cuts off.
pub fn is_windows_name(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    // `con .js` is the console too.
    let base = name.split('.').next().unwrap_or(name).trim_end_matches(' ');
    let base = base.to_ascii_uppercase();
    let is_port = ["COM", "LPT"].iter().any(|port| {
        let mut number = base.strip_prefix(port).unwrap_or_default().chars();
        matches!(number.next(), Some('1'..='9' | '¹' | '²' | '³')) && number.next().is_none()
    });
    let is_device = matches!(
        base.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
    );
    let is_refused = |c: char| c < ' ' || r#"<>:"\|?*"#.contains(c);
    !(is_port || is_device || name.contains(is_refused) || name.ends_with(['.', ' ']))
}

/// The file `name` right inside `dir`; `None` when a system that holds `names` would look anywhere else
/// for it. Every path of a name that another computer chose comes from here.
pub fn file_in(dir: &Path, name: &str, names: FileNames) -> Option<PathBuf> {
    let file = dir.join(name);
    let is_inside = file.parent() == Some(dir) && file.file_name() == Some(OsStr::new(name));
    (is_inside && names.holds(name)).then_some(file)
}

/// File `path` of `machine` as the user finds it in the chosen folder.
pub fn file_name(machine: &str, path: &str) -> String {
    format!("Tessera/machines/{machine}/{path}")
}

/// The first path of `files` a machine's directory may not hold.
///
/// # Errors
/// [`SyncFolderError::UnsafePath`] naming that path.
pub fn check_paths<'a>(
    mut files: impl Iterator<Item = &'a String>,
    names: FileNames,
) -> Result<(), SyncFolderError> {
    files.try_for_each(|path| folder_cap(path, names).map(drop))
}
