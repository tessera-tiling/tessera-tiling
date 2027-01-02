// SPDX-License-Identifier: GPL-3.0-or-later
//! The `debug info` report as text lines and as JSON.

use serde_json::{Value, json};
use tessera_backend::EnvironmentDebugInfo;
use tessera_backend::{Availability, BackendOperation};
use tessera_core::{ArrangementMode, TilingScope};
use tessera_i18n::{FluentArgs, Localizer};
use tessera_ui::{UiChoice, UiUnavailableReason};

use crate::error::{degraded_reason_text, ui_unavailable_text, unsupported_reason_text};
use crate::message_ids;

use super::super::{ConfigStatus, DebugInfoReport};
use super::{
    app_json, fallback_text, frame_json, frame_text, pretty, render_apps, render_windows,
    single_line, ui_json, window_json,
};

/// Stable script spelling of the tiling scope; mirrors the action ids.
fn scope_key(scope: TilingScope) -> String {
    match scope {
        TilingScope::AllOutputs => "all-outputs".to_owned(),
        TilingScope::Output(output) => format!("output-{}", output.raw()),
    }
}

/// Stable script spelling of the arrangement mode; mirrors the action ids.
fn arrangement_key(arrangement: ArrangementMode) -> &'static str {
    match arrangement {
        ArrangementMode::Shared => "shared",
        ArrangementMode::IndependentPerOutput => "independent-per-output",
    }
}

/// One prose value of the dump, with one Fluent variable. The Unicode
/// isolation marks Fluent puts around the value are dropped: the dump is plain
/// text for bug reports.
pub(super) fn dump_text(
    localizer: &Localizer,
    id: tessera_i18n::Message,
    name: &'static str,
    value: impl Into<tessera_i18n::FluentValue<'static>>,
) -> String {
    let mut args = tessera_i18n::FluentArgs::new();
    args.set(name, value);
    localizer.text_with(id, &args)
}

/// One UI provider refusal as the dump's plain text: the isolation marks
/// Fluent puts around its values are dropped, like in [`dump_text`].
pub(super) fn refusal_text(localizer: &Localizer, reason: &UiUnavailableReason) -> String {
    ui_unavailable_text(localizer, reason)
}

/// Why each unavailable operation is unavailable, in report order: the typed reason the backend
/// declared, in the dump's language.
fn unavailable_reason_texts(
    localizer: &Localizer,
    capabilities: &tessera_backend::CapabilityReport,
) -> Vec<(BackendOperation, String)> {
    capabilities
        .unavailable()
        .into_iter()
        .filter_map(|operation| {
            let reason = capabilities.unavailable_reason(operation)?;
            // The dump line already starts with the op id; don't repeat it in the reason.
            let text = if matches!(reason, tessera_backend::UnsupportedReason::NotImplemented) {
                localizer.text(message_ids::DEBUG_NOT_IMPLEMENTED)
            } else {
                unsupported_reason_text(localizer, operation, reason)
            };
            Some((operation, text))
        })
        .collect()
}

/// One operation's availability as the dump's plain text: a degradation reads
/// in the dump's language; the other states are stable ids.
fn availability_text(localizer: &Localizer, availability: &Availability) -> String {
    match availability {
        Availability::Degraded(reason) => {
            format!("degraded ({})", degraded_reason_text(localizer, reason))
        }
        other => other.to_string(),
    }
}

/// The `desktops:` value: a count and the current one, or the localized "unavailable" when the
/// system exposes no desktops at all.
fn desktops_text(localizer: &Localizer, environment: &EnvironmentDebugInfo, unset: &str) -> String {
    if environment.desktop_count == 0 && environment.current_desktop.is_none() {
        return localizer.text(message_ids::DEBUG_DESKTOPS_UNAVAILABLE);
    }
    let mut args = FluentArgs::new();
    args.set("count", environment.desktop_count);
    args.set(
        "current",
        environment
            .current_desktop
            .map_or_else(|| unset.to_owned(), |index| index.to_string()),
    );
    localizer.text_with(message_ids::DEBUG_DESKTOPS, &args)
}

