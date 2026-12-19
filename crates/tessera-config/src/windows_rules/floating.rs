// SPDX-License-Identifier: GPL-3.0-or-later
//! Validated source templates for nested `floating` extensions. Templates use
//! the real YAML key in `AppConfig::extra`, never a hidden/reserved marker.
//! Typed rules remain authoritative for titles, ordering and polarity.

use std::collections::BTreeMap;

use crate::error::InvalidReason;
use crate::{
    AppConfig, ConfigDiagnostic, ConfigError, ENABLED_FIELD, FloatingBundle, RawValue,
    WINDOW_TITLES_FIELD,
};

const OPEN_IN_MAIN_FIELD: &str = "open-in-main";
const OPEN_FULLSCREEN_FIELD: &str = "open-fullscreen";
const STICKY_FIELD: &str = "sticky";
const FLOAT_PLACEMENT_FIELD: &str = "float-placement";

/// Backend-native identity fields a floating rule may carry on its own,
/// next to (or instead of) a nested `identity` block.
const NATIVE_IDENTITY_FIELDS: [&str; 3] = ["app_id", "bundle_id", "process_name"];

/// Keys under `id` or `identity` that name no identity field, as `slot.key`.
/// Schema extras stay preserved, so the loader names a typo instead of letting
/// it silently void the whole rule.
fn unrecognized_identity_keys(values: &BTreeMap<String, RawValue>) -> Vec<(String, String)> {
    let mut unknown = Vec::new();
    for slot in ["id", "identity"] {
        if let Some(RawValue::Mapping(map)) = values.get(slot) {
            for key in map.keys() {
                if !crate::codec::IDENTITY_FIELD_ORDER.contains(&key.as_str()) && key != "role" {
                    unknown.push((slot.to_owned(), key.clone()));
                }
            }
        }
    }
    unknown
}

#[derive(Clone)]
pub(crate) struct Template {
    pub(crate) bundle: FloatingBundle,
    pub(crate) value: RawValue,
    pub(crate) extensions: Vec<String>,
}

fn templates(value: &RawValue) -> Result<Vec<Template>, ConfigError> {
    let RawValue::Sequence(entries) = value else {
        return Err(InvalidReason::ExpectedSequence.at("floating"));
    };
    entries.iter().map(template_of).collect()
}

pub(crate) fn template_of(value: &RawValue) -> Result<Template, ConfigError> {
    let (bundle, extensions) = match value {
        RawValue::String(id) => (
            FloatingBundle {
                bundle_id: id.clone(),
                window_titles: Vec::new(),
                enabled: true,
                open_in_main: false,
                sticky: false,
                open_fullscreen: false,
                float_placement: None,
            },
            Vec::new(),
        ),
        RawValue::Mapping(values) => {
            let titles = window_titles_of(values)?;
            // A backend-native identity stands on its own: no `id` needed.
            let id =
                crate::codec::identity_pattern(values).ok_or_else(|| identity_error(values))?;
            let open_in_main = matches!(
                values
                    .get(OPEN_IN_MAIN_FIELD)
                    .or_else(|| values.get("open_in_main")),
                Some(RawValue::Bool(true))
            );
            let sticky = matches!(values.get(STICKY_FIELD), Some(RawValue::Bool(true)));
            let open_fullscreen = matches!(
                values
                    .get(OPEN_FULLSCREEN_FIELD)
                    .or_else(|| values.get("open_fullscreen")),
                Some(RawValue::Bool(true))
            );
            let float_placement = values
                .get(FLOAT_PLACEMENT_FIELD)
                .or_else(|| values.get("float_placement"))
                .and_then(|v| serde_json::to_value(v).ok())
                .and_then(|v| {
                    serde_json::from_value::<tessera_core::rules::FloatPlacement>(v).ok()
                });
            (
                FloatingBundle {
                    bundle_id: id,
                    window_titles: titles,
                    enabled: !matches!(values.get(ENABLED_FIELD), Some(RawValue::Bool(false))),
                    open_in_main,
                    sticky,
                    open_fullscreen,
                    float_placement,
                },
                extension_keys(values),
            )
        }
        _ => return Err(InvalidReason::ExpectedIdentityOrMapping.at("floating")),
    };
    Ok(Template {
        bundle,
        value: value.clone(),
        extensions,
    })
}

fn window_titles_of(values: &BTreeMap<String, RawValue>) -> Result<Vec<String>, ConfigError> {
    match values.get(WINDOW_TITLES_FIELD) {
        Some(RawValue::Sequence(titles)) => titles
            .iter()
            .map(|title| match title {
                RawValue::String(title) => Ok(title.clone()),
                _ => Err(InvalidReason::ExpectedWindowTitleStrings.at("floating")),
            })
            .collect(),
        Some(RawValue::Null) | None => Ok(Vec::new()),
        _ => Err(InvalidReason::ExpectedWindowTitleSequence.at("floating")),
    }
}

