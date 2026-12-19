// SPDX-License-Identifier: GPL-3.0-or-later
//! Writing out aliases an edit would otherwise change the meaning of.

use std::path::Path;
use std::str::FromStr;

use yaml_edit::{Mapping, YamlFile};

use super::Entries;
use super::find::key_text;
use crate::codec::parse_raw;
use crate::error::serialization_error;
use crate::{ConfigError, RawValue};

/// Writes out the aliases of `edited` whose value no longer says what the
/// configuration says, as the literal they had.
pub(super) fn repair_aliases(
    path: &Path,
    edited: &str,
    encoded: &str,
    wanted: &Entries,
) -> Result<Option<String>, ConfigError> {
    let Ok(parsed) = parse_raw(edited, path) else {
        return Ok(None);
    };
    let file = YamlFile::from_str(edited).map_err(serialization_error)?;
    let Some(target) = file.document().and_then(|document| document.as_mapping()) else {
        return Ok(None);
    };
    let canonical = YamlFile::from_str(encoded).map_err(serialization_error)?;
    let Some(source) = canonical
        .document()
        .and_then(|document| document.as_mapping())
    else {
        return Ok(None);
    };
    if !repair_mapping(&target, &source, &parsed, wanted) {
        return Ok(None);
    }
    Ok(Some(file.to_string()))
}

/// Writes out the aliases of `target` whose value no longer says what the
/// configuration says, as the literal they had.
pub(super) fn repair_mapping(
    target: &Mapping,
    source: &Mapping,
    parsed: &Entries,
    wanted: &Entries,
) -> bool {
    let mut repaired = false;
    for entry in target.entries() {
        let Some(key) = key_text(&entry) else {
            continue;
        };
        let Some(value) = entry.value_node() else {
            continue;
        };
        if value.is_alias() {
            let (Some(have), Some(want)) = (parsed.get(&key), wanted.get(&key)) else {
                continue;
            };
            if have == want {
                continue;
            }
            let Some(source_entry) = source
                .entries()
                .find(|entry| key_text(entry).as_deref() == Some(key.as_str()))
            else {
                continue;
            };
            let Some(replacement) = source_entry.value_node() else {
                continue;
            };
            entry.set_value(replacement, target.is_flow_style());
            repaired = true;
            continue;
        }
        let (
            Some(RawValue::Mapping(parsed_inner)),
            Some(RawValue::Mapping(wanted_inner)),
            Some(source_inner),
            Some(target_inner),
        ) = (
            parsed.get(&key),
            wanted.get(&key),
            source.get_mapping(key.as_str()),
            target.get_mapping(key.as_str()),
        )
        else {
            continue;
        };
        if repair_mapping(&target_inner, &source_inner, parsed_inner, wanted_inner) {
            repaired = true;
        }
    }
    repaired
}
