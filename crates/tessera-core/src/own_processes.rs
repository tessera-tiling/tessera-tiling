// SPDX-License-Identifier: GPL-3.0-or-later
//! The helper processes Tessera itself spawns (the preferences window process of a
//! layer-shell session). Their windows are Tessera's own and are never tiled, like those of
//! the daemon's own pid. A process started outside the daemon (a terminal, a launcher) that runs
//! the same executable is own too: [`runs_own_executable`].

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

static CHILDREN: Mutex<Option<HashSet<u32>>> = Mutex::new(None);

fn with_set<R>(f: impl FnOnce(&mut HashSet<u32>) -> R) -> R {
    let mut guard = CHILDREN.lock().unwrap_or_else(PoisonError::into_inner);
    f(guard.get_or_insert_with(HashSet::new))
}

/// Records a live helper process of Tessera.
pub fn register(pid: u32) {
    with_set(|set| set.insert(pid));
}

/// Forgets a helper that exited, so a reused pid is not mistaken for it.
pub fn forget(pid: u32) {
    with_set(|set| set.remove(&pid));
}

/// Whether `pid` is a registered helper process.
#[must_use]
pub fn contains(pid: u32) -> bool {
    with_set(|set| set.contains(&pid))
}

/// The executable of `pid` where `/proc` names it (Linux); macOS and Windows adapters pass
/// their own lookup to [`runs_own_executable`].
#[must_use]
pub fn proc_executable(pid: u32) -> Option<PathBuf> {
    std::fs::read_link(format!("/proc/{pid}/exe")).ok()
}

fn same_file(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(a), Ok(b)) => a == b,
        _ => a == b,
    }
}

/// Whether `pid` runs the executable of this process, as `executable_of` names it. A deleted
/// binary (`... (deleted)` after an update) never matches.
pub fn runs_own_executable(pid: u32, executable_of: impl FnOnce(u32) -> Option<PathBuf>) -> bool {
    let (Some(theirs), Ok(ours)) = (executable_of(pid), std::env::current_exe()) else {
        return false;
    };
    same_file(&theirs, &ours)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    #[test]
    fn an_alias_of_the_current_executable_is_ours() {
        let root = tempfile::tempdir().unwrap();
        let alias = root.path().join("alias");
        std::os::unix::fs::symlink(std::env::current_exe().unwrap(), &alias).unwrap();
        assert!(runs_own_executable(7, |_| Some(alias)));
    }

    #[test]
    fn a_registered_helper_is_own_until_forgotten() {
        register(4_000_001);
        assert!(contains(4_000_001));
        forget(4_000_001);
        assert!(!contains(4_000_001));
    }

    #[test]
    fn a_process_of_this_executable_is_own_another_is_not() {
        let ours = std::env::current_exe().unwrap();
        assert!(runs_own_executable(7, |_| Some(ours.clone())));
        assert!(!runs_own_executable(7, |_| Some(PathBuf::from("/bin/sh"))));
        assert!(!runs_own_executable(7, |_| None));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn proc_names_this_process_executable() {
        assert!(runs_own_executable(std::process::id(), proc_executable));
    }
}
