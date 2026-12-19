// SPDX-License-Identifier: GPL-3.0-or-later
//! The generic YAML value behind extensions and preference storage.
//!
//! `serde-saphyr` 2.0 parses YAML directly into Rust types without an
//! intermediate document tree, so the generic view is a small untagged enum
//! driven by `deserialize_any`; the crate has no `Value` type of its own and
//! `serde_yaml`'s tree-based `Value` is not an option here.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// A YAML value used for extensions and source-compatible preference storage.
///
/// Round-tripping is value- and nesting-exact (mapping key order is not
/// preserved); scalars keep their YAML type, so `true` stays a boolean, `3.5`
/// stays a float, and `"1"` stays a string.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(untagged)]
pub enum RawValue {
    /// A YAML `null`.
    Null,
    /// A YAML boolean.
    Bool(bool),
    /// An integer that fits in `i64`.
    Integer(i64),
    /// An integer that only fits in `u64`, i.e. above `i64::MAX`.
    Unsigned(u64),
    /// A YAML float.
    Float(f64),
    /// A YAML string.
    String(String),
    /// A YAML sequence.
    Sequence(Vec<RawValue>),
    /// A YAML mapping.
    Mapping(BTreeMap<String, RawValue>),
}
