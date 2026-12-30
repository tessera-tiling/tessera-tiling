// SPDX-License-Identifier: GPL-3.0-or-later
//! Decoding a document into an [`AppConfig`] and its diagnostics.

use std::collections::BTreeMap;
use std::path::Path;

use serde::{Serialize, de::DeserializeOwned};
use tessera_core::rules::WindowRule;
use tessera_settings::FloatingBundle;

use super::diagnostics::entry_diagnostics;
use super::encode::{parse_document, parse_raw, validate_extensions};
use super::retired::{migrate_retired, stored_layout};
use super::wire::FloatingWire;
use crate::error::{GLOB_TITLE_ID, INVALID_TITLE_ID, InvalidReason, UNKNOWN_LAYOUT_ID};
use crate::layouts::workspace_layouts::drop_strip_weights;
use crate::persistence::WireConfig;
use crate::schema::is_known_key;
use crate::{AppConfig, ConfigDiagnostic, ConfigError, RawValue};

/// The typed value the generic view `values` holds; an error when a part does not convert.
fn convert<T: DeserializeOwned>(values: &BTreeMap<String, RawValue>) -> serde_json::Result<T> {
    serde_json::from_value(serde_json::to_value(values)?)
}

/// The identity pattern a raw `floating` mapping names, decoded by the same
/// wire the typed rules come from so both views always agree.
pub(crate) fn identity_pattern(values: &BTreeMap<String, RawValue>) -> Option<String> {
    convert::<FloatingWire>(values).ok()?.into_parts().0
}

pub(crate) fn rules_for_entry(
    bundle: &FloatingBundle,
    template: Option<&RawValue>,
) -> Vec<WindowRule> {
    if let Some(template) = template
        && let Ok(mut json) = serde_json::to_value(template)
    {
        // When the typed bundle has updated titles, use them so the derived rules
        // stay in sync with the live configuration.
        if let Some(map) = json.as_object_mut() {
            let titles_val = serde_json::to_value(&bundle.window_titles).unwrap_or_default();
            map.insert("window-titles".to_string(), titles_val);
        }
        if let Ok(wire) = serde_json::from_value::<FloatingWire>(json) {
            let (_, _, rules) = wire.into_parts();
            return rules
                .into_iter()
                .map(|rule| {
                    rule.with_enabled(bundle.enabled)
                        .with_open_in_main(bundle.open_in_main)
                        .with_sticky(bundle.sticky)
                        .with_open_fullscreen(bundle.open_fullscreen)
                        .with_float_placement(bundle.float_placement)
                })
                .collect();
        }
    }
    vec![
        WindowRule::with_titles(&bundle.bundle_id, bundle.window_titles.clone())
            .with_enabled(bundle.enabled)
            .with_open_in_main(bundle.open_in_main)
            .with_sticky(bundle.sticky)
            .with_open_fullscreen(bundle.open_fullscreen)
            .with_float_placement(bundle.float_placement),
    ]
}

