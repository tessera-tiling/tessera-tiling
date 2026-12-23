// SPDX-License-Identifier: GPL-3.0-or-later
//! Schema definitions, single source of truth for configuration keys, and JSON Schema generator.

use crate::RawValue;

mod json;
mod keys;
mod validate;

pub use json::json_schema;
pub use keys::CONFIG_KEYS;
pub use validate::validate_raw_value;

/// The `CONFIG_KEYS` entry of `key`.
#[must_use]
pub fn config_key(key: &str) -> Option<&'static ConfigKey> {
    CONFIG_KEYS.iter().find(|entry| entry.key == key)
}

/// User settings in file order, excluding bindings and layout records.
pub fn user_settings() -> impl Iterator<Item = &'static ConfigKey> {
    CONFIG_KEYS
        .iter()
        .filter(|entry| matches!(entry.kind, KeyKind::Setting | KeyKind::Preference))
}

/// The category/origin of a configuration key.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum KeyKind {
    /// Typed user preferences backed by `AppConfig::extra` and decoded by `Preferences`.
    Preference,
    /// Settings directly decoded into core `AppConfig` fields.
    Setting,
    /// Keyboard shortcut bindings or modifier group definitions.
    Binding,
    /// Layout selection or per-output layout configuration.
    Layout,
}

/// The accepted data type and validation boundaries of a configuration value.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ValueType {
    /// Boolean value (`true` or `false`).
    Bool,
    /// Unsigned integer with optional inclusive minimum and maximum.
    UnsignedInt { min: Option<u64>, max: Option<u64> },
    /// Floating point number with optional inclusive minimum and maximum.
    Float { min: Option<f64>, max: Option<f64> },
    /// Free-form string.
    Str,
    /// String matching one of the fixed enum variants.
    Enum(&'static [&'static str]),
    /// Key-value mapping.
    Map,
    /// List / sequence of values.
    List,
}

/// Single configuration key metadata entry.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ConfigKey {
    /// The exact YAML configuration key.
    pub key: &'static str,
    /// The category/kind of this key.
    pub kind: KeyKind,
    /// Value type and validation bounds.
    pub value: ValueType,
    /// Default value serialized as YAML text, if present.
    pub default: Option<&'static str>,
    /// Concise description of the configuration key in English.
    pub doc: &'static str,
}

const fn matches_key(a: &str, b: &str) -> bool {
    let a_bytes = a.as_bytes();
    let b_bytes = b.as_bytes();
    if a_bytes.len() != b_bytes.len() {
        return false;
    }
    let mut i = 0;
    while i < a_bytes.len() {
        if a_bytes[i] != b_bytes[i] {
            return false;
        }
        i += 1;
    }
    true
}

/// A decoded `AppConfig` field: a setting, or the `layouts` key.
const fn is_decoded(entry: &ConfigKey) -> bool {
    matches!(entry.kind, KeyKind::Setting)
        || (matches!(entry.kind, KeyKind::Layout) && matches_key(entry.key, "layouts"))
}

const fn is_preference(entry: &ConfigKey) -> bool {
    matches!(entry.kind, KeyKind::Preference)
}

const fn preference_key_count() -> usize {
    let mut count = 0;
    let mut j = 0;
    while j < CONFIG_KEYS.len() {
        if is_preference(&CONFIG_KEYS[j]) {
            count += 1;
        }
        j += 1;
    }
    count
}

const fn known_key_count() -> usize {
    let mut count = 0;
    let mut j = 0;
    while j < CONFIG_KEYS.len() {
        if is_decoded(&CONFIG_KEYS[j]) {
            count += 1;
        }
        j += 1;
    }
    count
}

const fn compute_preference_keys() -> [&'static str; preference_key_count()] {
    let mut keys = [""; preference_key_count()];
    let mut i = 0;
    let mut j = 0;
    while j < CONFIG_KEYS.len() {
        if is_preference(&CONFIG_KEYS[j]) {
            keys[i] = CONFIG_KEYS[j].key;
            i += 1;
        }
        j += 1;
    }
    keys
}

const fn compute_known_keys() -> [&'static str; known_key_count()] {
    let mut keys = [""; known_key_count()];
    let mut i = 0;
    let mut j = 0;
    while j < CONFIG_KEYS.len() {
        if is_decoded(&CONFIG_KEYS[j]) {
            keys[i] = CONFIG_KEYS[j].key;
            i += 1;
        }
        j += 1;
    }
    keys
}

const PREFERENCE_KEY_COUNT: usize = preference_key_count();
const KNOWN_KEY_COUNT: usize = known_key_count();

/// The typed preference keys, derived at compile time from `CONFIG_KEYS`.
pub const PREFERENCE_KEYS: [&str; PREFERENCE_KEY_COUNT] = compute_preference_keys();

/// The 16 decoded setting and layout keys, derived at compile time from `CONFIG_KEYS`.
pub const KNOWN_KEYS: [&str; KNOWN_KEY_COUNT] = compute_known_keys();

/// Returns whether `key` is one of the decoded `AppConfig` fields (settings + layout).
pub fn is_known_key(key: &str) -> bool {
    KNOWN_KEYS.contains(&key)
}

/// Returns whether `key` is a typed preference key.
pub fn is_preference_key(key: &str) -> bool {
    PREFERENCE_KEYS.contains(&key)
}

/// Keys Tessera once declared and no longer reads.
///
/// A file written by an earlier build may still hold one. The loader keeps it
/// verbatim in [`AppConfig::extra`](crate::AppConfig::extra), so every save
/// writes it back, but does not report it as unsupported and nothing reads
/// it. A key never declared is still reported. No retired key may be declared
/// in [`CONFIG_KEYS`] again.
///
/// None today. `ui-style` was retired for a while and is a preference again.
pub const RETIRED_KEYS: &[&str] = &[];

/// Returns whether `key` is in [`RETIRED_KEYS`].
pub fn is_retired_key(key: &str) -> bool {
    RETIRED_KEYS.contains(&key)
}

/// The value type the `CONFIG_KEYS` entry of `key` declares.
pub(crate) fn value_type_of(key: &str) -> Option<ValueType> {
    config_key(key).map(|entry| entry.value)
}

/// Whether `value` has the YAML type the `CONFIG_KEYS` entry of `key` names:
/// a boolean, a number, a string (free or enum), a mapping or a sequence.
///
/// Only the type is checked; ranges and enum variants are left to the typed
/// views, which report them their own way. An unknown key matches nothing.
pub(crate) fn has_raw_type_of(key: &str, value: &RawValue) -> bool {
    let Some(value_type) = value_type_of(key) else {
        return false;
    };
    match value_type {
        ValueType::Bool => matches!(value, RawValue::Bool(_)),
        ValueType::UnsignedInt { .. } => {
            matches!(value, RawValue::Integer(_) | RawValue::Unsigned(_))
        }
        ValueType::Float { .. } => matches!(
            value,
            RawValue::Integer(_) | RawValue::Unsigned(_) | RawValue::Float(_)
        ),
        ValueType::Str => matches!(value, RawValue::String(_)),
        ValueType::Enum(variants) => {
            matches!(value, RawValue::String(_))
                || (variants.contains(&"off") && matches!(value, RawValue::Bool(false)))
        }
        ValueType::Map => matches!(value, RawValue::Mapping(_)),
        ValueType::List => matches!(value, RawValue::Sequence(_)),
    }
}
