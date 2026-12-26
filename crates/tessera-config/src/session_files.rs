// SPDX-License-Identifier: GPL-3.0-or-later
//! Saved session files: one JSON file per session in the sessions folder the caller passes.
//!
//! A file Tessera cannot read (corrupt, too large, or from a newer version) is never
//! overwritten; only a forced delete removes it.

use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

use serde_json::Value;
use tempfile::NamedTempFile;
use tessera_core::saved_session::{SESSION_FORMAT_VERSION, SavedSession, SessionName};
use thiserror::Error;

/// A session file larger than this is refused before it is parsed.
pub const SESSION_FILE_MAX_BYTES: u64 = 256 * 1024;
/// A session with more entries than this is neither read nor written.
pub const SESSION_MAX_ENTRIES: usize = 512;

#[derive(Debug, Error)]
pub enum SessionFileError {
    #[error("error-session-not-found")]
    NotFound(PathBuf),
    #[error("error-session-corrupt")]
    Corrupt(PathBuf),
    #[error("error-session-version")]
    Version { path: PathBuf, found: u64 },
    #[error("error-session-too-large")]
    TooLarge(PathBuf),
    #[error("error-session-exists")]
    Exists(PathBuf),
    #[error("error-session-io")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
}

#[must_use]
pub fn session_path(dir: &Path, name: &SessionName) -> PathBuf {
    dir.join(format!("{}.json", name.as_str()))
}

/// The session of the file `name`. The file name is its name: a file the user copied still holds
/// the name of the original.
///
/// # Errors
/// [`SessionFileError`] when the file is missing, unreadable, corrupt, too large or newer.
pub fn read_session(dir: &Path, name: &SessionName) -> Result<SavedSession, SessionFileError> {
    let path = session_path(dir, name);
    let raw = read_raw(&path)?;
    let mut session = decode(&path, raw)?;
    session.name = name.clone();
    Ok(session)
}

/// Checks that `text`, the content of the session file `path`, reads as a session.
///
/// # Errors
/// The errors [`read_session`] gives for the content of a file.
pub fn check_session(path: &Path, text: &str) -> Result<(), SessionFileError> {
    let raw = serde_json::from_str(text).map_err(|_| SessionFileError::Corrupt(path.to_owned()))?;
    decode(path, raw).map(drop)
}

/// A listed session file: its name, and its contents or the reason it cannot be read.
pub type ListedSession = (SessionName, Result<SavedSession, SessionFileError>);

/// Every session file in `dir`, sorted by name, each with its contents or the reason it cannot
/// be read; a file whose stem is not a session name is skipped. A missing folder lists nothing.
///
/// # Errors
/// [`SessionFileError::Io`] when the folder exists but cannot be listed.
pub fn list_sessions(dir: &Path) -> Result<Vec<ListedSession>, SessionFileError> {
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(source) => return Err(io_error(dir, source)),
    };
    let mut names: Vec<SessionName> = entries
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let path = entry.path();
            (path.extension()? == "json")
                .then(|| SessionName::new(path.file_stem()?.to_str()?).ok())
                .flatten()
        })
        .collect();
    names.sort_by(|a, b| a.as_str().cmp(b.as_str()));
    Ok(names
        .into_iter()
        .map(|name| {
            let session = read_session(dir, &name);
            (name, session)
        })
        .collect())
}

/// The `.json` files in `dir` that [`list_sessions`] skips because no session can have their name,
/// sorted. Hidden files, which the system and sync tools leave, do not count.
#[must_use]
pub fn misnamed_session_files(dir: &Path) -> Vec<String> {
    let mut files: Vec<String> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .filter(|entry| entry.path().is_file())
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|file| {
            !file.starts_with('.')
                && file
                    .strip_suffix(".json")
                    .is_some_and(|stem| SessionName::new(stem).is_err())
        })
        .collect();
    files.sort();
    files
}

/// Writes atomically with owner-only permissions, refusing to replace a file it cannot read.
///
/// # Errors
/// [`SessionFileError`] when the session is too large, the existing file is unreadable,
/// or the folder or file cannot be written.
pub fn write_session(dir: &Path, session: &SavedSession) -> Result<(), SessionFileError> {
    write_session_with_replace(dir, session, true)
}

