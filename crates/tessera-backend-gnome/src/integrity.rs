// SPDX-License-Identifier: GPL-3.0-or-later
//! Drift check of the installed extension files against the copies this build ships. The check is
//! advisory input for the probe: a drifted or unreadable file is never reported as success.

use std::ffi::OsStr;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

/// One file of the extension directory this build ships.
#[derive(Clone, Copy, Debug)]
pub struct ShippedFile {
    /// The name inside the extension directory.
    pub name: &'static str,
    pub bytes: &'static [u8],
}

/// The `extension.js` this build ships: the module GNOME Shell loads, which imports the others.
pub const SHIPPED_EXTENSION_JS: &[u8] = include_bytes!("../extension/extension.js");
/// The `metadata.json` this build ships.
pub const SHIPPED_METADATA: &[u8] = include_bytes!("../extension/metadata.json");

/// Every file this build puts in the extension directory, [`PEERS_FILE`] apart (it is written per
/// user): the entry point, the metadata and the modules `extension.js` imports by relative path,
/// which GNOME Shell loads from the same directory. A module missing here is a module the
/// installed extension cannot load, so the installer and the drift check both walk this list.
pub const SHIPPED_EXTENSION_FILES: [ShippedFile; 9] = [
    ShippedFile {
        name: "extension.js",
        bytes: SHIPPED_EXTENSION_JS,
    },
    ShippedFile {
        name: "metadata.json",
        bytes: SHIPPED_METADATA,
    },
    ShippedFile {
        name: "policy.js",
        bytes: include_bytes!("../extension/policy.js"),
    },
    ShippedFile {
        name: "prelude.js",
        bytes: include_bytes!("../extension/prelude.js"),
    },
    ShippedFile {
        name: "transport.js",
        bytes: include_bytes!("../extension/transport.js"),
    },
    ShippedFile {
        name: "hotkeys.js",
        bytes: include_bytes!("../extension/hotkeys.js"),
    },
    ShippedFile {
        name: "indicator.js",
        bytes: include_bytes!("../extension/indicator.js"),
    },
    ShippedFile {
        name: "inspection.js",
        bytes: include_bytes!("../extension/inspection.js"),
    },
    ShippedFile {
        name: "mutations.js",
        bytes: include_bytes!("../extension/mutations.js"),
    },
];

/// The file next to `metadata.json` that lists the executables the extension admits as peers,
/// besides the system ones it names itself.
pub const PEERS_FILE: &str = "peers.json";

/// The bytes of [`PEERS_FILE`] for a user whose home directory is `home`: a JSON array of
/// absolute paths. The installer writes it and the drift check compares it.
pub fn peers_manifest(home: &Path) -> Vec<u8> {
    let paths: Vec<String> = tessera_core::shell::home_executables(home)
        .map(|path| path.to_string_lossy().into_owned())
        .collect();
    serde_json::Value::from(paths).to_string().into_bytes()
}

/// Why the installed copy is not proven to match the shipped one.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum IntegrityFault {
    /// No file at the installed path.
    Missing,
    /// The installed bytes differ from the shipped ones.
    Drifted,
    /// The file exists but could not be read; the string is the I/O cause.
    Unreadable(String),
}

/// The installed copy of the extension, judged against what this build ships.
#[derive(Clone, Debug)]
pub struct ExtensionIntegrity {
    installed: PathBuf,
    shipped: &'static [u8],
}

impl ExtensionIntegrity {
    /// `installed` is the entry point of an installed copy and `shipped` the entry point this build
    /// ships. Every other file of [`SHIPPED_EXTENSION_FILES`] is expected next to `installed`.
    pub fn new(installed: PathBuf, shipped: &'static [u8]) -> Self {
        Self { installed, shipped }
    }

    /// The entry point: the path a fault names for the whole extension.
    pub fn installed(&self) -> &Path {
        &self.installed
    }

    /// The entry point, then every other shipped file; the first one that is not proven fails.
    pub(crate) fn previous_release(&self) -> bool {
        use sha2::{Digest, Sha256};
        let Some(dir) = self.installed.parent() else {
            return false;
        };
        SHIPPED_EXTENSION_FILES.iter().all(|file| {
            let path = dir.join(file.name);
            let digest = match file.name {
                "policy.js" => [
                    82, 154, 173, 103, 154, 111, 124, 233, 247, 251, 13, 217, 115, 11, 225, 226,
                    188, 70, 240, 101, 96, 132, 184, 78, 138, 184, 121, 16, 124, 133, 123, 177,
                ],
                "inspection.js" => [
                    151, 102, 44, 69, 251, 121, 88, 218, 249, 175, 50, 181, 224, 81, 49, 124, 231,
                    164, 181, 96, 186, 142, 152, 52, 17, 210, 155, 60, 124, 215, 234, 104,
                ],
                "metadata.json" => [
                    232, 64, 51, 27, 109, 17, 137, 68, 176, 124, 171, 46, 214, 159, 221, 130, 239,
                    7, 139, 30, 206, 168, 175, 240, 232, 177, 99, 145, 5, 216, 95, 67,
                ],
                _ => return check_file(&path, file.bytes).is_ok(),
            };
            std::fs::metadata(&path).is_ok_and(|m| m.len() < 262144)
                && std::fs::read(path)
                    .is_ok_and(|bytes| <[u8; 32]>::from(Sha256::digest(bytes)) == digest)
        })
    }
    pub fn check(&self) -> Result<(), IntegrityFault> {
        check_file(&self.installed, self.shipped)?;
        let directory = self.installed.parent().unwrap_or(Path::new(""));
        let entry = self.installed.file_name();
        SHIPPED_EXTENSION_FILES
            .iter()
            .filter(|file| entry != Some(OsStr::new(file.name)))
            .try_for_each(|file| {
                // The entry point is present, so an absent companion is a broken install, not none.
                match check_file(&directory.join(file.name), file.bytes) {
                    Err(IntegrityFault::Missing) => Err(IntegrityFault::Drifted),
                    other => other,
                }
            })
    }
}

