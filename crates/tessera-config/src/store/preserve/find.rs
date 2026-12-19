// SPDX-License-Identifier: GPL-3.0-or-later
//! Finding and removing the entry of a mapping that holds a key.

use yaml_edit::{Mapping, MappingEntry};

/// Where the entry of a mapping that holds a key is.
pub(super) enum Found {
    /// The editor addresses the entry by its key: the canonical rendering
    /// replaces its value in place.
    ByKey,
    /// The editor cannot address the entry, but the file spells the key as
    /// text: the value is written into the entry the file holds.
    ByText(MappingEntry),
    /// The file holds no entry for the key: it is appended.
    Absent,
}

/// Why the file holds an entry the editor cannot address.
#[derive(Debug, thiserror::Error)]
pub(super) enum Unaddressable {
    #[error("more than one entry spells the key with the same text")]
    DuplicateText,
    #[error("an entry has a key the editor cannot read as text")]
    UnreadableKey,
}

/// The entry of `mapping` that holds `key`. The editor compares keys by what
/// they mean, so a key the file spells as a number (`123`) is found by its
/// text. `Err` means the file holds an entry that cannot be addressed, so
/// writing the value could duplicate it.
pub(super) fn find_entry(mapping: &Mapping, key: &str) -> Result<Found, Unaddressable> {
    let mut by_text: Option<MappingEntry> = None;
    for entry in mapping.entries() {
        if entry.key_matches(key) {
            return Ok(Found::ByKey);
        }
        match key_text(&entry) {
            Some(text) => {
                if text == key {
                    if by_text.is_some() {
                        return Err(Unaddressable::DuplicateText);
                    }
                    by_text = Some(entry);
                }
            }
            // A key the editor cannot read at all: the file may hold the key
            // the configuration knows under a spelling no text search finds.
            None => return Err(Unaddressable::UnreadableKey),
        }
    }
    Ok(match by_text {
        Some(entry) => Found::ByText(entry),
        None => Found::Absent,
    })
}

/// Removes the entry of `mapping` that holds `key`, and reports whether there
/// was one.
pub(super) fn remove_entry(mapping: &Mapping, key: &str) -> bool {
    if mapping.remove(key).is_some() {
        return true;
    }
    match find_entry(mapping, key) {
        Ok(Found::ByText(entry)) => {
            entry.remove();
            true
        }
        _ => false,
    }
}

/// The text a key is spelled with, so a key the file writes as a number
/// (`123`) is found by the name the configuration knows it by.
pub(super) fn key_text(entry: &MappingEntry) -> Option<String> {
    entry
        .key_node()
        .and_then(|node| node.as_scalar().map(|scalar| scalar.as_string()))
}
