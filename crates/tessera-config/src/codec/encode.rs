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
fn recover_literal_keys(text: &str, raw: &mut BTreeMap<String, RawValue>) {
    use serde_saphyr::granit_parser::{Event, Parser};

    enum Container {
        Mapping(Option<String>),
        Sequence,
    }

    let mut stack = Vec::new();

    let parser = Parser::new_from_str(text);
    for next in parser {
        let (ev, _span) = match next {
            Ok(pair) => pair,
            Err(_) => return,
        };

        match ev {
            Event::MappingStart { .. } => {
                stack.push(Container::Mapping(None));
            }
            Event::MappingEnd { .. } => {
                stack.pop();
                if let Some(Container::Mapping(parent_key)) = stack.last_mut() {
                    parent_key.take();
                }
            }
            Event::SequenceStart { .. } => {
                stack.push(Container::Sequence);
            }
            Event::SequenceEnd { .. } => {
                stack.pop();
                if let Some(Container::Mapping(parent_key)) = stack.last_mut() {
                    parent_key.take();
                }
            }
            Event::Scalar { value: val, .. } => {
                if let Some(Container::Mapping(current_key)) = stack.last_mut() {
                    if let Some(key) = current_key.take() {
                        if key == "key"
                            && stack.len() == 2
                            && let Container::Mapping(Some(top_cmd)) = &stack[0]
                            && is_binding_key(top_cmd)
                            && let Some(RawValue::Mapping(map)) = raw.get_mut(top_cmd)
                            && let Some(RawValue::Bool(_)) = map.get("key")
                        {
                            map.insert("key".into(), RawValue::String(val.into_owned()));
                        }
                    } else {
                        *current_key = Some(val.into_owned());
                    }
                }
            }
            _ => {}
        }
    }
}