fn identity_error(values: &BTreeMap<String, RawValue>) -> ConfigError {
    let unknown = unrecognized_identity_keys(values);
    if unknown.is_empty() {
        return InvalidReason::ExpectedIdentity.at("floating");
    }
    let found = unknown
        .iter()
        .map(|(slot, key)| format!("{slot}.{key}"))
        .collect::<Vec<_>>()
        .join(", ");
    let accepted = crate::codec::IDENTITY_FIELD_ORDER
        .iter()
        .copied()
        .chain(["role"])
        .collect::<Vec<_>>()
        .join(", ");
    InvalidReason::UnrecognizedIdentityKeys { found, accepted }.at("floating")
}

/// Mapping keys that are not part of the typed rule and ride along as extensions.
fn extension_keys(values: &BTreeMap<String, RawValue>) -> Vec<String> {
    values
        .keys()
        .filter(|key| {
            !matches!(
                key.as_str(),
                "id" | WINDOW_TITLES_FIELD
                    | ENABLED_FIELD
                    | OPEN_IN_MAIN_FIELD
                    | "open_in_main"
                    | STICKY_FIELD
                    | OPEN_FULLSCREEN_FIELD
                    | "open_fullscreen"
                    | FLOAT_PLACEMENT_FIELD
                    | "float_placement"
                    | "identity"
                    | "role"
            ) && !NATIVE_IDENTITY_FIELDS.contains(&key.as_str())
        })
        .cloned()
        .collect()
}

pub(crate) fn capture(
    value: &RawValue,
    diagnostics: &mut Vec<ConfigDiagnostic>,
) -> Result<Option<RawValue>, ConfigError> {
    let entries = templates(value)?;
    for (index, entry) in entries.iter().enumerate() {
        for key in &entry.extensions {
            let field = format!("floating[{index}].{key}");
            diagnostics.push(ConfigDiagnostic::unsupported(field.clone(), field));
        }
        // Nested identity extras ride along in the raw template; name them too.
        if let RawValue::Mapping(values) = &entry.value {
            for (slot, key) in unrecognized_identity_keys(values) {
                let field = format!("floating[{index}].{slot}.{key}");
                diagnostics.push(ConfigDiagnostic::unsupported(field.clone(), field));
            }
        }
    }
    Ok(entries
        .iter()
        .any(|entry| {
            !entry.extensions.is_empty()
                || matches!(
                    &entry.value,
                    RawValue::Mapping(values)
                        if values.contains_key("identity")
                            || values.contains_key("role")
                            || matches!(values.get("id"), Some(RawValue::Mapping(_)))
                            || NATIVE_IDENTITY_FIELDS
                                .iter()
                                .any(|field| values.contains_key(*field))
                )
                || (matches!(entry.value, RawValue::Mapping(_))
                    && entry.bundle.window_titles.is_empty())
        })
        .then(|| value.clone()))
}

fn float_placement_raw(placement: tessera_core::rules::FloatPlacement) -> RawValue {
    RawValue::Mapping(BTreeMap::from([
        (
            "x_percent".into(),
            RawValue::Unsigned(u64::from(placement.x_percent)),
        ),
        (
            "y_percent".into(),
            RawValue::Unsigned(u64::from(placement.y_percent)),
        ),
        (
            "width_percent".into(),
            RawValue::Unsigned(u64::from(placement.width_percent)),
        ),
        (
            "height_percent".into(),
            RawValue::Unsigned(u64::from(placement.height_percent)),
        ),
    ]))
}

fn plain(bundle: &FloatingBundle) -> RawValue {
    if bundle.window_titles.is_empty()
        && bundle.enabled
        && !bundle.open_in_main
        && !bundle.sticky
        && !bundle.open_fullscreen
        && bundle.float_placement.is_none()
    {
        return RawValue::String(bundle.bundle_id.clone());
    }
    let mut fields = BTreeMap::from([("id".into(), RawValue::String(bundle.bundle_id.clone()))]);
    if !bundle.window_titles.is_empty() {
        fields.insert(WINDOW_TITLES_FIELD.into(), titles(bundle));
    }
    if !bundle.enabled {
        fields.insert(ENABLED_FIELD.into(), RawValue::Bool(false));
    }
    if bundle.open_in_main {
        fields.insert(OPEN_IN_MAIN_FIELD.into(), RawValue::Bool(true));
    }
    if bundle.sticky {
        fields.insert(STICKY_FIELD.into(), RawValue::Bool(true));
    }
    if bundle.open_fullscreen {
        fields.insert(OPEN_FULLSCREEN_FIELD.into(), RawValue::Bool(true));
    }
    if let Some(placement) = bundle.float_placement {
        fields.insert(FLOAT_PLACEMENT_FIELD.into(), float_placement_raw(placement));
    }
    RawValue::Mapping(fields)
}