/// Renders `tessera --debug-info` output.
///
/// The field labels are stable identifiers; the prose values speak the
/// language the report names (`locale:`).
pub fn render_debug_info(report: &DebugInfoReport, json: bool) -> String {
    if json {
        return pretty(&debug_info_json(report));
    }
    let localizer = Localizer::with_locale(&report.locale);
    let mut lines = Vec::new();
    push_identity_lines(&mut lines, report, &localizer);
    push_capability_lines(&mut lines, report, &localizer);
    push_session_lines(&mut lines, report, &localizer);
    push_inventory_lines(&mut lines, report);
    lines.join("\n")
}

fn push_identity_lines(lines: &mut Vec<String>, report: &DebugInfoReport, localizer: &Localizer) {
    let unset = "-";
    lines.extend([
        format!("tessera: {}", report.version),
        format!("locale: {}", report.locale),
        format!("desktop: {}", report.desktop.as_deref().unwrap_or(unset)),
        format!(
            "session-type: {}",
            report.session_type.as_deref().unwrap_or(unset)
        ),
        format!("display: {}", report.display.as_deref().unwrap_or(unset)),
        format!(
            "ui-provider: {}",
            match &report.ui {
                Ok(choice) => choice.id.to_string(),
                Err(error) => dump_text(
                    localizer,
                    message_ids::DEBUG_UI_NONE,
                    "error",
                    single_line(error.as_str())
                ),
            }
        ),
    ]);
    lines.extend(
        report
            .host
            .iter()
            .map(|fact| format!("{}: {}", fact.key, single_line(&fact.value))),
    );
    if let Ok(UiChoice {
        fallback: Some(fallback),
        ..
    }) = &report.ui
    {
        lines.push(format!(
            "ui-provider-fallback: {}",
            fallback_text(localizer, fallback)
        ));
    }
    for plugin in &report.ui_plugins {
        lines.push(format!(
            "ui-plugin: {} [{}]",
            plugin_path_text(&plugin.path),
            plugin.providers.join(", ")
        ));
    }
    if report.backend_experimental {
        lines.push(format!(
            "backend-status: {}",
            localizer.text(message_ids::BACKEND_EXPERIMENTAL)
        ));
    }
}

fn capability_codes<'a>(
    report: &'a DebugInfoReport,
    localizer: &'a Localizer,
) -> impl Iterator<Item = (String, String)> + 'a {
    let (name, code) =
        tessera_ui::preferences::BackendFacts::mouse_resize_capability(report.reports_mouse_resize);
    BackendOperation::ALL
        .into_iter()
        .map(move |operation| {
            (
                operation.to_string(),
                availability_text(localizer, report.capabilities.availability(operation)),
            )
        })
        .chain(std::iter::once((name, code.to_owned())))
}

fn push_capability_lines(lines: &mut Vec<String>, report: &DebugInfoReport, localizer: &Localizer) {
    lines.push(format!(
        "capabilities: {}",
        single_line(
            &capability_codes(report, localizer)
                .map(|(name, code)| format!("{name}={code}"))
                .collect::<Vec<_>>()
                .join(" ")
        )
    ));
    lines.push(format!(
        "unavailable-operations: {}",
        report
            .capabilities
            .unavailable()
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join(", ")
    ));
    lines.extend(
        unavailable_reason_texts(localizer, &report.capabilities)
            .into_iter()
            .map(|(operation, reason)| format!("  {operation}: {}", single_line(&reason))),
    );
    lines.push(format!(
        "hidden-controls: {}",
        if report.hidden_controls.is_empty() {
            localizer.text(message_ids::DEBUG_HIDDEN_CONTROLS_NONE)
        } else {
            report
                .hidden_controls
                .iter()
                .map(|(id, reason)| format!("{id}={}", single_line(reason)))
                .collect::<Vec<_>>()
                .join("; ")
        }
    ));
}

