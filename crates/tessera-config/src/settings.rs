// SPDX-License-Identifier: GPL-3.0-or-later
//! Conversions between the stored configuration and the neutral
//! `tessera-settings` values the preferences window reads, and the stored value of each key
//! beside its default.

use std::collections::BTreeMap;
use std::path::Path;

use tessera_settings::{Settings, StoredValue, UndecodableSection};

use crate::codec::{encode_config, parse, parse_raw};
use crate::{AppConfig, CONFIG_KEYS, ConfigError, ConfigKey, RawValue, ValueType};

/// A key of the registry as a configuration stores it, beside its default.
#[derive(Clone, Debug, PartialEq)]
pub struct StoredKey {
    pub key: &'static str,
    pub value: RawValue,
    /// `None` for a key the registry gives no default.
    pub default: Option<RawValue>,
}

impl AppConfig {
    /// Every key a save writes, by YAML name: the decoded fields and the keys kept in
    /// [`AppConfig::extra`]. `path` only names the file in errors.
    ///
    /// # Errors
    /// [`ConfigError`] when the configuration cannot be encoded.
    pub(crate) fn document(&self, path: &Path) -> Result<BTreeMap<String, RawValue>, ConfigError> {
        parse_raw(&encode_config(path, self)?, path)
    }

    /// Every registry key this configuration has a value for, in registry order.
    ///
    /// # Errors
    /// [`ConfigError`] when the configuration cannot be encoded.
    pub fn stored_keys(&self, path: &Path) -> Result<Vec<StoredKey>, ConfigError> {
        let mut document = self.document(path)?;
        let stored = CONFIG_KEYS.iter().filter_map(|entry| {
            Some(StoredKey {
                key: entry.key,
                value: entry.canonical(document.remove(entry.key)?),
                default: entry.default_value(),
            })
        });
        Ok(stored.collect())
    }
}

impl ConfigKey {
    fn default_value(&self) -> Option<RawValue> {
        let value = parse(self.default?, Path::new(self.key));
        Some(self.canonical(value.expect("a default of the registry is YAML")))
    }

    /// One spelling for values that read the same: `5` for a decimal key is `5.0`, and `off`,
    /// which YAML reads as a boolean, is the option of that name.
    fn canonical(&self, value: RawValue) -> RawValue {
        match (self.value, value) {
            (ValueType::Float { .. }, RawValue::Integer(whole)) => RawValue::Float(whole as f64),
            (ValueType::Enum(_), RawValue::Bool(false)) => RawValue::String("off".to_owned()),
            (_, value) => value,
        }
    }
}

macro_rules! settings_from_config {
    ($($(#[$doc:meta])* $field:ident: $ty:ty = $default:expr, $key:literal, wire($($wire:tt)*);)*) => {
        impl From<&AppConfig> for Settings {
            /// A part the store cannot decode keeps its defaults and is named in
            /// [`Settings::undecodable`].
            fn from(config: &AppConfig) -> Self {
                let mut undecodable = Vec::new();
                let preferences = config.preferences().unwrap_or_else(|_| {
                    undecodable.push(UndecodableSection::Preferences);
                    Default::default()
                });
                let bindings = match config.bindings() {
                    Ok(bindings) => {
 if config.extra.keys().any(|key| crate::bindings::is_command_key(key) && !bindings.commands.contains_key(key)) {
 undecodable.push(UndecodableSection::Command);
 }
 (&bindings).into()
 },
                    Err(_) => {
                        undecodable.push(UndecodableSection::Bindings);
                        Default::default()
                    }
                };
                Self {
                    layouts: config.layouts.clone(),
                    floating: config.floating.clone(),
                    $($field: config.$field,)*
                    preferences,
                    bindings,
                    undecodable,
                }
            }
        }
    };
}
scalar_settings!(settings_from_config);

impl From<&RawValue> for StoredValue {
    fn from(value: &RawValue) -> Self {
        match value {
            RawValue::Null => Self::Null,
            RawValue::Bool(value) => Self::Bool(*value),
            RawValue::Integer(value) => Self::Integer(*value),
            RawValue::Unsigned(value) => Self::Unsigned(*value),
            RawValue::Float(value) => Self::Float(*value),
            RawValue::String(value) => Self::String(value.clone()),
            RawValue::Sequence(values) => Self::Sequence(values.iter().map(Self::from).collect()),
            RawValue::Mapping(values) => Self::Mapping(
                values
                    .iter()
                    .map(|(key, value)| (key.clone(), Self::from(value)))
                    .collect(),
            ),
        }
    }
}

impl From<&StoredValue> for RawValue {
    fn from(value: &StoredValue) -> Self {
        match value {
            StoredValue::Null => Self::Null,
            StoredValue::Bool(value) => Self::Bool(*value),
            StoredValue::Integer(value) => Self::Integer(*value),
            StoredValue::Unsigned(value) => Self::Unsigned(*value),
            StoredValue::Float(value) => Self::Float(*value),
            StoredValue::String(value) => Self::String(value.clone()),
            StoredValue::Sequence(values) => {
                Self::Sequence(values.iter().map(Self::from).collect())
            }
            StoredValue::Mapping(values) => Self::Mapping(
                values
                    .iter()
                    .map(|(key, value)| (key.clone(), Self::from(value)))
                    .collect(),
            ),
        }
    }
}

#[test]
fn unreadable_command_prevents_bulk_replacement() {
    let mut config = AppConfig::default();
    let key = config
        .bindings()
        .unwrap()
        .commands
        .keys()
        .next()
        .unwrap()
        .clone();
    config.extra.insert(key, RawValue::Integer(7));
    assert!(
        Settings::from(&config)
            .undecodable
            .contains(&UndecodableSection::Command)
    );
}
