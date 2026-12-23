// SPDX-License-Identifier: GPL-3.0-or-later
//! YAML persistence: load a configuration file, save one atomically, and
//! merge an outside edit.
//!
//! The codec ([`decode_config`], and the encoder behind [`save_config`]) and
//! the merge live in their own modules; their public items keep their paths
//! here.

use std::fs;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::codec::encode_config;
use crate::{AppConfig, ConfigDiagnostic, ConfigError, ConfigOverrides, MonitorNames};

pub use super::config_text::{read_config_text, read_present_config_text};
pub use super::merge_config;
pub use crate::codec::decode_config;
pub use crate::raw::RawValue;

macro_rules! wire_config {
    ($($(#[$doc:meta])* $field:ident: $ty:ty = $default:expr, $key:literal, wire($($wire:tt)*);)*) => {
        /// The typed view of the keys Tessera decodes; every field is optional so a
        /// partial document only changes what it names.
        #[derive(Debug, Default, Deserialize)]
        pub(crate) struct WireConfig {
            pub(crate) layouts: Option<Vec<String>>,
            pub(crate) floating: Option<Vec<crate::codec::FloatingWire>>,
            $(
                #[serde(rename = $key, $($wire)*)]
                pub(crate) $field: Option<$ty>,
            )*
        }
    };
}
scalar_settings!(wire_config);

/// Whether the accepted document explicitly sets tiling, even to its default.
/// Inspect the same text that was decoded, including quoted and flow mapping keys.
pub fn names_tiling_enabled(text: &str, path: &Path) -> bool {
    crate::codec::parse_raw(text, path).is_ok_and(|keys| keys.contains_key("tiling-enabled"))
}

/// Loads the configuration at `path`.
///
/// A missing file is [`ConfigError::NotFound`]; callers that want to start from
/// defaults on first run use [`AppConfig::default`] themselves. An existing but
/// empty (or comment-only) document is a configuration that says nothing and
/// yields the defaults with no diagnostics.
///
/// Malformed YAML, or a value whose type contradicts the key, is
/// [`ConfigError::Parse`]; the file is only read, never rewritten.
pub fn load_config(path: &Path) -> Result<(AppConfig, Vec<ConfigDiagnostic>), ConfigError> {
    let text = read_source(path)?;
    decode_config(&text, path)
}

fn read_source(path: &Path) -> Result<String, ConfigError> {
    match read_config_text(path) {
        Ok(text) => Ok(text),
        Err(error) if error.kind() == ErrorKind::NotFound => Err(ConfigError::NotFound {
            path: path.to_path_buf(),
        }),
        Err(source) => Err(ConfigError::Read {
            path: path.to_path_buf(),
            source,
        }),
    }
}

/// Whether the configuration file, with this `text`, holds nothing the user wrote: it is gone
/// (`None`) or blank, which a full disk leaves of a file that was being written.
#[must_use]
pub fn is_lost(text: Option<&str>) -> bool {
    text.is_none_or(|text| text.trim().is_empty())
}

/// Writes `config` to `path` atomically and returns the text it wrote.
///
/// A file that already exists is edited, not replaced: only the entries whose
/// value differs from `config` change, so the comments, order and spelling of
/// the rest stay (`super::preserve`). A file Tessera cannot parse is refused
/// with [`ConfigError::Parse`] and left as it is, since its text may be the
/// only copy of what the user is writing.
///
/// The result is written to a temporary file in the same directory, flushed
/// with `sync_all`, and renamed over the target. A failure before the rename
/// leaves the previous file byte-identical and is [`ConfigError::Save`]. The
/// directory is flushed after the rename; a failure there is
/// [`ConfigError::SavedUnsynced`], which carries the text the file now holds:
/// the save happened, only its durability across a crash is unconfirmed.
/// Parent directories are created when missing. The returned text is what the
/// file held right after the write, which a caller tracking the file's
/// content keeps instead of reading the disk again.
///
/// Test helper only: production saves go through [`save_with`] with the text
/// the caller observed; this one skips the directory flush and reads the file
/// itself right before it saves, so a concurrent writer can make it fail with
/// [`ConfigError::ChangedDuringSave`] even though the caller never merged
/// anything; that failure is not a bug to handle here.
pub fn save_config(path: &Path, config: &AppConfig) -> Result<String, ConfigError> {
    let existing = match read_config_text(path) {
        Ok(existing) => Some(existing),
        Err(error) if error.kind() == ErrorKind::NotFound => None,
        Err(source) => {
            return Err(ConfigError::Save {
                path: path.to_path_buf(),
                source,
            });
        }
    };
    save_with(
        path,
        config,
        &SaveRequest::new(existing.as_deref(), &|_| Ok(())),
    )
}

/// What a save needs besides the path and the configuration.
///
/// `existing` is the text the caller observed (`None`: the file was absent),
/// which the save edits instead of reading the file again. A caller that
/// merged an outside edit into `config` passes the very text it merged from,
/// so the entries carried over and the entries merged come from one snapshot.
/// Reading the file a second time would let an extension added in between be
/// judged against a configuration that never saw it and be dropped.
pub struct SaveRequest<'a> {
    existing: Option<&'a str>,
    floating_source: Option<&'a str>,
    flush_directory: &'a dyn Fn(&Path) -> std::io::Result<()>,
    before_rename: &'a dyn Fn(),
}

impl<'a> SaveRequest<'a> {
    /// A request over the text `existing`. `flush_directory` flushes the
    /// directory holding the file after the rename; the platform supplies it,
    /// as only it knows how.
    pub fn new(
        existing: Option<&'a str>,
        flush_directory: &'a dyn Fn(&Path) -> std::io::Result<()>,
    ) -> Self {
        Self {
            existing,
            floating_source: None,
            flush_directory,
            before_rename: &|| {},
        }
    }

    /// Reuses the original floating-list syntax as a formatting source for
    /// undo. Only semantically identical entries reuse that syntax; `existing`
    /// still controls concurrent-edit detection.
    #[must_use]
    pub fn floating_source(mut self, floating_source: Option<&'a str>) -> Self {
        self.floating_source = floating_source;
        self
    }

    /// Runs `before_rename` once the temporary file is written and flushed,
    /// right before the recheck that precedes the rename: a test edits the
    /// file there.
    #[cfg(test)]
    #[must_use]
    pub(crate) fn before_rename(mut self, before_rename: &'a dyn Fn()) -> Self {
        self.before_rename = before_rename;
        self
    }
}

/// Writes `config` to `path` atomically, editing the text in `request`, and
/// returns the text it wrote (see [`save_config`] for the format guarantees).
///
/// After the temporary file is written and flushed, and immediately before
/// the rename, the file is read once more; if it no longer says
/// `request.existing` the save fails with [`ConfigError::ChangedDuringSave`],
/// the temporary file is removed and nothing is replaced, so the caller can
/// merge the new text and retry.
///
/// Limit: this narrows the window to the gap between that last read and the
/// `rename(2)`; it does not close it. A writer that does not cooperate (a
/// plain editor takes no lock) can still replace the file in that gap, and
/// the rename then overwrites it.
pub fn save_with(
    path: &Path,
    config: &AppConfig,
    request: &SaveRequest,
) -> Result<String, ConfigError> {
    let SaveRequest {
        existing,
        floating_source,
        flush_directory,
        before_rename,
    } = *request;
    let encoded = encode_config(path, config)?;
    let encoded = match floating_source {
        Some(source) => super::preserve::with_floating_source(path, &encoded, source)?,
        None => encoded,
    };
    let text = match existing {
        Some(existing) => super::preserve::carry_over(path, existing, &encoded, floating_source)?,
        None => encoded,
    };
    let verify = || {
        before_rename();
        ensure_unchanged_since(path, existing)
    };
    match write_atomically(path, text.as_bytes(), &verify, flush_directory) {
        Ok(()) => Ok(text),
        Err(WriteFailure::BeforeReplace(error)) => Err(error),
        Err(WriteFailure::AfterReplace { path, source }) => {
            Err(ConfigError::SavedUnsynced { path, source, text })
        }
    }
}

/// How many times a [`SessionSave`] merges and writes again when the file
/// changes under it before the rename.
pub const SAVE_ATTEMPTS: u32 = 3;

/// A session's save: what it knows about the file, and what it changed.
///
/// The fields are named because most are alike (two configurations, two
/// optional texts) and swapping them compiles.
pub struct SessionSave<'a> {
    pub path: &'a Path,
    /// The configuration in effect: the file's, with the command-line
    /// overrides applied, and the session's changes on top.
    pub config: &'a AppConfig,
    /// The configuration as the file held it when the session last read or
    /// wrote it, before the overrides.
    pub file_config: &'a AppConfig,
    /// The file's text when the session last read or wrote it (`None`: the
    /// file was absent).
    pub file_text: Option<&'a str>,
    /// The command-line overrides: they govern the run and are never written.
    pub overrides: &'a ConfigOverrides,
    /// The names of the connected monitors: an outside edit of an entry under an earlier name
    /// reaches the entry under the key.
    pub monitors: &'a [MonitorNames],
    /// Formatting source for a restored floating rule ([`SaveRequest`]).
    pub floating_source: Option<&'a str>,
    pub flush_directory: &'a dyn Fn(&Path) -> std::io::Result<()>,
}