fn push_session_lines(lines: &mut Vec<String>, report: &DebugInfoReport, localizer: &Localizer) {
    let unset = "-";
    let environment = &report.environment;
    lines.extend([
        format!(
            "window-manager: {}",
            environment.window_manager.as_deref().unwrap_or(unset)
        ),
        format!(
            "config: {} ({})",
            report
                .config_path
                .as_ref()
                .map_or_else(|| unset.to_owned(), |path| plugin_path_text(path)),
            match &report.config_status {
                ConfigStatus::Missing => localizer.text(message_ids::DEBUG_CONFIG_MISSING),
                ConfigStatus::Loaded { diagnostics } => dump_text(
                    localizer,
                    message_ids::DEBUG_CONFIG_LOADED,
                    "diagnostics",
                    *diagnostics
                ),
                ConfigStatus::Invalid(error) => dump_text(
                    localizer,
                    message_ids::DEBUG_CONFIG_INVALID,
                    "error",
                    single_line(&config_error_text(error))
                ),
            }
        ),
        // Scope and arrangement are runtime state. A headless dump cannot read
        // the running controller, so it reports the values a fresh session
        // starts with; the stable spellings match the action ids.
        format!("scope: {}", scope_key(report.scope)),
        format!("arrangement: {}", arrangement_key(report.arrangement)),
        format!("desktops: {}", desktops_text(localizer, environment, unset)),
    ]);
    if let Some(active) = environment.active_window {
        lines.push(format!("active-window: {active}"));
    }
    if !environment.desktop_names.is_empty() {
        lines.push(format!(
            "desktop-names: {}",
            single_line(&environment.desktop_names.join(", "))
        ));
    }
    lines.extend(
        environment
            .details
            .iter()
            .map(|(key, value)| format!("detail-{key}: {}", single_line(value))),
    );
    lines.push(format!("monitors: {}", environment.monitors.len()));
    let primary = format!(" {}", localizer.text(message_ids::DEBUG_MONITOR_PRIMARY));
    for monitor in &environment.monitors {
        lines.push(format!(
            "  {}{} {}",
            single_line(&monitor.name),
            if monitor.primary {
                primary.as_str()
            } else {
                ""
            },
            frame_text(monitor.frame)
        ));
    }
}

fn push_inventory_lines(lines: &mut Vec<String>, report: &DebugInfoReport) {
    lines.push(format!("windows: {}", report.windows.len()));
    if !report.windows.is_empty() {
        lines.extend(
            render_windows(&report.windows, false)
                .lines()
                .map(|line| format!("  {line}")),
        );
    }
    if let Some(apps) = &report.apps {
        lines.push(format!("apps: {}", apps.len()));
        if !apps.is_empty() {
            lines.extend(
                render_apps(apps, false)
                    .lines()
                    .map(|line| format!("  {line}")),
            );
        }
    }
    // A failed read is named, so an empty inventory never reads like a
    // healthy session.
    for failure in &report.inspection_failures {
        lines.push(format!(
            "inspection-failure: {}: {}",
            failure.read.key(),
            single_line(&failure.error)
        ));
    }
}

/// A rendered configuration error as the pasted report shows it: the home directory collapsed to
/// `~` wherever the message embeds a path, like [`plugin_path_text`], a value of the file that the
/// parser quotes left out, and the Bidi, line-separator,
/// DEL and C1 characters neutralized without cutting the message. Only the C0 control characters
/// stay: the text renderer folds them with `single_line` and the JSON renderer escapes every one
/// of them, so a multi-line YAML error keeps its line breaks in JSON.
fn config_error_text(error: &str) -> String {
    let home = crate::platform::dirs().ok().map(|dirs| dirs.home.as_path());
    let redacted =
        tessera_ui::redact::redact_quoted(&tessera_ui::plugin::redact_home_in_text(error, home));
    let clean = tessera_ui::redact::sanitize_chars(&redacted);
    redacted
        .chars()
        .zip(clean.chars())
        .map(|(original, cleaned)| if original < ' ' { original } else { cleaned })
        .collect()
}

/// A loaded plugin's path as the pasted report shows it: the home directory collapsed to `~`,
/// like the refusals of the loader.
fn plugin_path_text(path: &std::path::Path) -> String {
    let home = crate::platform::dirs().ok().map(|dirs| dirs.home.as_path());
    let redacted = tessera_ui::plugin::redact_home(path, home);
    tessera_ui::plugin::sanitize_report(&redacted)
}

