// SPDX-License-Identifier: GPL-3.0-or-later
//! Machine-local monitor state. Window numbers here are file-local slots.
use crate::session_files::{SessionFileError, io_error, read_raw, write_raw};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, path::Path};
use tessera_core::{geometry::Rect, layout::WindowId, model::arrangement::ArrangementStore};

#[derive(Default, Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Archive {
    pub store: ArrangementStore,
    pub entries: BTreeMap<WindowId, (String, Rect)>,
    /// Where an outstanding quit request left the window at the last observation.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub last_shown: BTreeMap<WindowId, Rect>,
}
pub fn load(path: &Path) -> Result<Archive, SessionFileError> {
    let raw = match read_raw(path) {
        Err(SessionFileError::NotFound(_)) => return Ok(Archive::default()),
        result => result?,
    };
    let mut archive: Archive =
        serde_json::from_value(raw).map_err(|_| SessionFileError::Corrupt(path.into()))?;
    if archive.entries.len() > crate::first_frames::LIMIT || !archive.store.valid() {
        return Err(SessionFileError::Corrupt(path.into()));
    }
    // New numbers from 1, in the same order: there is always a next one for a new window.
    let slots: BTreeMap<_, _> = archive
        .entries
        .keys()
        .copied()
        .zip((1..).map(WindowId::new))
        .collect();
    archive.store.remap(&slots);
    archive.entries = std::mem::take(&mut archive.entries)
        .into_iter()
        .map(|(slot, row)| (slots[&slot], row))
        .collect();
    archive.last_shown = archive
        .last_shown
        .into_iter()
        .filter_map(|(slot, frame)| Some((*slots.get(&slot)?, frame)))
        .collect();
    Ok(archive)
}
pub fn save(path: &Path, data: &Archive) -> Result<(), SessionFileError> {
    let raw = serde_json::to_value(data).map_err(|_| SessionFileError::Corrupt(path.into()))?;
    write_raw(path, &raw, true)
}
pub fn clear(path: &Path) -> Result<(), SessionFileError> {
    match std::fs::remove_file(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        other => other.map_err(|e| io_error(path, e)),
    }
}
