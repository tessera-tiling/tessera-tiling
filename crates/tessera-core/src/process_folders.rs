// SPDX-License-Identifier: GPL-3.0-or-later
//! The folders a process keeps in the temporary directory while it runs, for a toolkit that takes
//! an icon by path. The process that made a folder holds a lock on a file in it, so another one
//! can tell a folder in use from one that a killed process left.

use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

/// The file whose lock says that the process of the folder runs.
const LOCK: &str = "lock";

struct Folder {
    path: PathBuf,
    /// Held for as long as the process runs.
    lock: File,
}

static OWN: Mutex<Vec<Folder>> = Mutex::new(Vec::new());

/// Makes a folder of this process under the temporary directory, named after `prefix`, and
/// removes the ones that processes that no longer run left there.
///
/// # Errors
///
/// The folder or its lock could not be made.
pub fn create(prefix: &str) -> io::Result<PathBuf> {
    let folder = create_in(&std::env::temp_dir(), prefix)?;
    let path = folder.path.clone();
    OWN.lock()
        .unwrap_or_else(PoisonError::into_inner)
        .push(folder);
    Ok(path)
}

/// Removes the folders of this process, as it ends. What cannot be removed stays for the next
/// process that calls [`create`].
pub fn remove_own() {
    for Folder { path, lock } in OWN.lock().unwrap_or_else(PoisonError::into_inner).drain(..) {
        // Windows removes no file with a lock on it.
        drop(lock);
        let _ = remove(&path);
    }
}

fn create_in(root: &Path, prefix: &str) -> io::Result<Folder> {
    let pid = std::process::id();
    // A name can be taken: a process of another container has its own ids.
    let path = (0..100)
        .map(|turn| root.join(format!("{prefix}{pid}-{turn}")))
        .find_map(|path| match fs::create_dir(&path) {
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => None,
            made => Some(made.map(|()| path)),
        })
        .unwrap_or_else(|| Err(io::ErrorKind::AlreadyExists.into()))?;
    // The lock gets its name once it is held: nobody finds it free while this process runs.
    let unnamed = path.join("lock.new");
    let lock = File::create_new(&unnamed)?;
    lock.try_lock()?;
    fs::rename(unnamed, path.join(LOCK))?;
    remove_left(root, prefix, &fs::symlink_metadata(&path)?);
    Ok(Folder { path, lock })
}

/// Removes the folders of `prefix` in `root` whose lock nobody holds. One with a name that
/// [`create_in`] does not give, or without a lock, is not from here, or its process is making it
/// now. The directory may be shared: a link, or a folder of another user than the one of `own`,
/// stays.
fn remove_left(root: &Path, prefix: &str, own: &fs::Metadata) {
    let Ok(entries) = fs::read_dir(root) else {
        return;
    };
    for entry in entries.flatten() {
        if is_given_name(&entry.file_name().to_string_lossy(), prefix)
            && let path = entry.path()
            && fs::symlink_metadata(&path)
                .is_ok_and(|found| found.is_dir() && same_owner(&found, own))
            && File::open(path.join(LOCK)).is_ok_and(|lock| lock.try_lock().is_ok())
        {
            let _ = remove(&path);
        }
    }
}

/// Whether `name` is `prefix`, the number of a process, a dash and a number.
fn is_given_name(name: &str, prefix: &str) -> bool {
    let number = |part: &str| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit());
    name.strip_prefix(prefix)
        .and_then(|rest| rest.split_once('-'))
        .is_some_and(|(process, turn)| number(process) && number(turn))
}

#[cfg(unix)]
fn same_owner(found: &fs::Metadata, own: &fs::Metadata) -> bool {
    use std::os::unix::fs::MetadataExt as _;
    found.uid() == own.uid()
}

/// The temporary directory of Windows belongs to one user.
#[cfg(not(unix))]
const fn same_owner(_: &fs::Metadata, _: &fs::Metadata) -> bool {
    true
}

