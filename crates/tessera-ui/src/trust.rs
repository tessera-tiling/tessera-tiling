// SPDX-License-Identifier: GPL-3.0-or-later
//! The plugin-trust rule that decides *where* the native code this process maps at run
//! time is read from, as values and a pure judgement: [`ProcessTrust`], [`FileFacts`],
//! [`judge`], [`Verified`] and [`TrustError`], plus [`verify`] (which opens the file through
//! an opener the caller injects). The composition root (`tessera-app`'s `platform::trust`)
//! reads the privilege of the process once and hands it down as a [`ProcessTrust`]; nothing
//! here calls the OS to read or open anything it was not given. [`report_path`] shows a
//! path in a refusal.
//!
//! A library is native code that runs with the user's rights the moment it is
//! mapped (its initializers run before anything else can be read), so *where* it
//! is read from is decided first:
//!
//! - A developer or test override of the location is ignored when the process
//!   crossed a privilege boundary ([`ProcessTrust::elevated`]), like the dynamic loader
//!   ignores `LD_PRELOAD` there.
//! - The file and every directory it is reached through (the one holding the link
//!   and the one holding the target) must not be writable by group or others, and
//!   must belong to root or to the user running Tessera ([`judge`]); the file must
//!   be a regular file. Symlinks are followed on purpose (packages ship
//!   `lib.so -> lib.so.1`) and the *resolved* file and directory are what is judged.
//! - The file is opened once and judged through that descriptor (`fstat`), so the
//!   caller can hand the loader [`Verified::file`] as `/proc/self/fd/<n>`: the
//!   inode that was checked is the inode that is mapped. Residual, stated plainly:
//!   a writer of the file or of its directory is excluded by the checks above, not
//!   by the descriptor; ancestors above those directories are not judged (a sticky
//!   `/tmp` is fine, a writable `$HOME` is the user's own); and without `/proc` the
//!   load fails closed.
//!
//! A `dlopen` of a *soname* is not checked here, and the dynamic loader's own
//! sanitising of its search path (`LD_LIBRARY_PATH`, `RUNPATH`) only applies to a process
//! the kernel marked as secure. An elevated process can lack that mark, so a caller whose
//! [`ProcessTrust::elevated`] is set must not hand a soname to `dlopen`: it resolves
//! it in fixed system directories itself and loads the verified file by descriptor
//! (`tessera-ui-adwaita`'s `plan_library`). Residual, stated plainly: the checks cover
//! the one file that is mapped. Its own `DT_NEEDED` dependencies, and the libraries the
//! binary resolved at start-up, are found by the dynamic loader under the process
//! environment: a hostile `LD_LIBRARY_PATH` or `RUNPATH` that survives (`sudo -E`,
//! `SETENV`, `env_keep`) still steers them, and neither the descriptor nor [`judge`]
//! can prevent it.

use std::fs::{File, Metadata};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use crate::plugin::{redact_home, sanitize_report};
use crate::provider::LocationFault;

/// What the composition root tells a loader about this process. It reads the privilege once
/// and hands it down, so a loader never probes the process itself.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ProcessTrust<'a> {
    /// The process crossed a privilege boundary. An override of a library location is
    /// ignored, and a soname is resolved in the system directories only.
    pub elevated: bool,
    /// The user who may own a trusted file or directory, as well as root ([`judge`]).
    pub user: u32,
    /// The home directory that a refusal shows as `~`.
    pub home: Option<&'a Path>,
}

impl ProcessTrust<'_> {
    /// The value when the root gave none: elevated, so only root's files are trusted.
    pub const FAIL_CLOSED: Self = Self {
        elevated: true,
        user: 0,
        home: None,
    };
}

/// What a file system object is, as far as the trust check cares.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FileKind {
    Regular,
    Directory,
    Other,
}

/// The facts of a file or directory that decide whether the loader trusts it. A value, so
/// the owner can be simulated without `chown`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FileFacts {
    pub kind: FileKind,
    /// `st_mode`; only the permission bits are read.
    pub mode: u32,
    /// `st_uid`.
    pub owner: u32,
}

/// Whether `facts` describe an object of the `expected` kind that only root or `user` can
/// change. Group- and world-writable are refused even with the sticky bit: a library
/// location is an install location, not a shared scratch directory.
///
/// # Errors
///
/// The [`LocationFault`] that makes the object untrustworthy.
pub fn judge(facts: &FileFacts, expected: FileKind, user: u32) -> Result<(), LocationFault> {
    if facts.kind != expected {
        Err(LocationFault::WrongKind)
    } else if facts.mode & 0o022 != 0 {
        Err(LocationFault::WritableByOthers)
    } else if facts.owner != 0 && facts.owner != user {
        Err(LocationFault::ForeignOwner)
    } else {
        Ok(())
    }
}

