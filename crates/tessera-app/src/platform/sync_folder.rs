// SPDX-License-Identifier: GPL-3.0-or-later
//! What configuration sync asks of the system before any folder opens: a new
//! machine id's random bits and the check of the folder the user chose.

use std::path::{Path, PathBuf};

use tessera_core::sync::folder::{FileNames, SyncFolderError};

fn io_error(path: &Path) -> impl FnOnce(std::io::Error) -> SyncFolderError + '_ {
    |error| SyncFolderError::Io {
        path: path.to_path_buf(),
        kind: error.kind(),
    }
}

/// 128 random bits from the operating system, for a new machine id.
///
/// # Errors
/// The operating system's error when it has no randomness to give.
pub fn machine_id_bits() -> std::io::Result<[u8; 16]> {
    let mut bits = [0; 16];
    getrandom::fill(&mut bits).map_err(|error| std::io::Error::other(error.to_string()))?;
    Ok(bits)
}

/// The folder chosen for sync, checked: absolute, an existing writable directory,
/// and not inside any of `own` (Tessera's configuration and state folders).
/// Returns the canonical path.
///
/// # Errors
/// [`SyncFolderError`] naming why the folder is refused.
pub fn validate_sync_folder(folder: &Path, own: &[&Path]) -> Result<PathBuf, SyncFolderError> {
    if !folder.is_absolute() {
        return Err(SyncFolderError::NotAbsolute(folder.to_path_buf()));
    }
    let canonical = folder.canonicalize().map_err(io_error(folder))?;
    if !canonical.is_dir() {
        return Err(SyncFolderError::NotADirectory(canonical));
    }
    let inside = own.iter().any(|dir| {
        let dir = dir.canonicalize().unwrap_or_else(|_| dir.to_path_buf());
        canonical.starts_with(dir)
    });
    if inside {
        return Err(SyncFolderError::InsideOwnFolder(canonical));
    }
    tempfile::tempfile_in(&canonical).map_err(io_error(&canonical))?;
    Ok(canonical)
}

/// The file names that this system can hold.
pub const fn file_names() -> FileNames {
    if cfg!(windows) {
        FileNames::Windows
    } else {
        FileNames::Any
    }
}

pub(crate) fn sync_system() -> &'static str {
    match std::env::consts::OS {
        "macos" => "macOS",
        "windows" => "Windows",
        _ => "Linux",
    }
}

#[cfg(windows)]
pub(crate) fn computer_name() -> String {
    std::env::var("COMPUTERNAME").unwrap_or_default()
}

#[cfg(unix)]
#[allow(
    unsafe_code,
    reason = "gethostname only writes into the supplied buffer"
)]
pub(crate) fn computer_name() -> String {
    let mut name = [0_u8; 256];
    // SAFETY: the buffer is writable for exactly the supplied byte count.
    if unsafe { libc::gethostname(name.as_mut_ptr().cast(), name.len()) } != 0 {
        return String::new();
    }
    let end = name
        .iter()
        .position(|b| matches!(*b, 0 | b'.'))
        .unwrap_or(name.len());
    String::from_utf8_lossy(&name[..end]).into_owned()
}
