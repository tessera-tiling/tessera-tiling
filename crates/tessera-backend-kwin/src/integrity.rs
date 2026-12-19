// SPDX-License-Identifier: GPL-3.0-or-later
//! Read-only comparison of the installed KWin script with the one this build ships.
//!
//! Tessera never installs or loads the script: a copy that differs from the shipped bytes is
//! reported as drift, with both SHA-256 digests.

use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};
use tessera_backend::DegradedReason;

use crate::package::MAIN_SCRIPT;
use crate::protocol::SCRIPT_PLUGIN_ID;

/// Lowercase hex SHA-256 of `bytes`.
fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Largest installed `main.js` that is read: the shipped one is ~19 KiB, so 1 MiB leaves ~50x
/// headroom for a locally edited copy while keeping a device or a huge file from growing memory.
const MAX_INSTALLED_BYTES: usize = 1 << 20;

/// Where KWin keeps the installed script's `main.js` under the user data directory
/// (`$XDG_DATA_HOME`): `kwin/scripts/<id>/contents/code/main.js`.
pub fn installed_main_js(data_home: &Path) -> PathBuf {
    data_home
        .join("kwin/scripts")
        .join(SCRIPT_PLUGIN_ID)
        .join("contents")
        .join(MAIN_SCRIPT)
}

/// What a read-only look at the installed script found.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ScriptInstall {
    /// Byte-identical to the shipped script.
    Matches,
    /// Nothing installed at the expected path.
    Missing,
    /// Installed, but not the shipped bytes (edited, or left over from another version).
    Drifted { expected: String, actual: String },
    /// The path exists and cannot be read; `detail` is the technical cause.
    Unreadable { detail: String },
}

impl ScriptInstall {
    /// The typed degradation to report, for drift only: a missing script is the
    /// `IntegrationAbsent` refusal of the probe, an unreadable one is not known to differ.
    pub fn degraded_reason(&self) -> Option<DegradedReason> {
        matches!(self, Self::Drifted { .. }).then_some(DegradedReason::IntegrationDrifted {
            kind: tessera_backend::IntegrationKind::CompositorScript,
        })
    }
}

/// Compares the installed script at `installed` with `shipped` byte for byte; drift reports both
/// SHA-256 digests. Only reads: it never installs, loads, enables or rewrites anything in the
/// user's session.
pub fn inspect_installed(installed: &Path, shipped: &[u8]) -> ScriptInstall {
    match read_installed(installed) {
        Ok(bytes) if bytes == shipped => ScriptInstall::Matches,
        Ok(bytes) => ScriptInstall::Drifted {
            expected: sha256_hex(shipped),
            actual: sha256_hex(&bytes),
        },
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => ScriptInstall::Missing,
        Err(error) => ScriptInstall::Unreadable {
            detail: error.to_string(),
        },
    }
}