/// Why a verification refuses a path: typed, so each loader maps it to the refusal of its own
/// surface. The paths in it are already report text (home collapsed, control characters sanitized).
#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error)]
pub enum TrustError {
    /// Nothing is there (a dangling link included), with the file system's why.
    #[error("cannot find {path}: {error}")]
    Missing { path: String, error: String },
    /// The file, or a directory it is reached through, is not trusted (`fault`); it was
    /// not opened.
    #[error("unsafe location {path}: {fault:?} ({fault})")]
    Unsafe { path: String, fault: LocationFault },
    /// The file system refused to open the file.
    #[error("cannot open {path}: {error}")]
    CannotOpen { path: String, error: String },
}

/// A file that passed verification: the open descriptor the checks were made on and the
/// symlink-free path it was reached through.
#[derive(Debug)]
pub struct Verified {
    pub file: File,
    pub resolved: PathBuf,
}

/// `path` as a refusal may show it: the home directory collapsed to `~`, control and Bidi
/// characters sanitized.
#[must_use]
pub fn report_path(path: &Path, home: Option<&Path>) -> String {
    sanitize_report(&redact_home(path, home))
}

/// The facts `metadata` reports (of an opened descriptor, not of a path); `mode` and `owner`
/// are the permission bits and the owner id the platform reads from it.
fn facts_of(metadata: &Metadata, (mode, owner): (u32, u32)) -> FileFacts {
    let kind = if metadata.is_file() {
        FileKind::Regular
    } else if metadata.is_dir() {
        FileKind::Directory
    } else {
        FileKind::Other
    };
    FileFacts { kind, mode, owner }
}