fn titles(bundle: &FloatingBundle) -> RawValue {
    RawValue::Sequence(
        bundle
            .window_titles
            .iter()
            .cloned()
            .map(RawValue::String)
            .collect(),
    )
}

pub(crate) fn encode(config: &AppConfig) -> Result<Vec<RawValue>, ConfigError> {
    let Some(source) = config.extra.get("floating") else {
        return Ok(config.floating.iter().map(plain).collect());
    };
    let source = templates(source)?;
    let mut used = vec![false; source.len()];
    let values = config
        .floating
        .iter()
        .enumerate()
        .map(|(output_index, bundle)| {
            let matched = match_candidate(&source, &used, bundle, output_index);
            let Some((index, template)) = matched else {
                return Ok(plain(bundle));
            };
            used[index] = true;
            let mut value = template.value.clone();
            match &mut value {
                RawValue::Mapping(values) => {
                    if !bundle.window_titles.is_empty() || values.contains_key(WINDOW_TITLES_FIELD)
                    {
                        values.insert(WINDOW_TITLES_FIELD.into(), titles(bundle));
                    }
                    // An enabled rule writes no field; an explicit `true` the
                    // user wrote stays as it is.
                    if !bundle.enabled {
                        values.insert(ENABLED_FIELD.into(), RawValue::Bool(false));
                    } else if values.get(ENABLED_FIELD) == Some(&RawValue::Bool(false)) {
                        values.remove(ENABLED_FIELD);
                    }
                    if bundle.open_in_main {
                        values.insert(OPEN_IN_MAIN_FIELD.into(), RawValue::Bool(true));
                    } else {
                        values.remove(OPEN_IN_MAIN_FIELD);
                        values.remove("open_in_main");
                    }
                    if bundle.sticky {
                        values.insert(STICKY_FIELD.into(), RawValue::Bool(true));
                    } else {
                        values.remove(STICKY_FIELD);
                    }
                    if bundle.open_fullscreen {
                        values.insert(OPEN_FULLSCREEN_FIELD.into(), RawValue::Bool(true));
                    } else {
                        values.remove(OPEN_FULLSCREEN_FIELD);
                        values.remove("open_fullscreen");
                    }
                    if let Some(placement) = bundle.float_placement {
                        values.insert(FLOAT_PLACEMENT_FIELD.into(), float_placement_raw(placement));
                    } else {
                        values.remove(FLOAT_PLACEMENT_FIELD);
                        values.remove("float_placement");
                    }
                }
                _ => value = plain(bundle),
            }
            Ok(value)
        })
        .collect::<Result<Vec<_>, _>>()?;
    // An inconsistent/forged backing key or an ambiguous destructive edit
    // must fail instead of dropping unknown fields. Explicit deletion requires
    // removing the corresponding source template as well.
    if source.iter().enumerate().any(|(index, entry)| {
        !used[index] && (!entry.extensions.is_empty() || !entry.bundle.window_titles.is_empty())
    }) {
        return Err(InvalidReason::UnmatchedExtensionTemplate.at("floating"));
    }
    Ok(values)
}

pub(crate) fn match_candidate<'a>(
    source: &'a [Template],
    used: &[bool],
    bundle: &FloatingBundle,
    output_index: usize,
) -> Option<(usize, &'a Template)> {
    let candidates: Vec<_> = source
        .iter()
        .enumerate()
        .filter(|(index, entry)| !used[*index] && entry.bundle.bundle_id == bundle.bundle_id)
        .collect();
    let exact: Vec<_> = candidates
        .iter()
        .copied()
        .filter(|(_, entry)| entry.bundle.window_titles == bundle.window_titles)
        .collect();
    match (candidates.as_slice(), exact.as_slice()) {
        ([], _) => None,
        ([_], _) => candidates.first().copied(),
        (_, [one]) => Some(*one),
        // Repeated identical id/title pairs have no typed identity beyond
        // their stable sequence position. Prefer the corresponding source
        // index; otherwise consume candidates in their original order.
        (_, _) => candidates
            .iter()
            .find(|(index, _)| *index == output_index)
            .or_else(|| candidates.first())
            .copied(),
    }
}
