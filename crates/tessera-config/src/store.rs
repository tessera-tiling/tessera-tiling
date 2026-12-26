// SPDX-License-Identifier: GPL-3.0-or-later
//! Reading and writing the configuration file: path selection, atomic save,
//! the three-way merge and the in-place edit that keeps comments.

use std::collections::BTreeMap;
use std::path::Path;

use crate::codec::{decode_config, encode_config, parse};
use crate::{AppConfig, ConfigError, RawValue};

mod config_text;
pub mod paths;
pub mod persistence;
pub(crate) mod preserve;

/// Three-way merge of configurations: `base` is what the file held when the
/// caller last read or wrote it, `ours` is the caller's copy with its changes
/// since, and `theirs` is what the file holds now, edited by someone else.
///
/// The documents are compared value by value, down through nested mappings
/// (`tessera-workspace-layouts`, its `outputs`): what only one side changed is
/// taken from it, and where both changed the same value `ours` wins, because
/// it is the change being saved. `path` only names the file in errors.
pub fn merge_config(
    path: &Path,
    base: &AppConfig,
    ours: &AppConfig,
    theirs: &AppConfig,
) -> Result<AppConfig, ConfigError> {
    let document = |config: &AppConfig| -> Result<BTreeMap<String, RawValue>, ConfigError> {
        parse(&encode_config(path, config)?, path)
    };
    let merged = merge_mappings(&document(base)?, &document(ours)?, &document(theirs)?);
    let text = serde_saphyr::to_string(&merged).map_err(crate::error::serialization_error)?;
    decode_config(&text, path).map(|(config, _)| config)
}

fn merge_mappings(
    base: &BTreeMap<String, RawValue>,
    ours: &BTreeMap<String, RawValue>,
    theirs: &BTreeMap<String, RawValue>,
) -> BTreeMap<String, RawValue> {
    let keys: std::collections::BTreeSet<&String> = base
        .keys()
        .chain(ours.keys())
        .chain(theirs.keys())
        .collect();
    keys.into_iter()
        .filter_map(|key| {
            merge_values(base.get(key), ours.get(key), theirs.get(key))
                .map(|value| (key.clone(), value))
        })
        .collect()
}

fn merge_values(
    base: Option<&RawValue>,
    ours: Option<&RawValue>,
    theirs: Option<&RawValue>,
) -> Option<RawValue> {
    if ours == base {
        return theirs.cloned();
    }
    if theirs == base {
        return ours.cloned();
    }
    match (base, ours, theirs) {
        (
            Some(RawValue::Mapping(base)),
            Some(RawValue::Mapping(ours)),
            Some(RawValue::Mapping(theirs)),
        ) => Some(RawValue::Mapping(merge_mappings(base, ours, theirs))),
        _ => ours.cloned(),
    }
}