/// The document written by [`save_config`](crate::save_config): decoded keys plus the preserved
/// unknown ones.
///
/// `extra` carries the stored extension values verbatim, which includes every
/// `PREFERENCE_KEYS` entry and every key Tessera does not decode. The
/// preferences are deliberately not typed fields here: a typed field would
/// re-serialize the value and canonicalize the stored spelling, breaking the
/// value-preserving roundtrip. See the [`crate::preferences`] module
/// documentation for the contract and the tests in `tests/preferences/flags.rs` that enforce it.
macro_rules! document {
    ($($(#[$doc:meta])* $field:ident: $ty:ty = $default:expr, $key:literal, wire($($wire:tt)*);)*) => {
        #[derive(Debug, Serialize)]
        pub(super) struct Document {
            layouts: Vec<String>,
            floating: Vec<RawValue>,
            $(
                #[serde(rename = $key)]
                $field: $ty,
            )*
            /// Stored extension values written back verbatim: typed preferences and
            /// unknown keys alike.
            #[serde(flatten)]
            extra: BTreeMap<String, RawValue>,
        }

        fn apply_scalar_fields(wire: &WireConfig, config: &mut AppConfig) {
            $(
                if let Some(value) = wire.$field {
                    config.$field = value;
                }
            )*
        }

        pub(super) fn scalar_document(
            config: &AppConfig,
            floating: Vec<RawValue>,
            extra: BTreeMap<String, RawValue>,
        ) -> Document {
            Document {
                layouts: config.layout_keys(),
                floating,
                $($field: config.$field,)*
                extra,
            }
        }
    };
}
scalar_settings!(document);

/// Reads the typed and the generic view of a document from one parse. The typed parse runs only
/// when a value does not convert: it accepts text spelled like another type (`yes` as a layout
/// name) and names the source line of a wrong value.
fn parse_views(
    text: &str,
    path: &Path,
) -> Result<(WireConfig, BTreeMap<String, RawValue>), ConfigError> {
    let raw = parse_raw(text, path);
    let wire = match raw.as_ref().ok().map(convert) {
        Some(Ok(wire)) => wire,
        _ => parse_document(text, path)?,
    };
    Ok((wire, raw?))
}

/// Decodes a document without touching the filesystem.
pub fn decode_config(
    text: &str,
    path: &Path,
) -> Result<(AppConfig, Vec<ConfigDiagnostic>), ConfigError> {
    let (wire, mut raw) = parse_views(text, path)?;
    migrate_retired(&mut raw);
    drop_strip_weights(&mut raw);
    reject_null_known_keys(&raw, path)?;
    validate_extensions(&raw, path)?;

    let mut diagnostics = Vec::new();
    let mut config = AppConfig::default();
    apply_scalar_fields(&wire, &mut config);
    if let Some(keys) = wire.layouts {
        apply_layouts(keys, &mut config, &mut diagnostics);
    }
    if let Some(entries) = wire.floating {
        apply_floating(entries, &mut config);
    }
    floating_title_diagnostics(&config.floating, &mut diagnostics);
    apply_floating_template(&raw, path, &mut config, &mut diagnostics)?;

    for (key, value) in raw {
        if is_known_key(&key) {
            continue;
        }
        entry_diagnostics(&key, &value, &mut diagnostics);
        config.extra.insert(key, value);
    }
    diagnostics.extend(config.unknown_layout_shortcuts().map(|key| {
        ConfigDiagnostic {
            code: tessera_i18n::ids::ERROR_CONFIG_UNKNOWN_LAYOUT_SHORTCUT
                .as_str()
                .to_owned(),
            field: Some(key.to_owned()),
            detail: key.to_owned(),
            args: vec![("field", key.to_owned())],
        }
    }));
    diagnostics.extend(config.bindings()?.diagnostics());

    Ok((config, diagnostics))
}

fn reject_null_known_keys(
    raw: &BTreeMap<String, RawValue>,
    path: &Path,
) -> Result<(), ConfigError> {
    // Option fields distinguish omitted values but otherwise accept null. A
    // present typed key must never silently become a default on invalid input.
    if let Some((key, _)) = raw
        .iter()
        .find(|(key, value)| is_known_key(key) && matches!(value, RawValue::Null))
    {
        return Err(InvalidReason::NullValue.at(key).in_file(path));
    }
    Ok(())
}

pub(crate) fn apply_layouts(
    keys: Vec<String>,
    config: &mut AppConfig,
    diagnostics: &mut Vec<ConfigDiagnostic>,
) {
    let mut layouts = Vec::with_capacity(keys.len());
    let mut unknown = Vec::new();

    for key in keys {
        match stored_layout(&key) {
            Some(layout) => {
                // The cycle holds each layout once. A file can name one twice: by hand, or by a
                // retired key of a layout it already lists. The first occurrence keeps its place.
                if !layouts.contains(&layout) {
                    layouts.push(layout);
                }
            }
            None => {
                diagnostics.push(ConfigDiagnostic::new(
                    UNKNOWN_LAYOUT_ID,
                    "layouts",
                    key.clone(),
                ));
                unknown.push(key);
            }
        }
    }

    config.layouts = layouts;
    config.unknown_layouts = unknown;
}

fn apply_floating(entries: Vec<FloatingWire>, config: &mut AppConfig) {
    config.floating = entries
        .into_iter()
        .map(|entry| entry.into_parts().1)
        .collect();
}

fn floating_title_diagnostics(
    floating: &[FloatingBundle],
    diagnostics: &mut Vec<ConfigDiagnostic>,
) {
    for (bundle_idx, bundle) in floating.iter().enumerate() {
        for (title_idx, title) in bundle.window_titles.iter().enumerate() {
            let field = format!("floating[{bundle_idx}].window-titles[{title_idx}]");
            if title.contains('*') {
                diagnostics.push(ConfigDiagnostic::new(GLOB_TITLE_ID, field, title.clone()));
            } else if let Err(_err) = regex::Regex::new(title) {
                diagnostics.push(ConfigDiagnostic::new(
                    INVALID_TITLE_ID,
                    field,
                    title.clone(),
                ));
            }
        }
    }
}

fn apply_floating_template(
    raw: &BTreeMap<String, RawValue>,
    path: &Path,
    config: &mut AppConfig,
    diagnostics: &mut Vec<ConfigDiagnostic>,
) -> Result<(), ConfigError> {
    if let Some(value) = raw.get("floating")
        && let Some(template) = crate::windows_rules::floating::capture(value, diagnostics)
            .map_err(|error| error.in_file(path))?
    {
        config.extra.insert("floating".into(), template);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::{WireConfig, parse_document, parse_raw, parse_views};

    /// Reading both views from one parse gives what a typed parse and a generic parse of the
    /// same text give, in the values and in the error, for every spelling YAML allows.
    #[test]
    fn one_parse_gives_the_views_of_two() {
        const SPELLINGS: [&str; 45] = [
            "",
            "~",
            "null",
            "\"\"",
            "yes",
            "Yes",
            "no",
            "on",
            "off",
            "y",
            "n",
            "TRUE",
            "\"yes\"",
            "'off'",
            "8",
            "+8",
            "-8",
            "-0",
            "8.0",
            "8.5",
            "1_0",
            "1e1",
            "010",
            "0o10",
            "0x10",
            "\"8\"",
            "'8'",
            "4294967296",
            "18446744073709551616",
            ".nan",
            ".inf",
            "1e999",
            "2026-12-29",
            "tall",
            "\"tall\"",
            "!!str yes",
            "!!bool \"yes\"",
            "!!int \"8\"",
            "!!float 8",
            "!!binary dGFsbA==",
            "! yes",
            "!tall 8",
            "&a yes",
            "[]",
            "{}",
        ];
        const PLACES: [&str; 17] = [
            "window-margins: @\n",
            "window-margin-size: @\n",
            "small-window-size: @\n",
            "layouts: @\n",
            "layouts: [tall, @]\n",
            "floating: @\n",
            "floating: [@]\n",
            "floating: [{id: @}]\n",
            "floating: [{id: App, window-titles: @}]\n",
            "floating: [{id: App, window-titles: [@]}]\n",
            "floating: [{id: App, sticky: @, role: @}]\n",
            "floating: [{id: App, float-placement: {x_percent: @, y_percent: 0, width_percent: 50, height_percent: 50}}]\n",
            "toggle-float: {mod: mod1, key: @}\n",
            "future: @\nwindow-margins: true\n",
            "x-value: &v @\nwindow-margin-size: *v\nwindow-margins: *v\nlayouts: [*v]\n",
            "x-base: &b {window-margins: @, window-margin-size: @}\n<<: *b\nwindow-margins: true\n",
            "window-margin-size: @\nwindow-margin-size: @\n",
        ];
        const DOCUMENTS: [&str; 10] = [
            "",
            "# only a comment\n",
            "~\n",
            "[]\n",
            "text\n",
            "window-margins: ]\n",
            "window-margins: true\n---\nwindow-margins: false\n",
            "window-margin-size: bad\nfuture: 1\nfuture: 2\n",
            "floating: [{id: App, open-in-main: yes, open_in_main: no}]\n",
            "yes: 1\n8: 2\nwindow-margins: *missing\n",
        ];

        let path = Path::new("config.yml");
        let spelled = PLACES
            .iter()
            .flat_map(|place| SPELLINGS.map(|spelling| place.replace('@', spelling)));
        for yaml in spelled.chain(DOCUMENTS.map(str::to_owned)) {
            let two_parses = parse_document::<WireConfig>(&yaml, path)
                .and_then(|wire| Ok((wire, parse_raw(&yaml, path)?)));

            assert_eq!(
                format!("{:?}", parse_views(&yaml, path)),
                format!("{two_parses:?}"),
                "{yaml}"
            );
        }
    }
}
