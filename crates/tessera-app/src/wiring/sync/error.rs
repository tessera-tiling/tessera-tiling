// SPDX-License-Identifier: GPL-3.0-or-later
//! Why a sync step failed, and the catalog id the user reads for it.

use std::path::{Path, PathBuf};

use tessera_config::ConfigError;
use tessera_config::sync_state::SyncStateError;
use tessera_core::sync::folder::{SyncFolderError, file_name};
use tessera_core::text::sanitize_text;

use crate::{AppError, message_ids};

/// The most characters shown of a refused name, which another computer chose.
const NAME_CHARS: usize = 400;

/// Why a sync step failed. The step is retried at the next poll.
#[derive(Debug, thiserror::Error)]
pub enum SyncError {
    /// Sync is off or has no folder.
    #[error("error-sync-off")]
    Off,
    /// The sync folder refused an operation.
    #[error("error-sync-folder: {0}")]
    Folder(#[from] SyncFolderError),
    /// The local sync state could not be read or written.
    #[error("error-sync-state: {0}")]
    State(#[from] SyncStateError),
    /// The configuration could not be projected or applied.
    #[error("error-sync-config: {0}")]
    Config(#[from] ConfigError),
    /// The configuration could not be saved or reloaded.
    #[error("error-sync-config: {0}")]
    App(#[from] AppError),
    /// A layout file could not be read or written.
    #[error("error-sync-file: {}: {kind}", path.display())]
    File {
        path: PathBuf,
        kind: std::io::ErrorKind,
    },
    /// The session file `path` of `machine` does not read as a session.
    #[error("error-sync-session-invalid: {}", file_name(machine, path))]
    InvalidSession { machine: String, path: String },
    /// The file `path` of `machine` cannot be read, or holds a value this version refuses.
    #[error("error-sync-snapshot-invalid: {}", file_name(machine, path))]
    InvalidSnapshot { machine: String, path: String },
    /// A synced file or folder of this computer cannot be read, is too large or is not text.
    #[error("error-sync-file-unread: {}", .0.display())]
    Unread(PathBuf),
    /// The file has no place here: one that differs only in upper and lower case has the name.
    #[error("error-sync-file-name-taken: {}", .0.display())]
    NameTaken(PathBuf),
    /// This system cannot hold a file of that name.
    #[error("error-sync-file-name-refused: {}", sanitize_text(&.0.to_string_lossy(), NAME_CHARS))]
    NameRefused(PathBuf),
    /// No conflict is recorded under that key.
    #[error("error-sync-conflict-not-found: {0}")]
    NoConflict(String),
}

impl SyncError {
    /// The file this failure is about, shown after its text.
    pub(super) fn refused_file(&self) -> Option<String> {
        match self {
            Self::Folder(SyncFolderError::TooLarge { machine, path, .. })
            | Self::InvalidSession { machine, path }
            | Self::InvalidSnapshot { machine, path } => Some(file_name(machine, path)),
            Self::Unread(path) | Self::NameTaken(path) => Some(path.display().to_string()),
            Self::NameRefused(path) => Some(sanitize_text(&path.to_string_lossy(), NAME_CHARS)),
            _ => None,
        }
    }

    /// The catalog id the user reads for this failure.
    pub fn message_id(&self) -> tessera_i18n::Message {
        use tessera_i18n::ids;
        match self {
            Self::Off => ids::ERROR_SYNC_OFF,
            Self::Folder(SyncFolderError::Symlink(_)) => ids::ERROR_SYNC_SYMLINK,
            Self::Folder(SyncFolderError::InsideOwnFolder(_)) => {
                ids::ERROR_SYNC_FOLDER_INSIDE_TESSERA
            }
            Self::Folder(SyncFolderError::TooLarge { .. }) => ids::ERROR_SYNC_FILE_TOO_LARGE,
            Self::Folder(SyncFolderError::Io { .. }) => ids::ERROR_SYNC_FOLDER_UNWRITABLE,
            Self::Folder(
                SyncFolderError::UnsafePath(_)
                | SyncFolderError::NotAbsolute(_)
                | SyncFolderError::NotADirectory(_),
            ) => ids::ERROR_SYNC_FOLDER_INVALID,
            Self::InvalidSession { .. } => ids::ERROR_SYNC_SESSION_INVALID,
            Self::InvalidSnapshot { .. } => ids::ERROR_SYNC_SNAPSHOT_INVALID,
            Self::Unread(_) => ids::ERROR_SYNC_FILE_UNREAD,
            Self::NameTaken(_) => ids::ERROR_SYNC_FILE_NAME_TAKEN,
            Self::NameRefused(_) => ids::ERROR_SYNC_FILE_NAME_REFUSED,
            Self::NoConflict(_) => ids::ERROR_SYNC_CONFLICT_NOT_FOUND,
            Self::App(error) => error.message_id(),
            Self::Config(error) => error.message_id(),
            Self::State(_) | Self::File { .. } => message_ids::COMMAND,
        }
    }
}

impl From<SyncError> for AppError {
    fn from(error: SyncError) -> Self {
        match error {
            SyncError::App(error) => error,
            other => AppError::with_detail(other.message_id(), other.to_string()),
        }
    }
}

pub(super) fn file_error(path: &Path) -> impl FnOnce(std::io::Error) -> SyncError + '_ {
    |error| SyncError::File {
        path: path.to_path_buf(),
        kind: error.kind(),
    }
}
