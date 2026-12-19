// SPDX-License-Identifier: GPL-3.0-or-later
//! Crash-safe file replacement shared by the service commands and the GNOME extension install.

use std::io::Write;
use std::path::Path;

/// Writes `bytes` to `path` atomically inside its own directory: a synced temp file in the
/// same directory, then persisted over the target, so a crash never leaves a partial file.
///
/// `mode` sets the permission bits (the temp file's own 0600 when `None`). `overwrite` is false
/// when the file must not exist yet, so one created between the check and the write is never
/// clobbered.
pub fn write_atomically(
    path: &Path,
    bytes: &[u8],
    mode: Option<u32>,
    overwrite: bool,
) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let parent = path
        .parent()
        .ok_or_else(|| std::io::Error::from(std::io::ErrorKind::InvalidInput))?;
    std::fs::create_dir_all(parent)?;
    let mut temporary = tempfile::NamedTempFile::new_in(parent)?;
    temporary.write_all(bytes)?;
    temporary.as_file().sync_all()?;
    if let Some(mode) = mode {
        temporary
            .as_file()
            .set_permissions(std::fs::Permissions::from_mode(mode))?;
    }
    if overwrite {
        temporary.persist(path).map_err(|error| error.error)?;
    } else {
        temporary
            .persist_noclobber(path)
            .map_err(|error| error.error)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::PermissionsExt;

    use super::write_atomically;

    #[test]
    fn atomic_write_replaces_existing_file_and_cleans_tempfile() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config");
        std::fs::write(&path, b"old").unwrap();

        write_atomically(&path, b"new", None, true).unwrap();

        assert_eq!(std::fs::read(&path).unwrap(), b"new");
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
    }

    #[test]
    fn atomic_write_failure_preserves_parent_bytes_and_cleans_tempfile() {
        let dir = tempfile::tempdir().unwrap();
        let parent = dir.path().join("blocked");
        std::fs::write(&parent, b"precious").unwrap();

        assert!(write_atomically(&parent.join("config"), b"new", None, true).is_err());
        assert_eq!(std::fs::read(&parent).unwrap(), b"precious");
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
    }

    #[test]
    fn atomic_write_applies_the_requested_mode_over_the_private_default() {
        let dir = tempfile::tempdir().unwrap();
        let private = dir.path().join("private");
        let shared = dir.path().join("shared");

        write_atomically(&private, b"data", None, false).unwrap();
        write_atomically(&shared, b"data", Some(0o644), false).unwrap();

        let mode =
            |path: &std::path::Path| std::fs::metadata(path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&private), 0o600);
        assert_eq!(mode(&shared), 0o644);
    }
}
