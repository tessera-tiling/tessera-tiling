// SPDX-License-Identifier: GPL-3.0-or-later
//! Typed preferences backed by the existing extension map to keep `AppConfig`
//! source-compatible with callers that construct it with struct literals.
//!
//! # Preference storage contract (`CONVENTIONS.md`, *Configuration preference storage*)
//!
//! The 18 preference keys — `window-resize-step` first among them — could have
//! become typed fields of `WireConfig`/`Document`/`AppConfig`. The
//! implementation keeps them
//! as typed [`Preferences`] over [`AppConfig::extra`] instead, and that decision
//! is explicit here so no caller has to guess where a preference lives.
//!
//! Why not top-level fields:
//!
//! - **`AppConfig` source compatibility.** Other crates build `AppConfig` with
//!   struct literals; a new required field breaks every one of them. The
//!   extension map is the storage the typed views decode.
//! - **Stored spelling.** A typed `Document` field would re-serialize the value
//!   instead of writing the stored one, so `window-resize-step: 10` would come
//!   back as `10.0`. The roundtrip contract is value- and spelling-preserving.
//!
//! The contract, enforced by
//! `tests/preferences/flags.rs::preference_keys_live_in_extra_and_are_read_through_typed_views`
//! and `::saved_document_preserves_the_stored_preference_spelling`:
//!
//! 1. Every key in `PREFERENCE_KEYS` is stored verbatim in
//!    [`AppConfig::extra`] under its YAML spelling and is never a decoded
//!    top-level setting ([`crate::is_known_key`] is false for it).
//! 2. `Preferences::from_raw` and [`AppConfig::set_preferences`] are the only
//!    decode and encode paths; unknown extension values are never touched.
//! 3. Reading a single preference goes through the typed views
//!    ([`AppConfig::preferences`]) or the scalar accessors
//!    ([`AppConfig::mouse_swaps_windows`] and the other mouse flags), which
//!    decode from that one source of truth and fall back to the shared default
//!    constants of this module when the stored value is undecodable.
//! 4. [`crate::save_config`] writes the stored value back verbatim.
//!
//! Adding a preference means adding it to `CONFIG_KEYS` in
//! [`crate::schema`] with `KeyKind::Preference`, a field here, a default below,
//! and a catalog entry; the contract tests then cover it automatically.

use std::collections::BTreeMap;
use std::time::Duration;

use tessera_settings::{
    DISABLE_PADDING_ON_BUILTIN_DISPLAY_DEFAULT, HUD_DURATION_MS_DEFAULT, InvalidPreferenceKind,
    LanguagePreference, MOUSE_RESIZES_WINDOWS_DEFAULT, MOUSE_SWAPS_WINDOWS_DEFAULT, McpMode,
    Preferences,
};

use crate::error::{InvalidReason, serialization_error};
use crate::{AppConfig, ConfigDiagnostic, ConfigError, RawValue};

pub(crate) use crate::schema::is_preference_key;
pub(crate) const PREFERENCE_KEYS: &[&str] = &crate::schema::PREFERENCE_KEYS;

/// The `language` preference key.
pub(crate) const LANGUAGE_KEY: &str = "language";

/// The `active-layout` preference key.
pub(crate) const ACTIVE_LAYOUT_KEY: &str = "active-layout";

/// The `accent-color` preference key.
const ACCENT_COLOR_KEY: &str = "accent-color";

/// The catalog id reported for a `language` this build ships no catalog for.
const UNKNOWN_LANGUAGE_ID: &str = "error-config-unknown-language";

/// The diagnostic for a stored `language` this build ships no catalog for.
///
/// Nothing else happens to the value: it stays in the file and reads as
/// `auto`, so a typo, or a language a later release ships, never blocks the
/// configuration. A value of the wrong type is reported by
/// [`unknown_choice_diagnostic`] instead. The caller passes the value stored
/// under [`LANGUAGE_KEY`].
pub(crate) fn unknown_language_diagnostic(value: &RawValue) -> Option<ConfigDiagnostic> {
    let RawValue::String(text) = value else {
        return None;
    };
    let unknown = matches!(
        LanguagePreference::from_value(text),
        LanguagePreference::Unknown(_)
    );
    unknown.then(|| ConfigDiagnostic::new(UNKNOWN_LANGUAGE_ID, LANGUAGE_KEY, text.clone()))
}

