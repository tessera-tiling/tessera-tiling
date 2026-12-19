// SPDX-License-Identifier: GPL-3.0-or-later
//! The advisory file lock behind the macOS single-instance guard, kept
//! platform-neutral so its decisions run in the Linux test suite.

use std::fs::{File, OpenOptions, TryLockError};
use std::io;
use std::path::Path;

/// The exclusive lock this process holds on the instance file.
///
/// Dropping the guard releases the lock explicitly. Closing the descriptor
/// alone is not enough: an advisory lock belongs to the open file
/// description, and a sibling process that forked while the lock was held
/// keeps a copy of that description alive, so the lock would outlive the
/// guard until the copy is closed. An explicit unlock frees the path no
/// matter who still holds a duplicate.
pub(super) struct InstanceLock(File);

impl Drop for InstanceLock {
    fn drop(&mut self) {
        let _ = self.0.unlock();
    }
}

/// The file beside `path` that holds the holder's pid. Windows locks the bytes of the locked
/// file against every other handle, so a reader of the lock file itself gets os error 33.
fn pid_path(path: &Path) -> std::path::PathBuf {
    path.with_extension("pid")
}

/// Takes an exclusive lock on `path`, creating the file if needed.
///
/// `Some(lock)` means this process is the instance: the lock lasts as long as
/// the returned guard stays alive, so the caller keeps it for the process
/// life. `None` means another process holds it.
pub(super) fn lock_file(path: &Path) -> io::Result<Option<InstanceLock>> {
    let file = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(path)?;
    match file.try_lock() {
        Ok(()) => {
            // The pid lets `tessera service reload` signal the instance.
            std::fs::write(pid_path(path), std::process::id().to_string())?;
            Ok(Some(InstanceLock(file)))
        }
        Err(TryLockError::WouldBlock) => Ok(None),
        Err(TryLockError::Error(error)) => Err(error),
    }
}

/// The pid the lock holder recorded; `None` when nothing holds the lock.
/// A free lock is taken for the check and released at once.
pub(super) fn running_pid(path: &Path) -> io::Result<Option<u32>> {
    let file = match File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
    };
    match file.try_lock() {
        Ok(()) => {
            let _ = file.unlock();
            Ok(None)
        }
        Err(TryLockError::WouldBlock) => std::fs::read_to_string(pid_path(path))?
            .trim()
            .parse()
            .map(Some)
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error)),
        Err(TryLockError::Error(error)) => Err(error),
    }
}

/// `tessera service reload`: hands the running instance's pid to `send`.
pub(super) fn reload_with(
    path: &Path,
    send: impl FnOnce(u32) -> io::Result<()>,
) -> Result<(), crate::AppError> {
    let failure = |error: io::Error| {
        crate::AppError::with_detail(crate::message_ids::LIFECYCLE, error.to_string())
    };
    let pid = running_pid(path)
        .map_err(failure)?
        .ok_or_else(|| crate::AppError::new(crate::message_ids::SERVICE_NOT_RUNNING))?;
    send(pid).map_err(failure)
}

#[cfg(test)]
mod tests {
    use super::{lock_file, reload_with, running_pid};

    #[test]
    fn second_claim_loses_until_the_first_is_dropped() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("instance.lock");

        let first = lock_file(&path).unwrap();
        assert!(first.is_some(), "the first claim owns the instance");
        assert!(
            lock_file(&path).unwrap().is_none(),
            "the second claim is refused"
        );

        drop(first);
        assert!(
            lock_file(&path).unwrap().is_some(),
            "the lock is released on drop"
        );
    }

    #[test]
    fn the_holder_records_its_pid_and_reload_hands_it_to_the_sender() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("instance.lock");
        let held = lock_file(&path).unwrap();
        assert_eq!(running_pid(&path).unwrap(), Some(std::process::id()));
        let mut sent = None;
        reload_with(&path, |pid| {
            sent = Some(pid);
            Ok(())
        })
        .unwrap();
        assert_eq!(sent, Some(std::process::id()));
        drop(held);
    }

    #[test]
    fn reload_without_a_holder_says_not_running_and_sends_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("instance.lock");
        let send = |_| panic!("no instance to signal");
        for case in [false, true] {
            if case {
                drop(lock_file(&path).unwrap());
            }
            let error = reload_with(&path, send).unwrap_err();
            assert_eq!(error.message_id(), crate::message_ids::SERVICE_NOT_RUNNING);
        }
    }

    #[test]
    fn unopenable_path_is_an_error_not_a_claim() {
        let dir = tempfile::tempdir().unwrap();
        assert!(lock_file(&dir.path().join("missing").join("x.lock")).is_err());
    }
}
