// SPDX-License-Identifier: GPL-3.0-or-later
//! Private crash recovery. No titles, window handles or launch data.
use crate::session_files::{SessionFileError, io_error, read_raw, write_raw};
use std::path::Path;
use tessera_core::{geometry::Rect, observed::InitialFrame};

pub const LIMIT: usize = 256;
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Entry {
    pub class: String,
    pub last: Rect,
    /// Last observation when a pending move supplied `last` at relaunch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before_order: Option<Rect>,
    pub first: InitialFrame,
    /// What the user chose for the window: floated, tiled (`false`), or nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user_float: Option<bool>,
    /// The client size the window had before Tessera tiled it, or nothing when it never was a tile.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub own_size: Option<(u32, u32)>,
}

/// Reads a bounded list, treating absence as a clean start.
pub fn load(path: &Path) -> Result<Vec<Entry>, SessionFileError> {
    let value = match read_raw(path) {
        Err(SessionFileError::NotFound(_)) => return Ok(Vec::new()),
        result => result?,
    };
    let rows: Vec<Entry> =
        serde_json::from_value(value).map_err(|_| SessionFileError::Corrupt(path.into()))?;
    if rows.len() > LIMIT {
        return Err(SessionFileError::TooLarge(path.into()));
    }
    Ok(rows)
}

/// Replaces the entire list atomically or clears it after recovery.
pub fn save(path: &Path, rows: &[Entry]) -> Result<(), SessionFileError> {
    if rows.is_empty() {
        return match std::fs::remove_file(path) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            result => result.map_err(|e| io_error(path, e)),
        };
    }
    if rows.len() > LIMIT {
        return Err(SessionFileError::TooLarge(path.into()));
    }
    let value = serde_json::to_value(rows).map_err(|_| SessionFileError::Corrupt(path.into()))?;
    write_raw(path, &value, true)
}