/// The catalog id reported for a choice preference set to a value this build
/// does not know.
const UNKNOWN_CHOICE_ID: &str = "error-config-unknown-preference-value";

/// Whether `value` is something the string or enum preference `key` cannot
/// read: a string the enum does not offer (`window-decorations: future`), a
/// layout key `active-layout` does not know, or
/// a value that is not a string at all (`language: 3`, `language: [pt-BR]`).
/// Such a value is treated like an unknown `language`: reported, kept
/// verbatim, and read as the default. The type and variants come from the
/// key's `CONFIG_KEYS` entry.
///
/// A number preference (`hud-duration-ms`, `centered-max-width-percent`,
/// `adaptive-column-min-width-mm`, `window-resize-step`) joins the lenient ones on a number outside
/// its accepted range, so a value that would flash away, linger or squeeze a
/// layout is reported instead of failing the load and taking every other
/// preference down with it. A value
/// of the wrong type still fails the load, as every typed key does.
fn is_unknown_choice(key: &str, value: &RawValue) -> bool {
    if !is_preference_key(key) {
        return false;
    }
    match (crate::schema::value_type_of(key), value) {
        // `active-layout` is free text to the schema, but a non-empty key
        // this build cannot read is a typo or a layout from a later release.
        (Some(crate::schema::ValueType::Str), RawValue::String(text))
            if key == ACTIVE_LAYOUT_KEY =>
        {
            !text.is_empty() && crate::codec::stored_layout(text).is_none()
        }
        // Empty is the system accent; anything else must be `#rrggbb`.
        (Some(crate::schema::ValueType::Str), RawValue::String(text))
            if key == ACCENT_COLOR_KEY =>
        {
            !text.is_empty() && tessera_settings::parse_hex_rgb(text).is_none()
        }
        (Some(crate::schema::ValueType::Enum(variants)), RawValue::String(text)) => {
            !variants.contains(&text.as_str())
        }
        (Some(crate::schema::ValueType::Enum(variants)), RawValue::Bool(false))
            if variants.contains(&"off") =>
        {
            false
        }
        (Some(crate::schema::ValueType::Enum(_) | crate::schema::ValueType::Str), other) => {
            !matches!(other, RawValue::String(_))
        }
        (Some(crate::schema::ValueType::UnsignedInt { min, max }), _)
            if matches!(value, RawValue::Integer(_) | RawValue::Unsigned(_)) =>
        {
            raw_u32(value).is_none_or(|ms| {
                !(min.unwrap_or(0)..=max.unwrap_or(u64::MAX)).contains(&u64::from(ms))
            })
        }
        (Some(crate::schema::ValueType::Float { min, max }), _) => {
            raw_f64(value).is_some_and(|number| {
                !(min.unwrap_or(f64::MIN)..=max.unwrap_or(f64::MAX)).contains(&number)
            })
        }
        _ => false,
    }
}

/// The stored number of a fractional preference value, when there is one.
fn raw_f64(value: &RawValue) -> Option<f64> {
    match value {
        RawValue::Float(number) => Some(*number),
        RawValue::Integer(number) => Some(*number as f64),
        RawValue::Unsigned(number) => Some(*number as f64),
        _ => None,
    }
}

/// The stored number of a whole-number preference value, when there is one.
fn raw_u32(value: &RawValue) -> Option<u32> {
    match value {
        RawValue::Integer(i64) => u32::try_from(*i64).ok(),
        RawValue::Unsigned(u64) => u32::try_from(*u64).ok(),
        _ => None,
    }
}

/// The diagnostic for a string or enum preference set to a value this build
/// cannot read. The detail is the stored string, or the stored value in JSON
/// flow form (`3`, `["pt-BR"]`) when it is not a string.
pub(crate) fn unknown_choice_diagnostic(key: &str, value: &RawValue) -> Option<ConfigDiagnostic> {
    is_unknown_choice(key, value).then(|| {
        let detail = match value {
            RawValue::String(text) => text.clone(),
            other => serde_json::to_string(other).unwrap_or_else(|_| format!("{other:?}")),
        };
        ConfigDiagnostic::new(UNKNOWN_CHOICE_ID, key, detail)
    })
}