/// Resolves `path` (symlinks followed), opens the file once with `open` and refuses it, or a
/// directory it is reached through, that `user` cannot trust ([`judge`]). Nothing is mapped:
/// the caller hands [`Verified::file`] to the loader as `/proc/self/fd/<n>` and keeps it open
/// for the life of the mapping.
///
/// `open` is the adapter's descriptor open of the already-resolved path. It must not follow a
/// symlink (the path is resolved, so a link there was planted meanwhile) and must not block on
/// a FIFO swapped in; this crate does not call the OS to open it. `mode_and_owner` reads the
/// permission bits and the owner id of a [`Metadata`], which only the platform exposes.
///
/// # Errors
///
/// [`TrustError::Missing`] when nothing is there (a dangling link included),
/// [`TrustError::Unsafe`] naming the offending object,
/// [`TrustError::CannotOpen`] when the file system refuses to open it.
pub fn verify(
    path: &Path,
    user: u32,
    home: Option<&Path>,
    open: impl FnOnce(&Path) -> std::io::Result<File>,
    mode_and_owner: impl Fn(&Metadata) -> (u32, u32),
) -> Result<Verified, TrustError> {
    let cannot_open = |error: std::io::Error| TrustError::CannotOpen {
        path: report_path(path, home),
        error: sanitize_report(&error.to_string()),
    };
    let resolved = std::fs::canonicalize(path).map_err(|error| {
        if error.kind() == ErrorKind::NotFound {
            TrustError::Missing {
                path: report_path(path, home),
                error: sanitize_report(&error.to_string()),
            }
        } else {
            cannot_open(error)
        }
    })?;
    let refuse = |at: &Path, fault| TrustError::Unsafe {
        path: report_path(at, home),
        fault,
    };

    // The directory the link lives in, then the one the target lives in: whoever can write
    // either can swap the file.
    let mut directories: Vec<&Path> = Vec::with_capacity(2);
    if let Some(parent) = path.parent() {
        let dir = if parent.as_os_str().is_empty() {
            Path::new(".")
        } else {
            parent
        };
        directories.push(dir);
    }
    if let Some(real_parent) = resolved.parent() {
        let dir = if real_parent.as_os_str().is_empty() {
            Path::new(".")
        } else {
            real_parent
        };
        if !directories.contains(&dir) {
            directories.push(dir);
        }
    }
    for directory in directories {
        let metadata = std::fs::metadata(directory).map_err(cannot_open)?;
        judge(
            &facts_of(&metadata, mode_and_owner(&metadata)),
            FileKind::Directory,
            user,
        )
        .map_err(|fault| refuse(directory, fault))?;
    }

    let file = open(&resolved).map_err(cannot_open)?;
    let metadata = file.metadata().map_err(cannot_open)?;
    judge(
        &facts_of(&metadata, mode_and_owner(&metadata)),
        FileKind::Regular,
        user,
    )
    .map_err(|fault| refuse(&resolved, fault))?;
    Ok(Verified { file, resolved })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn judge_evaluates_facts() {
        let user = 1000;
        let ok_root = FileFacts {
            kind: FileKind::Regular,
            mode: 0o755,
            owner: 0,
        };
        let ok_user = FileFacts {
            kind: FileKind::Regular,
            mode: 0o644,
            owner: user,
        };
        assert!(judge(&ok_root, FileKind::Regular, user).is_ok());
        assert!(judge(&ok_user, FileKind::Regular, user).is_ok());

        let group_writable = FileFacts {
            kind: FileKind::Regular,
            mode: 0o775,
            owner: user,
        };
        assert_eq!(
            judge(&group_writable, FileKind::Regular, user),
            Err(LocationFault::WritableByOthers)
        );

        let world_writable = FileFacts {
            kind: FileKind::Regular,
            mode: 0o777,
            owner: user,
        };
        assert_eq!(
            judge(&world_writable, FileKind::Regular, user),
            Err(LocationFault::WritableByOthers)
        );

        let foreign = FileFacts {
            kind: FileKind::Regular,
            mode: 0o644,
            owner: 2000,
        };
        assert_eq!(
            judge(&foreign, FileKind::Regular, user),
            Err(LocationFault::ForeignOwner)
        );

        let wrong_kind = FileFacts {
            kind: FileKind::Directory,
            mode: 0o755,
            owner: user,
        };
        assert_eq!(
            judge(&wrong_kind, FileKind::Regular, user),
            Err(LocationFault::WrongKind)
        );
    }

    #[test]
    fn judge_reports_the_wrong_kind_before_the_permissions() {
        let facts = FileFacts {
            kind: FileKind::Other,
            mode: 0o777,
            owner: 2000,
        };
        assert_eq!(
            judge(&facts, FileKind::Regular, 1000),
            Err(LocationFault::WrongKind)
        );
        let writable_foreign = FileFacts {
            kind: FileKind::Directory,
            mode: 0o1777,
            owner: 2000,
        };
        assert_eq!(
            judge(&writable_foreign, FileKind::Directory, 1000),
            Err(LocationFault::WritableByOthers)
        );
    }

    #[test]
    fn report_path_collapses_home_and_sanitizes_control_characters() {
        // The temp dir is absolute on every host (`/home/alice` has no drive on Windows).
        let home = std::env::temp_dir().join("alice");
        assert_eq!(
            report_path(&home.join("lib").join("a.so"), Some(&home)),
            format!("~{0}lib{0}a.so", std::path::MAIN_SEPARATOR)
        );
        assert!(!report_path(Path::new("/opt/\u{1b}[31mx"), None).contains('\u{1b}'));
    }

    #[test]
    fn verify_judges_what_the_adapter_reads_and_opens() {
        let dir = tempfile::tempdir().expect("temp dir");
        let path = dir.path().join("lib.so");
        std::fs::write(&path, b"x").expect("write");
        let open = |resolved: &Path| File::open(resolved);

        // The adapter's owner read decides: directories are the user's, the file is foreign.
        let owner_of = |metadata: &Metadata| (0o644, if metadata.is_file() { 2000 } else { 1000 });
        match verify(&path, 1000, None, open, owner_of) {
            Err(TrustError::Unsafe { fault, .. }) => assert_eq!(fault, LocationFault::ForeignOwner),
            other => panic!("expected a foreign owner refusal, got {other:?}"),
        }
        let own = |_: &Metadata| (0o644, 1000);
        assert!(verify(&path, 1000, None, open, own).is_ok());

        // The adapter's open decides whether the file can be read at all.
        let refused = |_: &Path| Err(std::io::Error::from(std::io::ErrorKind::PermissionDenied));
        assert!(matches!(
            verify(&path, 1000, None, refused, own),
            Err(TrustError::CannotOpen { .. })
        ));
        assert!(matches!(
            verify(&dir.path().join("none.so"), 1000, None, open, own),
            Err(TrustError::Missing { .. })
        ));
    }
}
