// SPDX-License-Identifier: GPL-3.0-or-later
//! The load diagnostics each stored key can produce.

use crate::bindings::is_binding_key;
use crate::schema::is_preference_key;
use crate::{ConfigDiagnostic, RawValue, ValueError};

/// One `error-config-unsupported-key` per nested field path (kept on save).
fn push_unsupported(diagnostics: &mut Vec<ConfigDiagnostic>, paths: Vec<String>) {
    diagnostics.extend(
        paths
            .into_iter()
            .map(|path| ConfigDiagnostic::unsupported(path.clone(), path)),
    );
}

/// Reports a stored value `validate_raw_value` refuses under `message_id`.
fn push_invalid(
    message_id: &'static str,
    key: &str,
    value: &RawValue,
    diagnostics: &mut Vec<ConfigDiagnostic>,
) {
    if let Err(detail) = crate::validate_raw_value(key, value) {
        diagnostics.push(ConfigDiagnostic::new(message_id, key, detail.to_string()));
    }
}

type KeyDiagnostics = fn(&str, &RawValue, &mut Vec<ConfigDiagnostic>);

/// The diagnostics each diagnosed key adds; a new diagnosed key is one row.
const KEY_DIAGNOSTICS: &[(&str, KeyDiagnostics)] = &[
    (crate::WINDOW_WORKSPACES_KEY, |key, value, diagnostics| {
        push_invalid(
            "error-config-invalid-workspace-assignment",
            key,
            value,
            diagnostics,
        );
        if let RawValue::Sequence(items) = value {
            push_unsupported(
                diagnostics,
                crate::windows_rules::workspace_assignments::unsupported_fields(items),
            );
        }
    }),
    (crate::WORKSPACE_LAYOUTS_KEY, |key, value, diagnostics| {
        match crate::validate_raw_value(key, value) {
            Err(ValueError::WorkspaceLayout(problem)) => diagnostics.push(problem.diagnostic()),
            Err(other) => diagnostics.push(ConfigDiagnostic::new(
                "error-config-invalid-workspace-layout",
                key,
                other.to_string(),
            )),
            Ok(()) => {}
        }
        if let RawValue::Mapping(entries) = value {
            push_unsupported(
                diagnostics,
                crate::layouts::workspace_layouts::unsupported_fields(entries),
            );
        }
    }),
    (crate::OUTPUT_LAYOUTS_KEY, |key, value, diagnostics| {
        push_invalid(
            "error-config-invalid-output-layout",
            key,
            value,
            diagnostics,
        );
    }),
    (crate::PROFILES_KEY, |key, value, diagnostics| {
        push_invalid("error-profile-invalid", key, value, diagnostics);
        diagnostics.extend(crate::profiles::diagnostics(value));
    }),
    (crate::preferences::LANGUAGE_KEY, |_, value, diagnostics| {
        diagnostics.extend(crate::preferences::unknown_language_diagnostic(value));
    }),
];

pub(super) fn entry_diagnostics(
    key: &str,
    value: &RawValue,
    diagnostics: &mut Vec<ConfigDiagnostic>,
) {
    for (_, check) in KEY_DIAGNOSTICS.iter().filter(|(row, _)| *row == key) {
        check(key, value, diagnostics);
    }
    diagnostics.extend(crate::preferences::unknown_choice_diagnostic(key, value));
    if crate::bindings::is_command_key(key)
        && crate::bindings::command_from_raw(value, key).is_err()
    {
        diagnostics.push(ConfigDiagnostic::new(
            "error-config-invalid-shortcut",
            key,
            format!(
                "{key}: {}",
                serde_json::to_string(value).unwrap_or_else(|_| format!("{value:?}"))
            ),
        ));
    }
    if !is_preference_key(key)
        && !is_binding_key(key)
        && key != crate::OUTPUT_LAYOUTS_KEY
        && key != crate::WORKSPACE_LAYOUTS_KEY
        && key != crate::DESKTOPS_KEY
        && key != crate::SPANNING_OUTPUTS_KEY
        && key != crate::TOPOLOGY_PROFILES_KEY
        && key != crate::LAYOUT_SUGGESTIONS_KEY
        && key != crate::WINDOW_WORKSPACES_KEY
        && key != crate::PRESETS_KEY
        && key != "session-shortcuts"
        && key != crate::sync::SYNC_LOCAL_KEYS
        && key != crate::PROFILES_KEY
    {
        diagnostics.push(ConfigDiagnostic::unsupported(key, key));
    }
}
