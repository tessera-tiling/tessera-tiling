// SPDX-License-Identifier: GPL-3.0-or-later
//! Encoding a configuration into a document, and parsing documents.

use std::collections::BTreeMap;
use std::path::Path;

use serde::Deserialize;

use super::decode::scalar_document;
use crate::bindings::{Bindings, is_binding_key};
use crate::schema::is_known_key;
use crate::{AppConfig, ConfigError, RawValue};

pub(crate) fn encode_config(path: &Path, config: &AppConfig) -> Result<String, ConfigError> {
    if let Some(key) = config
        .extra
        .keys()
        .find(|key| key.as_str() != "floating" && is_known_key(key))
    {
        return Err(ConfigError::Serialize {
            message: format!("extension duplicates decoded key: {key}"),
        });
    }
    validate_extensions(&config.extra, path)?;

    let document = scalar_document(
        config,
        crate::windows_rules::floating::encode(config).map_err(|error| error.in_file(path))?,
        config
            .extra
            .iter()
            .filter(|(key, _)| key.as_str() != "floating")
            .map(|(key, value)| (key.clone(), value.clone()))
            .collect(),
    );

    serde_saphyr::to_string(&document).map_err(crate::error::serialization_error)
}

pub(super) fn validate_extensions(
    raw: &BTreeMap<String, RawValue>,
    path: &Path,
) -> Result<(), ConfigError> {
    crate::preferences::preferences_from_raw(raw)
        .and_then(|_| Bindings::from_raw(raw))
        .map(|_| ())
        .map_err(|error| error.in_file(path))
}

/// Parses a whole configuration document; an empty or comment-only one is a
/// configuration that says nothing and yields `T::default()`.
pub(super) fn parse_document<T>(text: &str, path: &Path) -> Result<T, ConfigError>
where
    T: Default + for<'de> Deserialize<'de>,
{
    let document: Option<T> = parse(text, path)?;
    Ok(document.unwrap_or_default())
}

/// Parses a document into its generic top-level view, the one extensions are
/// validated and stored from.
///
/// Preferences accept YAML 1.1 boolean words (`yes`, `off`), so the raw map
/// keeps them as booleans; only binding keys spelled like one (`n`, `on`)
/// are restored as text. `strict_booleans` would break the preferences.
pub(crate) fn parse_raw(
    text: &str,
    path: &Path,
) -> Result<BTreeMap<String, RawValue>, ConfigError> {
    let mut raw: BTreeMap<String, RawValue> = parse_document(text, path)?;
    recover_literal_keys(text, &mut raw);
    Ok(raw)
}

/// Parses `text` into `T`, mapping a `serde-saphyr` failure onto
/// [`ConfigError::Parse`].
pub(crate) fn parse<T>(text: &str, path: &Path) -> Result<T, ConfigError>
where
    T: for<'de> Deserialize<'de>,
{
    serde_saphyr::from_str(text).map_err(|error| ConfigError::Parse {
        path: path.to_path_buf(),
        line: error
            .location()
            .and_then(|loc| usize::try_from(loc.line()).ok())
            .filter(|n| *n > 0),
        message: error
            .without_snippet()
            .to_string()
            .lines()
            .collect::<Vec<_>>()
            .join(" "),
    })
}

/// Recovers literal textual key names (such as `n`, `y`, `yes`, `no`, `on`, `off`)
/// that YAML 1.1 parsers coerce into booleans, restoring them as [`RawValue::String`].
/// The text is walked again only while such a key is left to restore.
fn recover_literal_keys(text: &str, raw: &mut BTreeMap<String, RawValue>) {
    use serde_saphyr::granit_parser::{Event, Parser};

    let mut coerced: BTreeMap<&str, &mut RawValue> = raw
        .iter_mut()
        .filter(|(command, _)| is_binding_key(command))
        .filter_map(|(command, value)| match value {
            RawValue::Mapping(map) => Some((command.as_str(), map.get_mut("key")?)),
            _ => None,
        })
        .filter(|(_, key)| matches!(key, RawValue::Bool(_)))
        .collect();
    // The key that waits for its value in each open collection.
    let mut pending: Vec<Option<String>> = Vec::new();
    let mut events = Parser::new_from_str(text);
    while !coerced.is_empty()
        && let Some(Ok((event, _))) = events.next()
    {
        // The text of the node that fills the next slot; a collection or an alias has none.
        let node = match event {
            Event::MappingStart { .. } | Event::SequenceStart { .. } => {
                pending.push(None);
                continue;
            }
            Event::MappingEnd { .. } | Event::SequenceEnd { .. } => {
                pending.pop();
                None
            }
            Event::Scalar { value, .. } => Some(value),
            // Skipping an alias would read every later key and value one node off.
            Event::Alias { .. } => None,
            _ => continue,
        };
        if let Some(key) = pending.last_mut() {
            match (key.take(), node) {
                (None, node) => *key = Some(node.unwrap_or_default().into_owned()),
                (Some(field), Some(value)) if field == "key" => {
                    if let [Some(command), _] = pending.as_slice()
                        && let Some(literal) = coerced.remove(command.as_str())
                    {
                        *literal = RawValue::String(value.into_owned());
                    }
                }
                _ => {}
            }
        }
    }
}
