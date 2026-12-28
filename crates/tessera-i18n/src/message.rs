// SPDX-License-Identifier: GPL-3.0-or-later
//! [`Message`]: a catalog id with its arguments, the id shape rule, and the ids of
//! core layout errors.

use std::borrow::Cow;

use tessera_core::layout::LayoutError;

use crate::{Localizer, MESSAGE_ID_AREAS, manifest};

/// A catalog message id that passed the naming rule.
///
/// The id names one user-facing string. It starts with an area, it holds
/// lowercase words separated by hyphens and it carries no dot, because a
/// Fluent identifier cannot hold one. The shipped catalogs define the id, so
/// every `Message` names a string the application translates.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct Message {
    id: &'static str,
}

/// Why a message id was refused.
///
/// The crate depends on no error library, so the reason stays a plain enum
/// and the caller matches on the variant.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MessageIdError {
    /// The id is empty.
    Empty,
    /// The id holds a dot, which a Fluent identifier cannot.
    Dotted,
    /// The id starts with none of the documented areas.
    UnknownArea,
    /// The id holds a character the naming rule does not allow.
    InvalidCharacter,
    /// No shipped catalog defines the id.
    Unknown,
}

impl std::fmt::Display for Message {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.id)
    }
}

impl AsRef<str> for Message {
    fn as_ref(&self) -> &str {
        self.id
    }
}

impl Message {
    pub(crate) const fn from_catalog(id: &'static str) -> Self {
        Self { id }
    }

    /// The id `id` of an extension catalog, for the constants a build script generates from
    /// the English catalog of a bundle the extension registers with
    /// [`crate::register_bundles`]. Hand-written ids go through [`Message::new`].
    #[doc(hidden)]
    pub const fn from_bundle(id: &'static str) -> Self {
        Self { id }
    }

    /// Keeps `id` when it names a message the catalogs define.
    ///
    /// The id must follow the naming rule, and the shipped catalogs or a registered
    /// extension catalog must define it. An id that no catalog holds never becomes a
    /// `Message`, so the code cannot name a string the user would read as a raw id.
    pub fn new(id: impl Into<Cow<'static, str>>) -> Result<Self, MessageIdError> {
        let id = id.into();
        let text: &str = &id;
        check_id_shape(text)?;
        let id = manifest::catalog_ids()
            .get(text)
            .map(String::as_str)
            .or_else(|| crate::bundle::registered_id(text))
            .ok_or(MessageIdError::Unknown)?;
        Ok(Self { id })
    }

    /// The catalog id.
    pub const fn as_str(&self) -> &'static str {
        self.id
    }

    /// The localized text of this message.
    pub fn text(&self, localizer: &Localizer) -> String {
        localizer.text(*self)
    }
}

/// Checks the naming rule of a message id.
pub(super) fn check_id_shape(id: &str) -> Result<(), MessageIdError> {
    if id.is_empty() {
        return Err(MessageIdError::Empty);
    }
    if id.contains('.') {
        return Err(MessageIdError::Dotted);
    }
    if !MESSAGE_ID_AREAS.iter().any(|area| id.starts_with(area)) {
        return Err(MessageIdError::UnknownArea);
    }
    if !id
        .bytes()
        .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
    {
        return Err(MessageIdError::InvalidCharacter);
    }
    Ok(())
}

/// The catalog id for one `LayoutError` variant.
///
/// The `match` is exhaustive on purpose: adding a variant to `tessera-core`
/// without a catalog id fails compilation instead of shipping a raw English
/// `Display` string or an unmapped code.
pub fn layout_error_id(error: &LayoutError) -> &'static str {
    match error {
        LayoutError::EmptyArea => "error-layout-empty-area",
        LayoutError::InvalidMainPaneCount => "error-layout-invalid-main-pane-count",
        LayoutError::InvalidMainPaneRatio => "error-layout-invalid-main-pane-ratio",
        LayoutError::DegenerateGeometry => "error-layout-degenerate-geometry",
        LayoutError::FloorsExceedArea
        | LayoutError::StripFloorsExceedArea { .. }
        | LayoutError::GroupFloorsExceedArea(_) => "error-layout-floors-exceed-area",
    }
}

impl serde::Serialize for Message {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.id)
    }
}

impl<'de> serde::Deserialize<'de> for Message {
    /// Only an id the shipped catalogs define decodes, so a controller of another version
    /// never hands a window a raw id.
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let id = <String as serde::Deserialize>::deserialize(deserializer)?;
        Self::new(id).map_err(|error| serde::de::Error::custom(format!("{error:?}")))
    }
}