/// Removes the folder `path`, its lock last: a folder that is only half removed is found again.
fn remove(path: &Path) -> io::Result<()> {
    for entry in fs::read_dir(path)? {
        let entry = entry?;
        if entry.file_name() == LOCK {
            continue;
        }
        if entry.file_type()?.is_dir() {
            fs::remove_dir_all(entry.path())?;
        } else {
            fs::remove_file(entry.path())?;
        }
    }
    fs::remove_dir_all(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    const PREFIX: &str = "tessera-test-";

    fn folders(root: &Path) -> Vec<PathBuf> {
        let entries = fs::read_dir(root).expect("the root is read");
        entries
            .map(|entry| entry.expect("an entry").path())
            .collect()
    }

    #[test]
    fn a_folder_in_use_stays_and_one_left_behind_goes() {
        let root = tempfile::tempdir().expect("a root");
        let live = create_in(root.path(), PREFIX).expect("a folder");
        let left = create_in(root.path(), PREFIX).expect("a second folder");
        fs::create_dir(left.path.join("icons")).expect("a folder in it");
        fs::write(left.path.join("icons/a.svg"), "a").expect("a file in it");
        let left = {
            drop(left.lock);
            left.path
        };
        let new = create_in(root.path(), PREFIX).expect("a third folder");
        assert!(
            !left.join("icons").exists(),
            "the folder left behind is gone"
        );
        let mut there = folders(root.path());
        there.sort();
        let mut expected = [live.path, new.path];
        expected.sort();
        assert_eq!(there, expected);
    }

    #[test]
    fn what_this_module_did_not_make_stays() {
        let root = tempfile::tempdir().expect("a root");
        for name in ["tessera-test-old", "another-1"] {
            fs::create_dir(root.path().join(name)).expect("a folder");
        }
        fs::write(root.path().join("another-1").join(LOCK), "").expect("a lock");
        let similar = ["notes", "1", "1-", "-1", "1-0-notes", "+1-0"];
        for name in similar {
            let folder = root.path().join(format!("{PREFIX}{name}"));
            fs::create_dir(&folder).expect("a folder with a similar name");
            fs::write(folder.join(LOCK), "").expect("a file with the name of the lock");
        }
        create_in(root.path(), PREFIX).expect("a folder");
        for name in similar {
            let folder = root.path().join(format!("{PREFIX}{name}"));
            assert!(folder.join(LOCK).exists(), "{name}");
        }
        assert!(root.path().join("tessera-test-old").exists());
        assert!(root.path().join("another-1").exists());
    }

    /// Anybody can write in a shared temporary directory: a link there never leads the removal
    /// to a folder elsewhere.
    #[cfg(unix)]
    #[test]
    fn a_link_to_another_folder_is_not_followed() {
        let root = tempfile::tempdir().expect("a root");
        let elsewhere = tempfile::tempdir().expect("a folder elsewhere");
        for name in [LOCK, "document"] {
            fs::write(elsewhere.path().join(name), "").expect("a file");
        }
        std::os::unix::fs::symlink(elsewhere.path(), root.path().join("tessera-test-1-0"))
            .expect("a link");
        create_in(root.path(), PREFIX).expect("a folder");
        assert!(elsewhere.path().join("document").exists());
    }

    #[test]
    fn a_missing_parent_is_not_a_name_collision() {
        let root = tempfile::tempdir().unwrap();
        let prefix = root.path().join("missing/child-");
        let error = create(prefix.to_str().unwrap()).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::NotFound);
    }

    #[cfg(unix)]
    #[test]
    fn stale_folders_are_cleaned_only_for_their_owner() {
        use std::os::unix::fs::MetadataExt as _;
        let root = tempfile::tempdir().unwrap();
        let left = root.path().join("tessera-test-1-0");
        fs::create_dir(&left).unwrap();
        fs::write(left.join(LOCK), "").unwrap();
        let owner = fs::metadata(root.path()).unwrap();
        // Model the other caller with filesystem metadata, without changing user IDs.
        let other = fs::metadata("/").unwrap();
        if owner.uid() != other.uid() {
            remove_left(root.path(), PREFIX, &other);
            assert!(left.exists());
        }
        remove_left(root.path(), PREFIX, &owner);
        assert!(!left.exists());
    }

    #[test]
    fn the_process_removes_its_folder_as_it_ends() {
        let path = create(PREFIX).expect("a folder");
        assert!(path.is_dir());
        fs::write(path.join("a.ico"), "a").expect("a file in it");
        remove_own();
        assert!(!path.exists());
    }

    #[cfg(unix)]
    #[test]
    fn an_interrupted_cleanup_leaves_the_lock_for_the_next_process() {
        use std::os::unix::fs::PermissionsExt as _;
        let root = tempfile::tempdir().unwrap();
        let folder = create_in(root.path(), PREFIX).unwrap();
        drop(folder.lock);
        let blocked = folder.path.join("icons");
        fs::create_dir(&blocked).unwrap();
        fs::write(blocked.join("item"), "icon").unwrap();
        fs::set_permissions(&blocked, fs::Permissions::from_mode(0o500)).unwrap();
        if remove(&folder.path).is_err() {
            fs::set_permissions(&blocked, fs::Permissions::from_mode(0o700)).unwrap();
            assert!(folder.path.join(LOCK).exists());
            let _next = create_in(root.path(), PREFIX).unwrap();
            assert!(!folder.path.exists());
        }
    }
}
