// SPDX-License-Identifier: GPL-3.0-or-later
//! Editing the entries of a parsed document in place.

use std::str::FromStr;

use yaml_edit::{Mapping, MappingEntry, YamlFile};

use super::Entries;
use super::find::{Found, Unaddressable, find_entry, key_text, remove_entry};
use super::null_root::strip_null_root;
use crate::error::serialization_error;
use crate::{ConfigError, RawValue};

/// Edits `existing` in place, so the comments, order and line endings of the
/// file stay, and returns the text it now holds.
pub(super) fn edit(
    existing: &str,
    encoded: &str,
    held: &Entries,
    wanted: &Entries,
    defaults: &Entries,
) -> Result<String, ConfigError> {
    let file = YamlFile::from_str(existing).map_err(serialization_error)?;
    let canonical = YamlFile::from_str(encoded).map_err(serialization_error)?;
    let Some(source) = canonical
        .document()
        .and_then(|document| document.as_mapping())
    else {
        return Err(ConfigError::NotEditableInPlace);
    };
    let document = file.ensure_document();
    let Some(target) = document.as_mapping() else {
        // The document holds no mapping: the settings take the place of the
        // nothing it held.
        return write_into_empty(existing, &source, held, wanted, defaults);
    };
    if !patch(&target, &source, held, wanted, defaults) {
        return Err(ConfigError::NotEditableInPlace);
    }
    Ok(file.to_string())
}

/// Writes the settings into a document that holds no mapping, keeping the
/// comments of the file around them.
pub(super) fn write_into_empty(
    existing: &str,
    source: &Mapping,
    held: &Entries,
    wanted: &Entries,
    defaults: &Entries,
) -> Result<String, ConfigError> {
    let pending = pending_entries(source, held, wanted, defaults);
    if pending.is_empty() {
        return Ok(existing.to_owned());
    }
    // A null root (`~`) cannot hold a mapping: it is written out and the
    // settings take its place.
    let text = strip_null_root(existing).unwrap_or_else(|| existing.to_owned());
    let file = YamlFile::from_str(&text).map_err(serialization_error)?;
    let document = file.ensure_document();
    for entry in pending {
        let (Some(name), Some(value)) = (entry.key_node(), entry.value_node()) else {
            continue;
        };
        if !document.set(&name, &value) {
            return Err(ConfigError::NotEditableInPlace);
        }
    }
    Ok(file.to_string())
}

/// Edits `target`, which says `held`, to say `wanted`, copying each changed
/// value from `source`, the canonical rendering of `wanted`. `defaults` is
/// what a key the file lacks already means; it is empty below the top level.
/// Returns whether every change could be made.
pub(super) fn patch(
    target: &Mapping,
    source: &Mapping,
    held: &Entries,
    wanted: &Entries,
    defaults: &Entries,
) -> bool {
    for key in held.keys().filter(|key| !wanted.contains_key(*key)) {
        if !remove_entry(target, key) {
            return false;
        }
    }
    for (key, value) in wanted {
        let have = held.get(key);
        if have == Some(value) || (have.is_none() && defaults.get(key) == Some(value)) {
            continue;
        }
        // A mapping that stays a mapping is edited entry by entry, so the
        // comments between its neighbours survive too.
        if let (Some(RawValue::Mapping(have)), RawValue::Mapping(want)) = (have, value)
            && !have.is_empty()
            && !want.is_empty()
            && let (Some(inner_target), Some(inner_source)) = (
                target.get_mapping(key.as_str()),
                source.get_mapping(key.as_str()),
            )
        {
            if !patch(&inner_target, &inner_source, have, want, &Entries::new()) {
                return false;
            }
            continue;
        }
        if !write_value(target, source, key) {
            return false;
        }
    }
    true
}

/// Writes the value the configuration holds for `key` into `target`, taking
/// the spelling of the value from `source`, the canonical rendering.
pub(super) fn write_value(target: &Mapping, source: &Mapping, key: &str) -> bool {
    let Some(entry) = source
        .entries()
        .find(|entry| key_text(entry).as_deref() == Some(key))
    else {
        return false;
    };
    let (Some(name), Some(replacement)) = (entry.key_node(), entry.value_node()) else {
        return false;
    };
    match find_entry(target, key) {
        Ok(Found::ByKey) | Ok(Found::Absent) => {
            target.set(&name, &replacement);
            true
        }
        // The editor cannot address the entry by its key, but the file spells
        // the key as text: the value is written into the entry the file holds,
        // keeping the spelling of the key.
        Ok(Found::ByText(entry)) => {
            entry.set_value(replacement, target.is_flow_style());
            true
        }
        Err(Unaddressable::DuplicateText | Unaddressable::UnreadableKey) => false,
    }
}

/// The entries of the canonical rendering the configuration changes: the value
/// of each differs from what the file holds, and the file has no value of its
/// own to keep.
pub(super) fn pending_entries(
    source: &Mapping,
    held: &Entries,
    wanted: &Entries,
    defaults: &Entries,
) -> Vec<MappingEntry> {
    let mut pending = Vec::new();
    for entry in source.entries() {
        let Some(key) = key_text(&entry) else {
            continue;
        };
        let Some(value) = wanted.get(&key) else {
            continue;
        };
        let have = held.get(&key);
        if have == Some(value) || (have.is_none() && defaults.get(&key) == Some(value)) {
            continue;
        }
        pending.push(entry);
    }
    pending
}
