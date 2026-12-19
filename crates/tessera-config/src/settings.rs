// SPDX-License-Identifier: GPL-3.0-or-later
//! Conversions between the stored configuration and the neutral
//! `tessera-settings` values the preferences window reads.

use tessera_settings::{Settings, StoredValue, UndecodableSection};

use crate::{AppConfig, RawValue};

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
                    Ok(bindings) => (&bindings).into(),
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