/// Decodes the preference keys of an extension map into typed preferences.
pub(crate) fn preferences_from_raw(
    raw: &BTreeMap<String, RawValue>,
) -> Result<Preferences, ConfigError> {
    for &key in PREFERENCE_KEYS {
        if let Some(value) = raw.get(key)
            && !crate::schema::has_raw_type_of(key, value)
            && !is_unknown_choice(key, value)
        {
            return Err(InvalidReason::InvalidPreferenceType.at(key));
        }
    }
    // A choice this build does not know reads as its default; the
    // value itself stays in `extra` and is reported on load.
    let values: BTreeMap<String, RawValue> = raw
        .iter()
        .filter(|(key, value)| is_preference_key(key) && !is_unknown_choice(key, value))
        .map(|(key, value)| {
            let normalized = if key == "smart-gaps" && matches!(value, RawValue::Bool(false)) {
                RawValue::String("off".to_owned())
            } else {
                value.clone()
            };
            (key.clone(), normalized)
        })
        .collect();
    let text = serde_saphyr::to_string(&values).map_err(serialization_error)?;
    let preferences: Preferences = serde_saphyr::from_str(&text).map_err(|error| {
        InvalidReason::PreferencesUnreadable {
            detail: error.to_string(),
        }
        .at("preferences")
    })?;
    validate(&preferences)?;
    Ok(preferences)
}

/// Rejects a preference value outside its accepted range.
pub(crate) fn validate(preferences: &Preferences) -> Result<(), ConfigError> {
    preferences.validate().map_err(|error| {
        let reason = match error.kind {
            InvalidPreferenceKind::NotAFinitePercentageInRange { min, max } => {
                InvalidReason::PercentageOutOfRange {
                    min: min.to_string(),
                    max: max.to_string(),
                }
            }
            // The load never gets here: an out-of-range `hud-duration-ms` is reported
            // and read as its default. Only a typed update can, and the catalog has no
            // message naming a number range.
            InvalidPreferenceKind::NotANumberInRange { .. } => InvalidReason::InvalidPreferenceType,
        };
        reason.at(error.key)
    })
}

/// Every preference in its canonical stored form, keyed by YAML spelling.
fn preferences_to_raw(
    preferences: &Preferences,
) -> Result<BTreeMap<String, RawValue>, ConfigError> {
    let text = serde_saphyr::to_string(preferences).map_err(serialization_error)?;
    serde_saphyr::from_str(&text).map_err(|error| {
        InvalidReason::PreferencesUnreadable {
            detail: error.to_string(),
        }
        .at("preferences")
    })
}

/// The canonical form of what the stored `key` reads as: the stored value
/// decoded alone, or the default when the key is absent. `None` when the
/// stored value does not decode, so any typed value replaces it.
fn stored_reading(extra: &BTreeMap<String, RawValue>, key: &str) -> Option<RawValue> {
    let stored: BTreeMap<String, RawValue> = extra
        .get(key)
        .map(|value| (key.to_owned(), value.clone()))
        .into_iter()
        .collect();
    preferences_from_raw(&stored)
        .and_then(|preferences| preferences_to_raw(&preferences))
        .ok()
        .and_then(|mut values| values.remove(key))
}

impl AppConfig {
    /// Typed view of additional preferences. Unknown extensions are unaffected.
    /// Returns an error if a caller directly inserted invalid public `extra` data.
    ///
    /// This is the only decode path for the preference keys; see the
    /// [module documentation](crate::preferences) for the storage contract.
    pub fn preferences(&self) -> Result<Preferences, ConfigError> {
        preferences_from_raw(&self.extra)
    }

    /// The effective `hud-duration-ms` display duration.
    ///
    /// The stored preference decides; when the preferences cannot be decoded
    /// the shared [`HUD_DURATION_MS_DEFAULT`] applies, so a broken preference
    /// never changes how long the HUD stays on screen.
    pub fn hud_duration(&self) -> Duration {
        Duration::from_millis(u64::from(
            self.preferences()
                .map_or(HUD_DURATION_MS_DEFAULT, |p| p.hud_duration_ms),
        ))
    }

