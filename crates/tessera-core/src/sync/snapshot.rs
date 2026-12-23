// SPDX-License-Identifier: GPL-3.0-or-later
//! The snapshot one machine writes into its own sync directory, described by
//! `manifest.json`, and the check that every listed file arrived intact.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::merge::Clock;
use crate::saved_session::SessionName;

/// The only manifest format this build reads.
pub const FORMAT: u32 = 2;
/// The Shared keys of `tessera.yml`.
pub const SHARED_FILE: &str = "shared.yml";
/// Largest `shared.yml`, in bytes.
pub const SHARED_CAP: u64 = 1024 * 1024;
/// Largest layout or session file, in bytes.
pub const FILE_CAP: u64 = 256 * 1024;
/// Largest manifest, in bytes: [`MAX_FILES`] files with long names, and their edits.
pub const MANIFEST_CAP: u64 = 8 * 1024 * 1024;
/// Most files one snapshot may list.
pub const MAX_FILES: usize = 1000;

/// Highest generation read: no real folder comes near it, and the ones after it have room.
pub const MAX_GENERATION: u64 = 1 << 53;

/// Size and SHA-256 of one snapshot file.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct FileDigest {
    /// Lowercase hex SHA-256 of the content.
    pub sha256: String,
    /// Content length in bytes.
    pub size: u64,
}

impl FileDigest {
    /// The digest of `bytes`.
    #[must_use]
    pub fn of(bytes: &[u8]) -> Self {
        Self {
            sha256: Sha256::digest(bytes)
                .iter()
                .map(|byte| format!("{byte:02x}"))
                .collect(),
            size: bytes.len() as u64,
        }
    }
}

/// `manifest.json`, written last so a reader sees a snapshot only once its
/// files are in place.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct Manifest {
    /// [`FORMAT`] of the writer.
    pub format: u32,
    /// Machine id of the writer (hex of 128 random bits).
    pub machine: String,
    /// The writer's user-editable label.
    pub label: String,
    /// Operating system of the writer, for display only.
    #[serde(default)]
    pub system: Option<String>,
    /// Lamport generation of this snapshot; see [`next_generation`].
    pub generation: u64,
    /// Generation of each machine's snapshot this one was merged from.
    pub base: BTreeMap<String, u64>,
    /// Informational only: ordering never uses wall-clock time.
    pub written_at_unix: u64,
    /// Every file of the snapshot by relative path; unlisted files are ignored.
    pub files: BTreeMap<String, FileDigest>,
    /// The edits the value of each key and file includes; `None` from a version of
    /// Tessera that does not write them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub edits: Option<BTreeMap<String, Clock>>,
    /// What was published before a version that writes edits: an entry without edits may hold
    /// an edit up to it. Empty when no computer it comes from had an older version.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub before_update: Clock,
    /// The entries with a conflict that the user did not answer on the writer.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub open: Vec<String>,
    /// The files of `open` that the writer may have lost: they are gone there, or have an older
    /// text again, and nobody knows whether the user did that.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unsure: Vec<String>,
    /// The [`Manifest::identity`] of the snapshots the writer published before, by generation.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub history: BTreeMap<u64, String>,
    /// The snapshots of other machines that the values come from.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub included: BTreeMap<String, Snapshots>,
}

/// Snapshots of one machine id: the generation of each one by its [`Manifest::identity`], because
/// two copies of a machine can give one generation to two snapshots.
pub type Snapshots = BTreeMap<String, u64>;

/// Why a snapshot cannot be imported. Every variant but
/// [`SnapshotError::UnsupportedFormat`], the caps and the generation is retried at the next
/// poll, because a sync client may still be delivering files.
#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error)]
pub enum SnapshotError {
    /// The manifest names a format this build does not read.
    #[error("unsupported sync format {0}")]
    UnsupportedFormat(u32),
    /// A generation, a base generation or an edit is over [`MAX_GENERATION`].
    #[error("a generation is out of range")]
    GenerationOutOfRange,
    /// The manifest lists more than [`MAX_FILES`] files.
    #[error("snapshot lists {0} files")]
    TooManyFiles(usize),
    /// A listed file is over its cap.
    #[error("{path} is {size} bytes, over {cap}")]
    TooLarge {
        /// Relative path in the snapshot.
        path: String,
        /// Size the manifest lists.
        size: u64,
        /// The cap for that path.
        cap: u64,
    },
    /// A listed path is outside `shared.yml`, `layouts/*.js` and `sessions/*.json`.
    #[error("{0} is not a snapshot path")]
    UnsafePath(String),
    /// A listed file has not arrived.
    #[error("{0} is missing")]
    Missing(String),
    /// A listed file differs from its size or SHA-256.
    #[error("{0} does not match the manifest")]
    Mismatch(String),
}

