// SPDX-License-Identifier: GPL-3.0-or-later
//! The wire form of the preferences session: the model the controller owns and the changes a
//! remote window sends back. The envelope carries [`WIRE_VERSION`] and refuses unknown
//! fields, so a window and a controller of different versions never misread each other.

use serde::{Deserialize, Serialize};

use crate::preferences::{PreferencesChange, PreferencesModel};

/// A `&'static str` the model carries, named by an alias so the derive reads it through
/// [`interned`] instead of borrowing from the input.
pub type Static = &'static str;

/// Version of the envelope. Bump when a field is removed, reinterpreted or added as required.
pub const WIRE_VERSION: u16 = 4;

/// Why a text is not an envelope this build understands.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum WireError {
    /// The text is not JSON of the expected shape (including an unknown field).
    #[error("malformed preferences envelope: {0}")]
    Malformed(String),
    /// The envelope was written by another version of the wire.
    #[error("preferences wire version {found} is not {expected}")]
    Version { found: u16, expected: u16 },
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Envelope<T> {
    version: u16,
    /// The number of the request this is, or that it answers; none on what the controller
    /// sends unasked.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    id: Option<u64>,
    body: T,
}

pub(crate) fn encode<T: Serialize>(id: Option<u64>, body: &T) -> String {
    serde_json::to_string(&Envelope {
        version: WIRE_VERSION,
        id,
        body,
    })
    .expect("preferences serialize to JSON")
}

pub(crate) fn decode<T: Deserialize<'static>>(text: &str) -> Result<T, WireError> {
    decode_numbered(text).map(|(_, body)| body)
}

/// The body of an envelope line and the number of its request.
pub(crate) fn decode_numbered<T: Deserialize<'static>>(
    text: &str,
) -> Result<(Option<u64>, T), WireError> {
    let probe: serde_json::Value =
        serde_json::from_str(text).map_err(|error| WireError::Malformed(error.to_string()))?;
    let found = probe
        .get("version")
        .and_then(serde_json::Value::as_u64)
        .ok_or_else(|| WireError::Malformed("no version".to_owned()))?;
    if found != u64::from(WIRE_VERSION) {
        return Err(WireError::Version {
            found: u16::try_from(found).unwrap_or(u16::MAX),
            expected: WIRE_VERSION,
        });
    }
    // `Value` deserializes out of `'static`, so the envelope (and the `&'static str` fields the
    // derive pins) can be read through the derived impl instead of `from_value`'s borrowed form.
    Deserialize::deserialize(probe)
        .map(|envelope: Envelope<T>| (envelope.id, envelope.body))
        .map_err(|error| WireError::Malformed(error.to_string()))
}

/// Reads a field whose type carries a `&'static str` (the derive pins such types to
/// `Deserialize<'static>`; buffering through [`serde_json::Value`] restores the general read).
/// Annotate such fields with `#[serde(deserialize_with = "crate::preferences::wire::pinned")]`.
pub(crate) fn pinned<'de, D, T>(reader: D) -> Result<T, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'static>,
{
    let value = serde_json::Value::deserialize(reader)?;
    Deserialize::deserialize(value).map_err(serde::de::Error::custom)
}

/// The model as one envelope line.
pub fn encode_model(model: &PreferencesModel) -> String {
    encode(None, model)
}

/// The model of an envelope line.
pub fn decode_model(text: &str) -> Result<PreferencesModel, WireError> {
    decode(text)
}

/// The change as one envelope line.
pub fn encode_change(change: &PreferencesChange) -> String {
    encode(None, change)
}

/// The change of an envelope line.
pub fn decode_change(text: &str) -> Result<PreferencesChange, WireError> {
    decode(text)
}

/// Reads of the `&'static str` values the model carries (capability codes, report labels,
/// platform names): a closed set the controller names. Each distinct text is kept once for
/// the life of the process, so a decoded model compares equal to the one that was sent.
pub(crate) mod interned {
    use std::collections::HashSet;
    use std::sync::{Mutex, OnceLock};

    use serde::{Deserialize, Deserializer};

    pub(crate) fn keep(text: String) -> &'static str {
        intern(text)
    }

    fn intern(text: String) -> &'static str {
        static POOL: OnceLock<Mutex<HashSet<&'static str>>> = OnceLock::new();
        let mut pool = POOL
            .get_or_init(Mutex::default)
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(known) = pool.get(text.as_str()) {
            return known;
        }
        let kept: &'static str = Box::leak(text.into_boxed_str());
        pool.insert(kept);
        kept
    }

    pub(crate) fn text<'de, D: Deserializer<'de>>(reader: D) -> Result<&'static str, D::Error> {
        String::deserialize(reader).map(intern)
    }

    pub(crate) fn option_text<'de, D: Deserializer<'de>>(
        reader: D,
    ) -> Result<Option<&'static str>, D::Error> {
        Option::<String>::deserialize(reader).map(|text| text.map(intern))
    }

    pub(crate) fn name_first<'de, D: Deserializer<'de>>(
        reader: D,
    ) -> Result<Vec<(&'static str, String)>, D::Error> {
        let pairs = Vec::<(String, String)>::deserialize(reader)?;
        Ok(pairs.into_iter().map(|(a, b)| (intern(a), b)).collect())
    }

    pub(crate) fn name_second<'de, D: Deserializer<'de>>(
        reader: D,
    ) -> Result<Vec<(String, &'static str)>, D::Error> {
        let pairs = Vec::<(String, String)>::deserialize(reader)?;
        Ok(pairs.into_iter().map(|(a, b)| (a, intern(b))).collect())
    }
}
