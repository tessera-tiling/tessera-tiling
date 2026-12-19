// SPDX-License-Identifier: GPL-3.0-or-later
//! Serde helpers that accept the loose spellings a document may use.

use serde::de::{self, Visitor};
use serde::{Deserialize, Deserializer};

/// Deserializes a string sequence, accepting an omitted value or YAML `null` as empty.
pub(super) fn opt_string_seq<'de, D>(deserializer: D) -> Result<Vec<String>, D::Error>
where
    D: Deserializer<'de>,
{
    let opt: Option<Vec<String>> = Option::deserialize(deserializer)?;
    Ok(opt.unwrap_or_default())
}

/// Deserializes a pixel count, accepting integer and `12.0` spellings.
pub(crate) fn opt_u32<'de, D>(deserializer: D) -> Result<Option<u32>, D::Error>
where
    D: Deserializer<'de>,
{
    deserializer.deserialize_any(PixelVisitor).map(Some)
}

pub(crate) fn opt_small_window_size<'de, D>(deserializer: D) -> Result<Option<u32>, D::Error>
where
    D: Deserializer<'de>,
{
    deserializer
        .deserialize_any(SmallWindowSizeVisitor)
        .map(Some)
}

struct SmallWindowSizeVisitor;

impl Visitor<'_> for SmallWindowSizeVisitor {
    type Value = u32;

    fn expecting(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        PixelVisitor.expecting(formatter)
    }

    fn visit_u64<E: de::Error>(self, value: u64) -> Result<u32, E> {
        PixelVisitor
            .visit_u64(value)
            .map(tessera_settings::limits::small_window_size)
    }

    fn visit_i64<E: de::Error>(self, value: i64) -> Result<u32, E> {
        if value <= 0 {
            Ok(tessera_settings::limits::small_window_size(0))
        } else {
            PixelVisitor.visit_i64(value)
        }
    }

    fn visit_f64<E: de::Error>(self, value: f64) -> Result<u32, E> {
        if value.is_finite() && value <= 0.0 {
            Ok(tessera_settings::limits::small_window_size(0))
        } else {
            PixelVisitor.visit_f64(value)
        }
    }
}

/// Visitor behind [`opt_u32`].
struct PixelVisitor;

impl Visitor<'_> for PixelVisitor {
    type Value = u32;

    fn expecting(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("a non-negative whole number")
    }

    fn visit_u64<E>(self, value: u64) -> Result<Self::Value, E>
    where
        E: de::Error,
    {
        u32::try_from(value).map_err(|_| E::custom(format!("{value} does not fit in 32 bits")))
    }

    fn visit_i64<E>(self, value: i64) -> Result<Self::Value, E>
    where
        E: de::Error,
    {
        u32::try_from(value).map_err(|_| E::custom(format!("{value} is not a valid pixel count")))
    }

    fn visit_f64<E>(self, value: f64) -> Result<Self::Value, E>
    where
        E: de::Error,
    {
        let rounded = value.round();

        if value.is_finite() && rounded == value && (0.0..=f64::from(u32::MAX)).contains(&rounded) {
            Ok(rounded as u32)
        } else {
            Err(E::custom(format!("{value} is not a whole pixel count")))
        }
    }
}