/// Writes a session atomically, creating it exclusively unless replacement is allowed.
///
/// # Errors
/// Returns [`SessionFileError::Exists`] if another writer claimed the name and
/// replacement is disabled, or the errors of [`write_session`].
pub fn write_session_with_replace(
    dir: &Path,
    session: &SavedSession,
    replace: bool,
) -> Result<(), SessionFileError> {
    let path = session_path(dir, &session.name);
    if session.entries.len() > SESSION_MAX_ENTRIES {
        return Err(SessionFileError::TooLarge(path));
    }
    if replace {
        match read_session(dir, &session.name) {
            Ok(_) | Err(SessionFileError::NotFound(_)) => {}
            Err(error) => return Err(error),
        }
    }
    let raw = serde_json::to_value(session).map_err(|_| SessionFileError::Corrupt(path.clone()))?;
    write_raw(&path, &raw, replace)
}

/// Renames a session, keeping every field of its file, including fields this version
/// does not know.
///
/// # Errors
/// [`SessionFileError::Exists`] when `to` is taken, or the errors of [`read_session`].
pub fn rename_session(
    dir: &Path,
    from: &SessionName,
    to: &SessionName,
) -> Result<(), SessionFileError> {
    let staged = stage_session_rename(dir, from, to)?;
    if let Err(error) = staged.finish() {
        staged.cancel()?;
        return Err(error);
    }
    Ok(())
}

/// Stages a rename without removing the source, preserving unknown fields.
///
/// # Errors
/// Returns the source read error or the exclusive destination write error.
pub fn copy_session(
    dir: &Path,
    from: &SessionName,
    to: &SessionName,
) -> Result<(), SessionFileError> {
    stage_session_rename(dir, from, to).map(drop)
}

/// The exact files involved while a shortcut moves to the new session name.
pub struct StagedSessionRename {
    source: PathBuf,
    original: Vec<u8>,
    destination: PathBuf,
    published: Vec<u8>,
}

impl StagedSessionRename {
    /// Removes the original only while both files still match the copy.
    ///
    /// # Errors
    /// Returns a file error if either file changed or removal failed.
    pub fn finish(&self) -> Result<(), SessionFileError> {
        unchanged(&self.destination, &self.published)?;
        unchanged(&self.source, &self.original)?;
        std::fs::remove_file(&self.source).map_err(|error| io_error(&self.source, error))
    }

    /// Removes the staged copy after a failed rename.
    ///
    /// # Errors
    /// Returns a file error if the copy changed or removal failed.
    pub fn cancel(self) -> Result<(), SessionFileError> {
        unchanged(&self.destination, &self.published)?;
        std::fs::remove_file(&self.destination).map_err(|error| io_error(&self.destination, error))
    }
}

fn unchanged(path: &Path, expected: &[u8]) -> Result<(), SessionFileError> {
    if read_bytes(path)? != expected {
        return Err(io_error(path, io::ErrorKind::InvalidData.into()));
    }
    Ok(())
}

/// Copies a session and keeps the bytes needed to finish or cancel the rename.
///
/// # Errors
/// Returns the source read error or the exclusive destination write error.
pub fn stage_session_rename(
    dir: &Path,
    from: &SessionName,
    to: &SessionName,
) -> Result<StagedSessionRename, SessionFileError> {
    let source = session_path(dir, from);
    let original = read_bytes(&source)?;
    let mut raw = parse_raw(&source, &original)?;
    decode(&source, raw.clone())?;
    if let Value::Object(fields) = &mut raw {
        fields.insert("name".into(), Value::String(to.as_str().to_owned()));
    }
    let destination = session_path(dir, to);
    let published = write_copy(&destination, &raw, false)?;
    Ok(StagedSessionRename {
        source,
        original,
        destination,
        published,
    })
}

/// Deletes a session file; a file that cannot be read is deleted only with `force`.
///
/// # Errors
/// [`SessionFileError::NotFound`], the read errors without `force`, or the removal error.
pub fn delete_session(dir: &Path, name: &SessionName, force: bool) -> Result<(), SessionFileError> {
    let path = session_path(dir, name);
    match read_session(dir, name) {
        Ok(_) => {}
        Err(SessionFileError::NotFound(path)) => return Err(SessionFileError::NotFound(path)),
        Err(_) if force => {}
        Err(error) => return Err(error),
    }
    std::fs::remove_file(&path).map_err(|source| io_error(&path, source))
}

pub(crate) fn read_raw(path: &Path) -> Result<Value, SessionFileError> {
    parse_raw(path, &read_bytes(path)?)
}

fn parse_raw(path: &Path, bytes: &[u8]) -> Result<Value, SessionFileError> {
    serde_json::from_slice(bytes).map_err(|_| SessionFileError::Corrupt(path.to_owned()))
}