/// The generation of a new export: one past every generation seen, so a
/// snapshot always orders after the snapshots it was merged from.
#[must_use]
pub fn next_generation(seen: impl IntoIterator<Item = u64>) -> u64 {
    seen.into_iter().max().unwrap_or(0).saturating_add(1)
}

impl Manifest {
    /// What tells this snapshot from another one of the same machine id: the digest of its
    /// generation, files and edits.
    #[must_use]
    pub fn identity(&self) -> String {
        let mut content = format!("{}\n", self.generation);
        for (path, digest) in &self.files {
            content += &format!("{path:?} {} {}\n", digest.size, digest.sha256);
        }
        for (entry, clock) in self.edits.iter().flatten() {
            content += &format!("{entry:?} {clock:?}\n");
        }
        FileDigest::of(content.as_bytes()).sha256
    }

    /// This snapshot and the ones that its writer published before.
    #[must_use]
    pub fn lineage(&self) -> Snapshots {
        let before = self.history.iter();
        before
            .map(|(generation, identity)| (identity.clone(), *generation))
            .chain([(self.identity(), self.generation)])
            .collect()
    }

    /// Whether no number of the manifest is over [`MAX_GENERATION`], so the next generation
    /// of every machine is a new one.
    #[must_use]
    pub fn generations_in_range(&self) -> bool {
        let edits = self.edits.iter().flat_map(BTreeMap::values);
        std::iter::once(&self.generation)
            .chain(self.history.keys())
            .chain(
                edits
                    .chain([&self.base, &self.before_update])
                    .chain(self.included.values())
                    .flat_map(BTreeMap::values),
            )
            .all(|generation| *generation <= MAX_GENERATION)
    }

    /// Whether the snapshot is complete: a known format, only snapshot paths
    /// within the caps, and every file `read` returns matching its digest.
    /// `read` gets the relative path and returns `None` for an absent file. `one_place` gets two
    /// paths that differ only in upper and lower case: whether the folder takes them for one.
    ///
    /// `has_place` says whether this computer can hold a file of that name; no other name is read.
    ///
    /// Returns the files without a place here: this computer cannot hold the name, or `read` gives
    /// the text of the other one.
    ///
    /// # Errors
    /// The first [`SnapshotError`] found; nothing of the snapshot may be applied.
    pub fn verify(
        &self,
        mut read: impl FnMut(&str) -> Option<Vec<u8>>,
        has_place: impl Fn(&str) -> bool,
        one_place: impl Fn(&str, &str) -> bool,
    ) -> Result<Vec<String>, SnapshotError> {
        if self.format != FORMAT {
            return Err(SnapshotError::UnsupportedFormat(self.format));
        }
        if !self.generations_in_range() {
            return Err(SnapshotError::GenerationOutOfRange);
        }
        if self.files.len() > MAX_FILES {
            return Err(SnapshotError::TooManyFiles(self.files.len()));
        }
        for (path, digest) in &self.files {
            let cap = cap_of(path).ok_or_else(|| SnapshotError::UnsafePath(path.clone()))?;
            if digest.size > cap {
                return Err(SnapshotError::TooLarge {
                    path: path.clone(),
                    size: digest.size,
                    cap,
                });
            }
        }
        let mut absent = Vec::new();
        for (path, digest) in &self.files {
            if !has_place(path) {
                absent.push(path.clone());
                continue;
            }
            let bytes = read(path).ok_or_else(|| SnapshotError::Missing(path.clone()))?;
            let found = FileDigest::of(&bytes);
            if found == *digest {
                continue;
            }
            let is_twin = |(other, digest): (&String, &FileDigest)| {
                *digest == found
                    && other.to_lowercase() == path.to_lowercase()
                    && one_place(path, other)
            };
            if !self.files.iter().any(is_twin) {
                return Err(SnapshotError::Mismatch(path.clone()));
            }
            absent.push(path.clone());
        }
        Ok(absent)
    }
}

/// The size cap of a snapshot path, or `None` when the path is not one.
pub fn cap_of(path: &str) -> Option<u64> {
    if path == SHARED_FILE {
        return Some(SHARED_CAP);
    }
    let plain = |stem: &str| {
        !stem.is_empty()
            && !stem.starts_with('.')
            && !stem.contains(['/', '\\'])
            && !stem.contains("..")
    };
    let layout = path
        .strip_prefix("layouts/")
        .and_then(|name| name.strip_suffix(".js"))
        .filter(|stem| plain(stem));
    let session = path
        .strip_prefix("sessions/")
        .and_then(|name| name.strip_suffix(".json"))
        .filter(|stem| SessionName::new(*stem).is_ok());
    layout.or(session).map(|_| FILE_CAP)
}