fn debug_info_json(report: &DebugInfoReport) -> Value {
    let environment = &report.environment;
    let localizer = Localizer::with_locale(&report.locale);
    let mut config = json!({
        "path": report.config_path.as_ref().map(|path| plugin_path_text(path)),
        "status": report.config_status.key(),
    });
    match &report.config_status {
        ConfigStatus::Loaded { diagnostics } => config["diagnostics"] = json!(diagnostics),
        ConfigStatus::Invalid(error) => config["error"] = json!(config_error_text(error)),
        ConfigStatus::Missing => {}
    }
    let mut value = json!({
        "version": report.version,
        "locale": report.locale,
        "desktop": report.desktop,
        "session_type": report.session_type,
        "display": report.display,
        "backend_experimental": report.backend_experimental,
        "ui": ui_json(&localizer, &report.ui),
        "capabilities": capability_codes(report, &localizer)
            .map(|(name, code)| (name, Value::String(code)))
            .collect::<serde_json::Map<String, Value>>(),
        "unavailable_operations": report.capabilities.unavailable().iter().map(ToString::to_string).collect::<Vec<_>>(),
        "unavailable_reasons": unavailable_reason_texts(&localizer, &report.capabilities)
            .into_iter()
            .map(|(operation, reason)| (operation.to_string(), Value::String(reason)))
            .collect::<serde_json::Map<String, Value>>(),
        "hidden_controls": report.hidden_controls,
        "window_manager": environment.window_manager,
        "config": config,
        "scope": scope_key(report.scope),
        "arrangement": arrangement_key(report.arrangement),
        "desktops": {
            "count": environment.desktop_count,
            "current": environment.current_desktop,
            "names": environment.desktop_names,
            "active_window": environment.active_window,
        },
        "details": environment.details.iter().map(|(key, value)| {
            json!({"key": key, "value": value})
        }).collect::<Vec<_>>(),
        "monitors": environment.monitors.iter().map(|monitor| json!({
            "name": monitor.name,
            "primary": monitor.primary,
            "frame": frame_json(monitor.frame),
        })).collect::<Vec<_>>(),
        "windows": report.windows.iter().map(window_json).collect::<Vec<_>>(),
        "inspection_failures": report.inspection_failures.iter()
            .map(|failure| json!({"read": failure.read.key(), "error": failure.error}))
            .collect::<Vec<_>>(),
    });
    if !report.ui_plugins.is_empty() {
        value["ui_plugins"] = report
            .ui_plugins
            .iter()
            .map(|plugin| json!({"path": plugin_path_text(&plugin.path), "providers": plugin.providers}))
            .collect();
    }
    if !report.host.is_empty() {
        value["host"] = report
            .host
            .iter()
            .map(|fact| (fact.key.to_owned(), Value::String(fact.value.clone())))
            .collect::<serde_json::Map<String, Value>>()
            .into();
    }
    if let Some(apps) = &report.apps {
        value["apps"] = Value::Array(apps.iter().map(app_json).collect());
    }
    value
}

#[cfg(test)]
mod tests {
    use tessera_backend::BackendOperation;

    use super::*;
    #[test]
    fn unavailable_operations_carry_the_reason_their_backend_declared() {
        use tessera_backend::{CapabilityReport, OperationSet, UnsupportedReason};
        let localizer = Localizer::with_locale("en");
        let report = CapabilityReport::from_operations(OperationSet::from_slice(&[
            BackendOperation::WindowEnumerate,
        ]))
        .with_unavailable_reasons(&[
            (
                BackendOperation::WindowMove,
                UnsupportedReason::PermissionRequired,
            ),
            (
                BackendOperation::WindowEnumerate,
                UnsupportedReason::PermissionRequired,
            ),
        ]);
        let reasons = unavailable_reason_texts(&localizer, &report);
        assert_eq!(
            reasons.len(),
            BackendOperation::ALL.len() - 1,
            "available op has no reason"
        );
        let find = |operation| {
            reasons
                .iter()
                .find(|(op, _)| *op == operation)
                .map(|(_, text)| text.as_str())
        };
        assert_eq!(
            find(BackendOperation::WindowMove),
            Some("needs a permission that has not been granted")
        );
        assert_eq!(
            find(BackendOperation::WindowResize),
            Some("not implemented by this adapter"),
            "the line already names the op; the reason must not repeat it"
        );
        assert_eq!(find(BackendOperation::WindowEnumerate), None);
    }
}