/// What a [`SessionSave`] left in the file, for the session to adopt.
pub struct SavedSession {
    /// What was written: the file's configuration now, without the overrides.
    pub document: AppConfig,
    /// The configuration in effect, when an outside edit was merged in.
    pub adopted: Option<AppConfig>,
    /// What the file holds now.
    pub text: String,
    /// The directory flush after the rename failed: the file was replaced,
    /// only its durability is unconfirmed ([`ConfigError::SavedUnsynced`]).
    pub unsynced: Option<ConfigError>,
}

impl SessionSave<'_> {
    /// Writes the configuration back atomically; the command-line overrides
    /// stay out of the file: a field still holding its overridden value is
    /// written as the file had it.
    ///
    /// A file edited by someone else since the session last read or wrote it
    /// is read again first, and the session's changes are merged on top of it
    /// ([`merge_config`]), so the edit survives. An edited file that does not
    /// load is left as it is and the save is refused. If the file changes
    /// again before the rename, the save merges the new text and writes
    /// again, [`SAVE_ATTEMPTS`] times, then fails with
    /// [`ConfigError::ChangedDuringSave`].
    pub fn save(&self) -> Result<SavedSession, ConfigError> {
        self.save_observing(|| {})
    }

    /// [`Self::save`], calling `before_write` after the file was read and
    /// merged and before it is written: the seam a test uses to edit the file
    /// at that exact point.
    pub fn save_observing(
        &self,
        mut before_write: impl FnMut(),
    ) -> Result<SavedSession, ConfigError> {
        let mut attempt = 1;
        loop {
            let on_disk = match read_config_text(self.path) {
                Ok(text) => Some(text),
                Err(error) if error.kind() == ErrorKind::NotFound => None,
                Err(source) => {
                    return Err(ConfigError::Read {
                        path: self.path.to_path_buf(),
                        source,
                    });
                }
            };
            let adopted = if on_disk.as_deref() == self.file_text {
                None
            } else {
                // A profile edit addresses an entry of one exact list. Never replay
                // those positions on another snapshot, even on a retry.
                if self.config.extra.get(crate::PROFILES_KEY)
                    != self.file_config.extra.get(crate::PROFILES_KEY)
                {
                    return Err(ConfigError::ChangedDuringSave {
                        path: self.path.to_path_buf(),
                    });
                }
                Some(self.merge_external_edit(on_disk.as_deref())?)
            };
            let (config, file_config) = adopted
                .as_ref()
                .map_or((self.config, self.file_config), |(config, file)| {
                    (config, file)
                });
            let document = config.without_overrides(self.overrides, file_config);
            before_write();
            let request = SaveRequest::new(on_disk.as_deref(), self.flush_directory)
                .floating_source(self.floating_source);
            let (text, unsynced) = match save_with(self.path, &document, &request) {
                Ok(text) => (text, None),
                Err(ConfigError::ChangedDuringSave { .. }) if attempt < SAVE_ATTEMPTS => {
                    attempt += 1;
                    continue;
                }
                // The file already holds the new text: only its durability is
                // unconfirmed, so the save is complete.
                Err(error) => match error.written_text().map(str::to_owned) {
                    Some(text) => (text, Some(error)),
                    None => return Err(error),
                },
            };
            return Ok(SavedSession {
                document,
                adopted: adopted.map(|(config, _)| config),
                text,
                unsynced,
            });
        }
    }

    /// The session's configuration merged over the file's current `text`, and the
    /// file's configuration. A file that [`is_lost`] is no edit: the save brings
    /// back what the session last read or wrote.
    ///
    /// The merge runs on the configurations in effect, overrides applied on
    /// every side, so an overridden field the user did not touch follows the
    /// file and one they changed keeps their change.
    fn merge_external_edit(
        &self,
        text: Option<&str>,
    ) -> Result<(AppConfig, AppConfig), ConfigError> {
        let theirs = match text.filter(|text| !is_lost(Some(text))) {
            Some(text) => decode_config(text, self.path)?.0,
            None => self.file_config.clone(),
        };
        let in_effect = |config: &AppConfig| {
            let mut config = config.clone();
            config.adopt_monitor_names(self.monitors);
            config.apply_overrides(self.overrides);
            config
        };
        let merged = merge_config(
            self.path,
            &in_effect(self.file_config),
            self.config,
            &in_effect(&theirs),
        )?;
        Ok((merged, theirs))
    }
}