fn check_file(installed: &Path, shipped: &[u8]) -> Result<(), IntegrityFault> {
    let fault = |e: std::io::Error| match e.kind() {
        ErrorKind::NotFound => IntegrityFault::Missing,
        _ => IntegrityFault::Unreadable(e.to_string()),
    };
    // A different size is drift already; this also bounds the read to the shipped size.
    let len = std::fs::metadata(installed).map_err(fault)?.len();
    if len != shipped.len() as u64 {
        return Err(IntegrityFault::Drifted);
    }
    if std::fs::read(installed).map_err(fault)? == shipped {
        Ok(())
    } else {
        Err(IntegrityFault::Drifted)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ENTRY: &str = "extension.js";
    static SHIPPED: &[u8] = b"const NAME = 'x';\n";

    /// Every shipped file but the entry point, which a case writes itself.
    fn companions() -> impl Iterator<Item = &'static ShippedFile> {
        SHIPPED_EXTENSION_FILES
            .iter()
            .filter(|file| file.name != ENTRY)
    }

    /// A fresh extension directory holding every file this build ships.
    fn full_install() -> tempfile::TempDir {
        let dir = tempfile::tempdir().expect("tempdir");
        for file in &SHIPPED_EXTENSION_FILES {
            std::fs::write(dir.path().join(file.name), file.bytes).expect("write");
        }
        dir
    }

    fn check_install(dir: &tempfile::TempDir) -> Result<(), IntegrityFault> {
        ExtensionIntegrity::new(dir.path().join(ENTRY), SHIPPED_EXTENSION_JS).check()
    }

    /// `SHIPPED` as the entry point of an install whose other files are the shipped ones.
    fn check_with(contents: Option<&[u8]>) -> Result<(), IntegrityFault> {
        let dir = full_install();
        let path = dir.path().join(ENTRY);
        match contents {
            Some(bytes) => std::fs::write(&path, bytes).expect("write"),
            None => std::fs::remove_file(&path).expect("remove"),
        }
        ExtensionIntegrity::new(path, SHIPPED).check()
    }

    #[test]
    fn identical_copy_passes() {
        assert_eq!(check_with(Some(SHIPPED)), Ok(()));
    }

    #[test]
    fn same_length_edit_is_drift() {
        assert_eq!(
            check_with(Some(b"const NAME = 'y';\n")),
            Err(IntegrityFault::Drifted)
        );
    }

    #[test]
    fn different_length_is_drift() {
        assert_eq!(check_with(Some(b"")), Err(IntegrityFault::Drifted));
    }

    #[test]
    fn absent_file_is_missing() {
        assert_eq!(check_with(None), Err(IntegrityFault::Missing));
    }

    #[test]
    fn a_complete_install_passes() {
        assert_eq!(check_install(&full_install()), Ok(()));
    }

    #[test]
    fn every_shipped_file_is_listed_once_and_the_entry_point_is_among_them() {
        let names: std::collections::BTreeSet<_> = SHIPPED_EXTENSION_FILES
            .iter()
            .map(|file| file.name)
            .collect();
        assert_eq!(names.len(), SHIPPED_EXTENSION_FILES.len());
        let entry = SHIPPED_EXTENSION_FILES
            .iter()
            .find(|file| file.name == ENTRY)
            .expect("the entry point is shipped");
        assert_eq!(entry.bytes, SHIPPED_EXTENSION_JS);
    }

    #[test]
    fn a_changed_shipped_file_is_drift_whatever_its_length() {
        for file in companions() {
            let mut edited = file.bytes.to_vec();
            *edited.last_mut().expect("shipped files are not empty") ^= 1;
            for contents in [edited.as_slice(), b""] {
                let dir = full_install();
                std::fs::write(dir.path().join(file.name), contents).expect("write");
                assert_eq!(
                    check_install(&dir),
                    Err(IntegrityFault::Drifted),
                    "{} edited",
                    file.name
                );
            }
        }
    }

    #[test]
    fn a_missing_companion_module_is_drift() {
        for file in companions() {
            let dir = full_install();
            std::fs::remove_file(dir.path().join(file.name)).expect("remove");
            assert_eq!(
                check_install(&dir),
                Err(IntegrityFault::Drifted),
                "{} removed",
                file.name
            );
        }
    }

    #[test]
    fn a_missing_entry_point_is_missing() {
        let dir = full_install();
        std::fs::remove_file(dir.path().join(ENTRY)).expect("remove");
        assert_eq!(check_install(&dir), Err(IntegrityFault::Missing));
    }

    #[test]
    fn peers_manifest_lists_the_home_executables_as_absolute_paths() {
        assert_eq!(
            peers_manifest(Path::new("/home/ana")),
            br#"["/home/ana/.local/bin/tessera","/home/ana/.cargo/bin/tessera"]"#
        );
    }
}