    /// Writes the preference keys `preferences` changes, after validating the
    /// entire update. Call after `apply_overrides` for an explicit
    /// highest-precedence override.
    ///
    /// A key is written only when its typed value differs from what the
    /// stored value reads as (the default, for an absent key). So a key the
    /// user wrote keeps its spelling while its value is unchanged
    /// (`window-resize-step: 10` stays `10`, not `10.0`), and a key the user
    /// never wrote stays absent while it keeps its default, which lets a later
    /// change of that default reach the file. Unknown keys are never touched.
    pub fn set_preferences(&mut self, preferences: &Preferences) -> Result<(), ConfigError> {
        validate(preferences)?;
        let wanted = preferences_to_raw(preferences)?;
        let changed: Vec<(String, RawValue)> = wanted
            .into_iter()
            .filter(|(key, value)| stored_reading(&self.extra, key).as_ref() != Some(value))
            .collect();
        self.extra.extend(changed);
        Ok(())
    }

    /// The effective `mouse-swaps-windows` flag.
    ///
    /// The stored preference decides; when the preferences cannot be decoded
    /// the shared default of this crate applies.
    pub fn mouse_swaps_windows(&self) -> bool {
        self.preferences()
            .map_or(MOUSE_SWAPS_WINDOWS_DEFAULT, |p| p.mouse_swaps_windows)
    }

    /// The effective `mouse-resizes-windows` flag.
    ///
    /// The stored preference decides; when the preferences cannot be decoded
    /// the shared default of this crate applies.
    pub fn mouse_resizes_windows(&self) -> bool {
        self.preferences()
            .map_or(MOUSE_RESIZES_WINDOWS_DEFAULT, |p| p.mouse_resizes_windows)
    }

    /// The effective `language` preference.
    ///
    /// The stored value decides; when the preferences cannot be decoded the
    /// default `auto` applies, so a broken preference never forces a language.
    pub fn language(&self) -> LanguagePreference {
        self.preferences()
            .map_or(LanguagePreference::Auto, |preferences| {
                LanguagePreference::from_value(&preferences.language)
            })
    }

    /// The layout in use, when the stored `active-layout` names a layout this
    /// build knows.
    ///
    /// The layout need not be in the `layouts` cycle: using a layout from the
    /// gallery selects it without touching the cycle, and the next cycle
    /// command restarts at the cycle's first or last entry. `None` means the
    /// cycle's first layout applies: the key is absent or empty, names a
    /// layout this build does not know, or the preferences cannot be decoded.
    /// The stored value is never rewritten by this read.
    pub fn active_layout(&self) -> Option<tessera_core::layout::LayoutId> {
        let preferences = self.preferences().ok()?;
        crate::codec::stored_layout(&preferences.active_layout)
    }

    /// The effective `disable-padding-on-builtin-display` flag.
    ///
    /// The stored preference decides; when the preferences cannot be decoded
    /// the shared default of this crate applies, so a broken preference never
    /// drops the screen padding behind the user's back.
    pub fn disable_padding_on_builtin_display(&self) -> bool {
        self.preferences()
            .map_or(DISABLE_PADDING_ON_BUILTIN_DISPLAY_DEFAULT, |p| {
                p.disable_padding_on_builtin_display
            })
    }

    /// Whether the embedded MCP server is enabled (default off).
    pub fn mcp_enabled(&self) -> bool {
        self.preferences().is_ok_and(|p| p.mcp_enabled)
    }

    /// What an MCP agent may do; a damaged value reads as the safe `read-only`.
    pub fn mcp_mode(&self) -> McpMode {
        self.preferences().map_or(McpMode::ReadOnly, |p| p.mcp_mode)
    }

    /// The MCP tool allow-list; empty means every tool the mode permits.
    pub fn mcp_allowed_tools(&self) -> Vec<String> {
        self.preferences()
            .map_or_else(|_| Vec::new(), |p| p.mcp_allowed_tools)
    }
}