fn ensure_unchanged_since(path: &Path, existing: Option<&str>) -> Result<(), ConfigError> {
    let now = match read_config_text(path) {
        Ok(text) => Some(text),
        Err(error) if error.kind() == ErrorKind::NotFound => None,
        Err(source) => {
            return Err(ConfigError::Save {
                path: path.to_path_buf(),
                source,
            });
        }
    };
    if now.as_deref() == existing {
        return Ok(());
    }
    Err(ConfigError::ChangedDuringSave {
        path: path.to_path_buf(),
    })
}

/// Where a failed atomic write stopped.
enum WriteFailure {
    /// Nothing was replaced: the previous file is as it was.
    BeforeReplace(ConfigError),
    /// The rename happened; the step after it failed.
    AfterReplace {
        path: PathBuf,
        source: std::io::Error,
    },
}

/// Writes `contents` to a sibling temporary file and atomically replaces the
/// target using `tempfile`, then flushes the directory with `flush_directory`.
/// `verify_unchanged` runs after the temporary file is complete and flushed,
/// immediately before the rename; an error from it aborts the write.
fn write_atomically(
    path: &Path,
    contents: &[u8],
    verify_unchanged: &dyn Fn() -> Result<(), ConfigError>,
    flush_directory: &dyn Fn(&Path) -> std::io::Result<()>,
) -> Result<(), WriteFailure> {
    let before = |path: &Path, source: std::io::Error| {
        WriteFailure::BeforeReplace(ConfigError::Save {
            path: path.to_path_buf(),
            source,
        })
    };
    if path.as_os_str().is_empty() || path.file_name().is_none() {
        return Err(before(
            path,
            std::io::Error::new(
                ErrorKind::InvalidInput,
                "configuration path has no file name",
            ),
        ));
    }

    // A linked file (dotfiles kept with stow or chezmoi) stays a link: the
    // file it points to is the one replaced, and the temporary file is made
    // beside it so the rename stays on one filesystem.
    let resolved = match fs::canonicalize(path) {
        Ok(resolved) => resolved,
        Err(error) if error.kind() == ErrorKind::NotFound => dangling_link_target(path),
        Err(source) => return Err(before(path, source)),
    };
    let path = resolved.as_path();

    let parent = match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent,
        _ => Path::new("."),
    };

    fs::create_dir_all(parent).map_err(|source| before(path, source))?;

    let mut temp =
        tempfile::NamedTempFile::new_in(parent).map_err(|source| before(path, source))?;

    temp.write_all(contents)
        .and_then(|_| temp.as_file().sync_all())
        .map_err(|source| before(path, source))?;

    // The replacement keeps the replaced file's mode; `tempfile` creates it
    // 0600, which stays the mode of a new file, as it always was.
    if let Ok(existing) = fs::metadata(path) {
        temp.as_file()
            .set_permissions(existing.permissions())
            .map_err(|source| before(path, source))?;
    }

    // The last point before the target changes: everything slow (write,
    // fsync, mode) is done, so the recheck sits as close to the rename as the
    // filesystem API allows. A refusal drops `temp`, which removes it.
    crate::replace::replace_checked(
        temp,
        path,
        &|| verify_unchanged().map_err(WriteFailure::BeforeReplace),
        |source| before(path, source),
    )?;

    // The rename lives in the directory: until the directory is flushed, a
    // crash can bring back the old file, or none at all for a new one. The
    // file already holds the new text from here on, whatever this step says.
    flush_directory(parent).map_err(|source| WriteFailure::AfterReplace {
        path: path.to_path_buf(),
        source,
    })
}