/// Reads a regular file of at most [`MAX_INSTALLED_BYTES`]. `O_NONBLOCK` keeps a FIFO from parking
/// startup in `open`; the `fstat` then refuses it (and devices, directories). Symlinks are still
/// followed, so a script installed through a link keeps working.
fn read_installed(path: &Path) -> std::io::Result<Vec<u8>> {
    use std::io::Read;
    let file = {
        use rustix::fs::{Mode, OFlags};
        std::fs::File::from(rustix::fs::open(
            path,
            OFlags::RDONLY | OFlags::NONBLOCK | OFlags::CLOEXEC,
            Mode::empty(),
        )?)
    };
    let invalid = |why| std::io::Error::new(std::io::ErrorKind::InvalidInput, why);
    if !file.metadata()?.is_file() {
        return Err(invalid("not a regular file"));
    }
    let mut bytes = Vec::new();
    file.take(MAX_INSTALLED_BYTES as u64 + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() > MAX_INSTALLED_BYTES {
        return Err(invalid("larger than the size limit"));
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHA_ABC: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
    const SHA_EMPTY: &str = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";

    #[test]
    fn known_vectors() {
        assert_eq!(sha256_hex(b"abc"), SHA_ABC);
        assert_eq!(sha256_hex(b""), SHA_EMPTY);
    }

    fn installed(dir: &tempfile::TempDir, bytes: &[u8]) -> std::path::PathBuf {
        let path = installed_main_js(dir.path());
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, bytes).unwrap();
        path
    }

    #[test]
    fn installed_script_equal_to_the_shipped_one_matches() {
        let dir = tempfile::tempdir().unwrap();
        let path = installed(&dir, b"abc");
        assert_eq!(inspect_installed(&path, b"abc"), ScriptInstall::Matches);
        assert_eq!(ScriptInstall::Matches.degraded_reason(), None);
    }

    /// The shipped bytes are the rendered package script, constants included: a copy of exactly
    /// those bytes under the install path matches, one with an outdated wire version drifts.
    #[test]
    fn the_rendered_package_script_installed_matches_and_an_outdated_version_drifts() {
        let shipped = crate::package::main_js();
        let dir = tempfile::tempdir().unwrap();
        let path = installed(&dir, shipped);
        assert_eq!(inspect_installed(&path, shipped), ScriptInstall::Matches);
        let current = format!(
            "const PROTOCOL_VERSION = {};",
            crate::protocol::PROTOCOL_VERSION
        );
        let outdated = std::str::from_utf8(shipped).unwrap().replacen(
            &current,
            "const PROTOCOL_VERSION = 0;",
            1,
        );
        assert_ne!(
            outdated.as_bytes(),
            shipped,
            "the script carries its version"
        );
        installed(&dir, outdated.as_bytes());
        assert!(matches!(
            inspect_installed(&path, shipped),
            ScriptInstall::Drifted { .. }
        ));
    }

    #[test]
    fn installed_script_that_differs_is_drift_and_degrades() {
        let dir = tempfile::tempdir().unwrap();
        let path = installed(&dir, b"xyz");
        let found = inspect_installed(&path, b"abc");
        assert_eq!(
            found,
            ScriptInstall::Drifted {
                expected: SHA_ABC.to_owned(),
                actual: sha256_hex(b"xyz"),
            }
        );
        assert_eq!(
            found.degraded_reason(),
            Some(tessera_backend::DegradedReason::IntegrationDrifted {
                kind: tessera_backend::IntegrationKind::CompositorScript
            })
        );
        // Read-only: the installed file is untouched.
        assert_eq!(std::fs::read(&path).unwrap(), b"xyz");
    }

    #[test]
    fn a_missing_script_is_missing_not_drift() {
        let dir = tempfile::tempdir().unwrap();
        let found = inspect_installed(&installed_main_js(dir.path()), b"abc");
        assert_eq!(found, ScriptInstall::Missing);
        assert_eq!(found.degraded_reason(), None);
    }

    #[test]
    fn an_unreadable_install_is_reported_as_such() {
        let dir = tempfile::tempdir().unwrap();
        // A directory where the file should be: reading it fails, and it is not "missing".
        std::fs::create_dir_all(installed_main_js(dir.path())).unwrap();
        assert!(matches!(
            inspect_installed(&installed_main_js(dir.path()), b"abc"),
            ScriptInstall::Unreadable { .. }
        ));
    }

    #[test]
    #[ignore = "live session: run with --ignored under the live-session harness"]
    fn a_fifo_in_place_of_the_script_is_unreadable_and_does_not_block() {
        use rustix::fs::{CWD, FileType, Mode, mknodat};
        let dir = tempfile::tempdir().unwrap();
        let path = installed_main_js(dir.path());
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        mknodat(CWD, &path, FileType::Fifo, Mode::RUSR | Mode::WUSR, 0).unwrap();
        let (tx, rx) = std::sync::mpsc::channel();
        let probe = path.clone();
        std::thread::spawn(move || tx.send(inspect_installed(&probe, b"abc")));
        let found = rx.recv_timeout(std::time::Duration::from_secs(5));
        // A plain read would park in `open` forever: release it by opening a writer, then fail.
        if found.is_err() {
            drop(std::fs::OpenOptions::new().write(true).open(&path));
        }
        assert!(matches!(found, Ok(ScriptInstall::Unreadable { .. })));
    }

    #[test]
    fn an_oversized_script_is_unreadable_not_read_whole() {
        let dir = tempfile::tempdir().unwrap();
        let path = installed(&dir, &vec![b'a'; MAX_INSTALLED_BYTES + 1]);
        assert!(matches!(
            inspect_installed(&path, b"abc"),
            ScriptInstall::Unreadable { .. }
        ));
    }

    #[test]
    fn an_unreadable_install_is_not_known_to_differ_so_it_does_not_degrade() {
        let unreadable = ScriptInstall::Unreadable {
            detail: "permission denied".to_owned(),
        };
        assert_eq!(unreadable.degraded_reason(), None);
    }
}
