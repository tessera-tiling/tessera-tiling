// SPDX-License-Identifier: GPL-3.0-or-later
//! A save that fails reports `ConfigError::Save` and leaves everything on disk
//! as it was: the previous file byte-identical, no partial file, no leftover
//! temporary file. One matrix over the causes, one invariant.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::support::TempDir;
use tessera_config::{AppConfig, ConfigError, save_config};
use tessera_core::layout::LayoutId;

/// Every entry under `root` (relative path) with its bytes (`None`: a directory).
fn snapshot(root: &Path) -> BTreeMap<PathBuf, Option<Vec<u8>>> {
    fn walk(root: &Path, dir: &Path, out: &mut BTreeMap<PathBuf, Option<Vec<u8>>>) {
        for entry in fs::read_dir(dir).expect("list directory") {
            let path = entry.expect("entry").path();
            let relative = path.strip_prefix(root).expect("under root").to_path_buf();
            if path.is_dir() {
                out.insert(relative, None);
                walk(root, &path, out);
            } else {
                out.insert(relative, Some(fs::read(&path).expect("read file")));
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(root, root, &mut out);
    out
}

fn changed_config() -> AppConfig {
    AppConfig {
        layouts: vec![LayoutId::Column],
        window_margins: true,
        window_margin_size: 99,
        ..AppConfig::default()
    }
}

/// Saves into `target`, checks the failure names `target` and the tree is
/// untouched; returns the I/O cause for a kind assertion.
fn assert_failed_save_changes_nothing(dir: &TempDir, target: &Path) -> io::ErrorKind {
    let before = snapshot(&dir.path);
    let error = save_config(target, &changed_config()).expect_err("the save must fail");
    assert_eq!(error.message_id().as_str(), "error-config-save-failed");
    let ConfigError::Save { path, source } = &error else {
        panic!("expected ConfigError::Save, got {error:?}");
    };
    // Compare the part below the temporary directory: macOS reports `/private/var`
    // for `/var`.
    let requested = target
        .strip_prefix(&dir.path)
        .expect("target under the directory");
    assert!(
        path.ends_with(requested),
        "the error names {path:?}, not the requested {target:?}"
    );
    let kind = source.kind();
    // Restore before asserting so a failure still lets the directory be removed.
    #[cfg(unix)]
    make_writable(&dir.path);
    assert_eq!(
        snapshot(&dir.path),
        before,
        "a failed save changed the disk"
    );
    kind
}

#[cfg(unix)]
fn make_writable(directory: &Path) {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(directory, fs::Permissions::from_mode(0o755)).expect("restore mode");
}

#[test]
fn a_directory_in_place_of_the_file() {
    let dir = TempDir::new("save-failure-directory");
    let target = dir.join("config.yml");
    fs::create_dir(&target).expect("create blocker directory");
    fs::write(target.join("sentinel"), b"precious data").expect("write sentinel");
    assert_failed_save_changes_nothing(&dir, &target);
}

#[test]
fn a_parent_that_is_a_regular_file() {
    let dir = TempDir::new("save-failure-parent-file");
    let blocker = dir.join("not_a_directory");
    fs::write(&blocker, b"content").expect("write blocker");
    assert_failed_save_changes_nothing(&dir, &blocker.join("sub").join("config.yml"));
}

#[test]
fn an_empty_path() {
    let error = save_config(Path::new(""), &AppConfig::default()).expect_err("no file name");
    assert!(
        matches!(error, ConfigError::Save { ref path, ref source }
            if path.as_os_str().is_empty() && source.kind() == io::ErrorKind::InvalidInput),
        "{error:?}"
    );
}

#[cfg(unix)]
mod read_only_directory {
    use super::*;
    use crate::support::can_write_ignoring_permissions;
    use std::os::unix::fs::PermissionsExt;

    fn lock(directory: &Path) -> bool {
        assert!(
            !can_write_ignoring_permissions(directory),
            "the read-only directory cases need a non-root user: root ignores the 0o555 mode"
        );
        fs::set_permissions(directory, fs::Permissions::from_mode(0o555)).expect("lock");
        true
    }

    #[test]
    fn over_an_existing_file() {
        let dir = TempDir::new("save-failure-ro-existing");
        let target = dir.join("config.yml");
        save_config(&target, &AppConfig::default()).expect("seed configuration");
        if lock(&dir.path) {
            let kind = assert_failed_save_changes_nothing(&dir, &target);
            assert_eq!(kind, io::ErrorKind::PermissionDenied);
        }
    }

    #[test]
    fn to_a_new_path() {
        let dir = TempDir::new("save-failure-ro-new");
        if lock(&dir.path) {
            let kind = assert_failed_save_changes_nothing(&dir, &dir.join("new_config.yml"));
            assert_eq!(kind, io::ErrorKind::PermissionDenied);
        }
    }

    #[test]
    fn below_a_missing_directory() {
        let dir = TempDir::new("save-failure-ro-nested");
        if lock(&dir.path) {
            let kind = assert_failed_save_changes_nothing(
                &dir,
                &dir.join("a").join("b").join("config.yml"),
            );
            assert_eq!(kind, io::ErrorKind::PermissionDenied);
        }
    }
}

/// On Windows the read-only attribute of the target blocks the replace, so the
/// write fails after the temporary file was written and the old file survives.
#[cfg(windows)]
#[test]
// Clearing the read-only attribute is the only way to make the file writable
// again on Windows, where the attribute is not a permission bit.
#[allow(clippy::permissions_set_readonly_false)]
fn a_read_only_file_on_windows() {
    let dir = TempDir::new("save-failure-windows-read-only");
    let target = dir.join("config.yml");
    fs::write(&target, b"window-max-count: 3\n").expect("seed configuration");
    let mut permissions = fs::metadata(&target).expect("metadata").permissions();
    permissions.set_readonly(true);
    fs::set_permissions(&target, permissions).expect("make file read-only");

    assert_failed_save_changes_nothing(&dir, &target);

    let mut permissions = fs::metadata(&target).expect("metadata").permissions();
    permissions.set_readonly(false);
    fs::set_permissions(&target, permissions).expect("make file writable");
    save_config(&target, &changed_config()).expect("save succeeds on a writable target");
}

#[test]
fn a_failed_save_keeps_the_line_endings_of_the_file() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("tessera.yml");
    let before = super::preserve_save_safety::file_with_an_alias_in_a_sequence("\r\n");
    fs::write(&path, &before).unwrap();

    let error = super::preserve_save_safety::save_that_cannot_be_edited_in_place(&path);

    assert!(
        matches!(error, ConfigError::NotEditableInPlace),
        "expected a not-editable refusal, got {error:?}"
    );
    let after = fs::read(&path).expect("re-read the file");
    assert_eq!(
        after,
        before.as_bytes(),
        "the file must stay byte-identical"
    );
    assert!(
        after.windows(2).any(|pair| pair == b"\r\n"),
        "the CRLF line endings must survive"
    );
    assert!(
        after
            .iter()
            .enumerate()
            .all(|(index, byte)| *byte != b'\n' || index > 0 && after[index - 1] == b'\r'),
        "no line may lose its carriage return"
    );
}