/// Where a link whose target does not exist ends: the path itself when it is
/// not a link. `canonicalize` cannot resolve it, but the save must still write
/// to the target and keep the link. shortcut: stops after 40 hops (a link loop).
fn dangling_link_target(path: &Path) -> PathBuf {
    let mut current = path.to_path_buf();
    for _ in 0..40 {
        let Ok(next) = fs::symlink_metadata(&current).and_then(|_| fs::read_link(&current)) else {
            break;
        };
        current = match current.parent() {
            Some(parent) => parent.join(next),
            None => next,
        };
    }
    current
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An edit that lands after the temporary file is flushed and before the
    /// rename is refused, and the other writer's bytes survive: the window the
    /// recheck narrows is the one this test lands in.
    #[test]
    fn an_edit_between_the_flush_and_the_rename_is_refused_and_kept() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("tessera.yml");
        let snapshot = "window-max-count: 8\n";
        fs::write(&path, snapshot).unwrap();
        let edited = "window-max-count: 8\nmy-own-key: kept\n";
        // Before the rename the encoded save sits in a flushed temporary sibling:
        // prove that window is reached, then let the other writer edit.
        let edit_before_rename = || {
            let siblings: Vec<_> = fs::read_dir(directory.path())
                .unwrap()
                .map(|entry| entry.unwrap().path())
                .filter(|sibling| sibling != &path)
                .collect();
            assert_eq!(
                siblings.len(),
                1,
                "exactly the temporary file: {siblings:?}"
            );
            let written = fs::read_to_string(&siblings[0]).unwrap();
            assert!(
                written.contains("window-max-count: 9"),
                "the temporary file holds the encoded save: {written}"
            );
            fs::write(&path, edited).unwrap();
        };
        let config = AppConfig {
            window_max_count: 9,
            ..AppConfig::default()
        };

        let request =
            SaveRequest::new(Some(snapshot), &|_| Ok(())).before_rename(&edit_before_rename);
        let error =
            save_with(&path, &config, &request).expect_err("the file changed before the rename");

        assert!(matches!(error, ConfigError::ChangedDuringSave { .. }));
        assert_eq!(fs::read_to_string(&path).unwrap(), edited);
        assert_eq!(fs::read_dir(directory.path()).unwrap().count(), 1);
    }
}