fn read_bytes(path: &Path) -> Result<Vec<u8>, SessionFileError> {
    let file = std::fs::File::open(path).map_err(|source| io_error(path, source))?;
    let mut bytes = Vec::new();
    file.take(SESSION_FILE_MAX_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|source| io_error(path, source))?;
    if bytes.len() as u64 > SESSION_FILE_MAX_BYTES {
        return Err(SessionFileError::TooLarge(path.to_owned()));
    }
    Ok(bytes)
}

fn decode(path: &Path, raw: Value) -> Result<SavedSession, SessionFileError> {
    let version = raw
        .get("version")
        .and_then(Value::as_u64)
        .ok_or_else(|| SessionFileError::Corrupt(path.to_owned()))?;
    if version > u64::from(SESSION_FORMAT_VERSION) {
        return Err(SessionFileError::Version {
            path: path.to_owned(),
            found: version,
        });
    }
    let session: SavedSession =
        serde_json::from_value(raw).map_err(|_| SessionFileError::Corrupt(path.to_owned()))?;
    if session.entries.len() > SESSION_MAX_ENTRIES {
        return Err(SessionFileError::TooLarge(path.to_owned()));
    }
    Ok(session)
}

/// `tempfile` creates the temporary file with mode 0600 on Unix, so the session keeps it.
pub(crate) fn write_raw(path: &Path, raw: &Value, replace: bool) -> Result<(), SessionFileError> {
    write_copy(path, raw, replace).map(drop)
}

fn write_copy(path: &Path, raw: &Value, replace: bool) -> Result<Vec<u8>, SessionFileError> {
    let bytes =
        serde_json::to_vec_pretty(raw).map_err(|_| SessionFileError::Corrupt(path.into()))?;
    if bytes.len() as u64 > SESSION_FILE_MAX_BYTES {
        return Err(SessionFileError::TooLarge(path.to_owned()));
    }
    let failed = |source| io_error(path, source);
    let parent = path.parent().unwrap_or(Path::new("."));
    std::fs::create_dir_all(parent).map_err(failed)?;
    let mut temp = NamedTempFile::new_in(parent).map_err(failed)?;
    temp.write_all(&bytes).map_err(failed)?;
    temp.as_file().sync_all().map_err(failed)?;
    if replace {
        crate::replace_file(temp, path).map_err(failed)?;
        return Ok(bytes);
    }
    match publish_new(temp, path, &bytes, |temp| {
        temp.persist_noclobber(path)
            .map(drop)
            .map_err(|refused| refused.error)
    }) {
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
            Err(SessionFileError::Exists(path.to_owned()))
        }
        published => published.map_err(failed).map(|()| bytes),
    }
}

/// Gives the finished `temp` the name `path` with `publish`, only if nothing has that name.
///
/// Some file systems have neither an exclusive rename nor hard links, and each system reports
/// that with another error. After any refusal but a taken name, the file is created under its
/// own name, which also fails when the name is taken; dropping it before `keep` removes it.
fn publish_new(
    temp: NamedTempFile,
    path: &Path,
    bytes: &[u8],
    publish: impl FnOnce(NamedTempFile) -> io::Result<()>,
) -> io::Result<()> {
    match publish(temp) {
        Err(error) if error.kind() != io::ErrorKind::AlreadyExists => {}
        published => return published,
    }
    let mut file = tempfile::Builder::new()
        .prefix(path.file_name().unwrap_or_default())
        .rand_bytes(0)
        .tempfile_in(path.parent().unwrap_or(Path::new(".")))?;
    file.write_all(bytes)?;
    file.as_file().sync_all()?;
    file.keep().map(drop).map_err(|refused| refused.error)
}

pub(crate) fn io_error(path: &Path, source: std::io::Error) -> SessionFileError {
    if source.kind() == std::io::ErrorKind::NotFound {
        SessionFileError::NotFound(path.to_owned())
    } else {
        SessionFileError::Io {
            path: path.to_owned(),
            source,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_session_needs_no_exclusive_rename_and_no_hard_link() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("desk.json");
        let save = |bytes: &[u8]| {
            let temp = NamedTempFile::new_in(dir.path()).unwrap();
            publish_new(temp, &path, bytes, |_| {
                Err(io::ErrorKind::Unsupported.into())
            })
        };

        save(b"first").unwrap();
        let refused = save(b"second").unwrap_err();

        assert_eq!(refused.kind(), io::ErrorKind::AlreadyExists);
        assert_eq!(std::fs::read(&path).unwrap(), b"first");
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
    }
}
