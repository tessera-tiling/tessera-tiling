// SPDX-License-Identifier: Elastic-2.0
//! Byte I/O for the licence key file. Knows nothing of verification.

use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};

/// What the licence file holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LicenseFile {
    Absent,
    Unreadable(ErrorKind),
    Text(String),
}

/// Reads the licence file without changing it.
pub fn read_license_file(path: &Path) -> LicenseFile {
    match std::fs::read_to_string(path) {
        Ok(text) => LicenseFile::Text(text),
        Err(error) if error.kind() == ErrorKind::NotFound => LicenseFile::Absent,
        Err(error) => LicenseFile::Unreadable(error.kind()),
    }
}

/// Replaces the licence file whole: a temporary file in the same folder,
/// synced and renamed over the old one, creating the folder when missing.
/// `tempfile` creates it readable by its owner only (0600 on Unix), and the
/// rename keeps that mode.
pub fn write_license_file_atomic(path: &Path, text: &str) -> io::Result<()> {
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    std::fs::create_dir_all(parent)?;
    let mut temp = tempfile::NamedTempFile::new_in(parent)?;
    temp.write_all(text.as_bytes())?;
    temp.as_file().sync_all()?;
    temp.persist(path).map_err(|e| e.error)?;
    Ok(())
}

/// Renames the licence file to `<name>.<unix_seconds>.bak` beside it and
/// returns the new path. Refuses with `AlreadyExists` when that name is taken.
pub fn move_aside(path: &Path, unix_seconds: u64) -> io::Result<PathBuf> {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(format!(".{unix_seconds}.bak"));
    let backup = path.with_file_name(name);
    // A hard link fails when `backup` exists, where a rename would replace it.
    std::fs::hard_link(path, &backup)?;
    std::fs::remove_file(path)?;
    Ok(backup)
}

/// Deletes the licence file.
pub fn delete_license_file(path: &Path) -> io::Result<()> {
    std::fs::remove_file(path)
}
