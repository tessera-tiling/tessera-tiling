// SPDX-License-Identifier: GPL-3.0-or-later
use std::io;
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt};
use std::path::Path;

pub(super) fn prepare(path: &Path) -> io::Result<()> {
    let parent = path.parent().ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            "notification picture directory has no parent",
        )
    })?;
    std::fs::create_dir_all(parent)?;
    match std::fs::DirBuilder::new().mode(0o700).create(path) {
        Ok(()) => {}
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
        Err(error) => return Err(error),
    }
    let metadata = std::fs::symlink_metadata(path)?;
    // SAFETY: geteuid has no arguments and has no side effects.
    let owner = unsafe { libc::geteuid() };
    if !metadata.is_dir() || metadata.uid() != owner || metadata.mode() & 0o777 != 0o700 {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "notification picture directory is not private",
        ));
    }
    Ok(())
}

pub(super) fn create(path: &Path) -> io::Result<std::fs::File> {
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)
}

pub(super) fn is_regular(entry: &std::fs::DirEntry) -> io::Result<bool> {
    Ok(entry.file_type()?.is_file())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::{PermissionsExt, symlink};

    #[test]
    fn picture_directory_is_private_and_rejects_links() {
        let root = tempfile::tempdir().unwrap();
        let directory = root.path().join("pictures");
        prepare(&directory).unwrap();
        assert_eq!(
            std::fs::metadata(&directory).unwrap().permissions().mode() & 0o777,
            0o700
        );
        let link = root.path().join("link");
        symlink(&directory, &link).unwrap();
        assert_eq!(
            prepare(&link).unwrap_err().kind(),
            io::ErrorKind::PermissionDenied
        );
    }

    #[test]
    fn cleanup_keeps_newer_files_and_matching_symlinks() {
        let root = tempfile::tempdir().unwrap();
        let directory = root.path().join("pictures");
        let store = tessera_ui::notification::PictureAssets::new(directory.clone());
        let old = store.write(b"old", 100, prepare, create).unwrap();
        let newer = store.write(b"new", 200, prepare, create).unwrap();
        let link = directory.join("tessera-picture-100-123-456.png");
        symlink(&newer, &link).unwrap();
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs();
        store.cleanup(now + 150, is_regular).unwrap();
        assert!(!old.exists());
        assert_eq!(std::fs::read(newer).unwrap(), b"new");
        assert!(link.symlink_metadata().is_ok());
    }
}
