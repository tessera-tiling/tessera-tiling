// SPDX-License-Identifier: GPL-3.0-or-later
//! Validation of one raw value against its [`CONFIG_KEYS`](super::CONFIG_KEYS) entry. A key with
//! a grammar of its own is checked by the module that owns it.

use super::{KeyKind, ValueType};
use crate::{RawValue, ValueError};

/// Validates a raw configuration value against the schema definition of `key`.
/// Returns `Ok(())` if valid, or `Err(reason)` if invalid.
pub fn validate_raw_value(key: &str, value: &RawValue) -> Result<(), ValueError> {
    let entry = super::config_key(key).ok_or_else(|| ValueError::UnknownKey(key.to_owned()))?;

    match entry.value {
        ValueType::Bool => match value {
            RawValue::Bool(_) => Ok(()),
            _ => Err(ValueError::Expected {
                expected: "boolean",
                got: format!("{value:?}"),
            }),
        },
        ValueType::UnsignedInt { min, max } => {
            let num = match value {
                RawValue::Integer(i) if *i >= 0 => *i as u64,
                RawValue::Unsigned(u) => *u,
                _ => {
                    return Err(ValueError::Expected {
                        expected: "non-negative integer",
                        got: format!("{value:?}"),
                    });
                }
            };
            if let Some(min_val) = min
                && num < min_val
            {
                return Err(ValueError::BelowMinimum {
                    value: num.to_string(),
                    minimum: min_val.to_string(),
                });
            }
            if let Some(max_val) = max
                && num > max_val
            {
                return Err(ValueError::AboveMaximum {
                    value: num.to_string(),
                    maximum: max_val.to_string(),
                });
            }
            Ok(())
        }
        ValueType::Float { min, max } => {
            let f = match value {
                RawValue::Float(f) => *f,
                RawValue::Integer(i) => *i as f64,
                RawValue::Unsigned(u) => *u as f64,
                _ => {
                    return Err(ValueError::Expected {
                        expected: "float/number",
                        got: format!("{value:?}"),
                    });
                }
            };
            if !f.is_finite() {
                return Err(ValueError::NotFinite(f));
            }
            if let Some(min_val) = min
                && f < min_val
            {
                return Err(ValueError::BelowMinimum {
                    value: f.to_string(),
                    minimum: min_val.to_string(),
                });
            }
            if let Some(max_val) = max
                && f > max_val
            {
                return Err(ValueError::AboveMaximum {
                    value: f.to_string(),
                    maximum: max_val.to_string(),
                });
            }
            Ok(())
        }
        ValueType::Str => match value {
            RawValue::String(_) => Ok(()),
            _ => Err(ValueError::Expected {
                expected: "string",
                got: format!("{value:?}"),
            }),
        },
        ValueType::Enum(variants) => match value {
            RawValue::String(s) => {
                if variants.contains(&s.as_str()) {
                    Ok(())
                } else {
                    Err(ValueError::InvalidEnum {
                        variant: s.clone(),
                        expected: format!("{variants:?}"),
                    })
                }
            }
            RawValue::Bool(false) if variants.contains(&"off") => Ok(()),
            _ => Err(ValueError::Expected {
                expected: "enum string",
                got: format!("{value:?}"),
            }),
        },
        ValueType::List => match value {
            RawValue::Sequence(items) if key == crate::WINDOW_WORKSPACES_KEY => {
                crate::windows_rules::workspace_assignments::validate(items)
            }
            RawValue::Sequence(_) => Ok(()),
            _ => Err(ValueError::Expected {
                expected: "list/sequence",
                got: format!("{value:?}"),
            }),
        },
        ValueType::Map => match value {
            RawValue::Mapping(entries) if key == crate::WORKSPACE_LAYOUTS_KEY => {
                crate::layouts::workspace_layouts::validate(entries)
            }
            RawValue::Mapping(_) => Ok(()),
            RawValue::Bool(false) if entry.kind == KeyKind::Binding => Ok(()),
            _ => Err(ValueError::Expected {
                expected: "mapping or false",
                got: format!("{value:?}"),
            }),
        },
    }
}
