// SPDX-License-Identifier: GPL-3.0-or-later
//! The configuration as folder sync sees it: the Shared keys of a document
//! minus the keys this machine pins (`sync-local-keys`), the `shared.yml`
//! codec, and the apply of an imported key set. Which key is Shared is decided
//! by [`tessera_core::sync::class_of`]; this module only names the keys.

use std::collections::BTreeMap;
use std::path::Path;
use std::str::FromStr;

use tessera_core::actions::ids::{SELECT_LAYOUT_PREFIX, SELECT_LAYOUT_SUFFIX};
use tessera_core::sync::snapshot::cap_of;
use tessera_core::sync::{ConfigKey as SyncKey, is_synced};

use crate::bindings::is_binding_key;
use crate::codec::{decode_config, parse_raw};
use crate::{AppConfig, ConfigError, RawValue};

/// The Local list of Shared keys this machine neither exports nor imports.
pub const SYNC_LOCAL_KEYS: &str = "sync-local-keys";

/// Whether `name` is a shortcut for a layout whose name no synced script can have, such as one with a
/// path in it. No computer takes such a key from another one or passes it on.
fn is_for_no_script(name: &str) -> bool {
    let layout = name.strip_prefix(SELECT_LAYOUT_PREFIX);
    let layout = layout.and_then(|name| name.strip_suffix(SELECT_LAYOUT_SUFFIX));
    layout.is_some_and(|layout| cap_of(&format!("layouts/{layout}.js")).is_none())
}

/// The sync key of a YAML key; `None` for a key the codec does not know or that never syncs.
fn sync_key(name: &str) -> Option<SyncKey> {
    SyncKey::from_str(name)
        .ok()
        .or_else(|| (is_binding_key(name) && !is_for_no_script(name)).then_some(SyncKey::Binding))
}

/// The keys `config` pins as Local.
fn pinned(config: &AppConfig) -> Vec<SyncKey> {
    match config.extra.get(SYNC_LOCAL_KEYS) {
        Some(RawValue::Sequence(names)) => names
            .iter()
            .filter_map(|name| match name {
                RawValue::String(name) => sync_key(name),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    }
}

/// The keys of `config` this machine exports, by YAML name. `path` only names
/// the file in errors.
///
/// # Errors
/// [`ConfigError`] when `config` cannot be encoded.
pub fn shared_keys(
    path: &Path,
    config: &AppConfig,
) -> Result<BTreeMap<String, RawValue>, ConfigError> {
    let pinned = pinned(config);
    let mut keys = config.document(path)?;
    keys.retain(|name, _| is_synced(sync_key(name), &pinned));
    Ok(keys)
}

/// The text of `shared.yml` for `keys`.
///
/// # Errors
/// [`ConfigError::Serialize`] when a value cannot be written as YAML.
pub fn encode_shared(keys: &BTreeMap<String, RawValue>) -> Result<String, ConfigError> {
    serde_saphyr::to_string(keys).map_err(crate::error::serialization_error)
}

/// Whether this machine exports and imports `name`: a Shared key `config` does not pin.
#[must_use]
pub fn is_synced_here(name: &str, config: &AppConfig) -> bool {
    is_synced(sync_key(name), &pinned(config))
}

/// Whether `name` is a Shared key this version knows.
fn is_shared(name: &str) -> bool {
    is_synced(sync_key(name), &[])
}

/// The Shared keys of another machine's `shared.yml`; every other key in it is
/// dropped, so a synced file never carries a Local key here.
///
/// # Errors
/// [`ConfigError::Parse`] when `text` is not a YAML mapping, or names a value with an anchor:
/// [`encode_shared`] never does, and a few nested ones take seconds to read.
pub fn decode_shared(text: &str, path: &Path) -> Result<BTreeMap<String, RawValue>, ConfigError> {
    let no_anchor = serde_saphyr::options! {
        budget: serde_saphyr::budget! { max_anchors: 0, max_aliases: 0 },
    };
    serde_saphyr::from_str_with_options::<Option<serde::de::IgnoredAny>>(text, no_anchor).map_err(
        |error| ConfigError::Parse {
            line: error
                .location()
                .and_then(|at| usize::try_from(at.line()).ok())
                .filter(|line| *line > 0),
            path: path.to_path_buf(),
            message: error.to_string(),
        },
    )?;
    let mut keys = parse_raw(text, path)?;
    keys.retain(|name, _| is_shared(name));
    Ok(keys)
}

/// `config` with the imported `changes` applied: `Some` sets a key, `None`
/// removes it. Keys that are Local or pinned on this machine are left
/// untouched. Save the result with [`crate::save_with`] over the text it was
/// read from, so comments and unknown keys stay in one atomic write.
///
/// # Errors
/// [`ConfigError`] when the result does not encode or decode.
pub fn apply_shared(
    path: &Path,
    config: &AppConfig,
    changes: &BTreeMap<String, Option<RawValue>>,
) -> Result<AppConfig, ConfigError> {
    let pinned = pinned(config);
    let mut keys = config.document(path)?;
    for (name, value) in changes {
        if !is_synced(sync_key(name), &pinned) {
            continue;
        }
        match value {
            Some(value) => keys.insert(name.clone(), value.clone()),
            None => keys.remove(name),
        };
    }
    let text = encode_shared(&keys)?;
    decode_config(&text, path).map(|(config, _)| config)
}
