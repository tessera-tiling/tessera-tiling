// SPDX-License-Identifier: GPL-3.0-or-later
//! Read the merge and its unresolved choices before restoring or publishing files.
use super::*;

pub(super) struct Records {
    pub(super) base: Base,
    pub(super) conflicts: Vec<ConflictRecord>,
}

#[derive(Clone, Copy)]
pub(super) enum Purpose {
    Display,
    Update,
}

fn read_json<T>(
    purpose: Purpose,
    file: &Path,
    decode: impl FnOnce(serde_json::Value) -> serde_json::Result<T>,
) -> Result<Option<T>, SyncError> {
    let bytes = match std::fs::read(file) {
        Ok(bytes) => bytes,
        Err(error) if local::is_gone(file, &error) => return Ok(None),
        Err(_) => return Err(SyncError::Unread(file.to_owned())),
    };
    let object = serde_json::from_slice(&bytes).map(serde_json::Value::Object);
    match object.and_then(decode) {
        Ok(value) => Ok(Some(value)),
        Err(_) => {
            // Keep the original in place so the next poll cannot mistake it for a first run.
            let copy = file.with_extension("invalid");
            if matches!(purpose, Purpose::Update)
                && !copy.try_exists().map_err(file_error(&copy))?
            {
                stage_write(&copy, &bytes)?
                    .persist_noclobber(&copy)
                    .map_err(|error| file_error(&copy)(error.error))?;
            }
            Err(SyncError::Unread(file.to_owned()))
        }
    }
}

fn decode_base(file: serde_json::Value) -> serde_json::Result<Base> {
    let older = file.get("edits").is_none();
    let mut base: Base = serde_json::from_value(file)?;
    if older {
        base.before_update = base.seen.clone();
    }
    Ok(base)
}

impl SyncLink {
    pub(super) fn recorded(&self) -> Result<Records, SyncError> {
        self.read_records(Purpose::Update)
    }

    pub(super) fn read_records(&self, purpose: Purpose) -> Result<Records, SyncError> {
        let file = self.state.base_dir().join(BASE_FILE);
        let mut base = read_json(purpose, &file, decode_base)?.unwrap_or_default();
        // A name this system cannot hold is not a file the user removed.
        base.files.retain(|name, _| self.has_place(name));
        base.edits.retain(|name, _| self.has_place(name));
        base.displaced.retain(|name| self.has_place(name));
        base.unsure.retain(|name| self.has_place(name));
        Ok(Records {
            base,
            conflicts: self.conflicts(purpose)?,
        })
    }

    fn conflicts(&self, purpose: Purpose) -> Result<Vec<ConflictRecord>, SyncError> {
        let dir = self.state.conflicts_dir();
        let entries = match std::fs::read_dir(&dir) {
            Ok(entries) => entries,
            Err(error) if local::is_gone(&dir, &error) => return Ok(Vec::new()),
            Err(_) => return Err(SyncError::Unread(dir)),
        };
        let names = self.file_names();
        let mut records = Vec::new();
        for entry in entries {
            let entry = entry.map_err(|_| SyncError::Unread(dir.clone()))?;
            let path = entry.path();
            if path.extension().is_some_and(|ext| ext == "json")
                && let Some(record) =
                    read_json(purpose, &path, serde_json::from_value::<ConflictRecord>)?
                && self.has_place(&record.key)
                && entry.file_name() == *conflict_name(&record.key, names)
            {
                records.push(record);
            }
        }
        records.sort_by(|a, b| a.key.cmp(&b.key));
        Ok(records)
    }

    pub(super) fn conflict(&self, key: &str) -> Result<Option<ConflictRecord>, SyncError> {
        let names = self.file_names();
        let name = conflict_name(key, names);
        let file = place(&self.state.conflicts_dir(), &name, names)?;
        read_json(Purpose::Update, &file, serde_json::from_value)
    }
}
