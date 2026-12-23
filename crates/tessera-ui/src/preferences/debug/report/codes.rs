// SPDX-License-Identifier: GPL-3.0-or-later
//! The untranslated codes of the copyable report: free-text values percent-encoded after
//! path redaction, and the one-line diagnostic snapshot built from them.

use super::{REPORT_TILING_ENABLED_FIELD, REPORT_WINDOWS_FIELD};
use crate::preferences::{
    DiagnosticRow, DiagnosticSummary, DivergenceRow, divergence_message, layout_preview_slug,
    rect_code, window_code,
};
use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, utf8_percent_encode};
use tessera_core::conciliation::{DivergenceKind, SettleOutcome, SettleStatus};

use crate::redact::{REDACTED, redact_paths};

/// What a free-text report value keeps as it is: `[A-Za-z0-9._+-]`. The rest,
/// the report's own separators (`:`, `=`, `,`, `;`) included, is
/// percent-encoded.
const REPORT_VALUE_KEEPS: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'.')
    .remove(b'_')
    .remove(b'+')
    .remove(b'-');

/// One free-text value of the copyable report: absolute paths redacted, then
/// everything outside `[A-Za-z0-9._+-]` percent-encoded (the redaction marker
/// is kept as it is). Read back, `foo%3Aattempts%3D9` is the class
/// `foo:attempts=9`, not a second `attempts` field.
pub(super) fn report_value(value: &str) -> String {
    redact_paths(value)
        .split(REDACTED)
        .map(|part| utf8_percent_encode(part, REPORT_VALUE_KEEPS).to_string())
        .collect::<Vec<_>>()
        .join(REDACTED)
}

/// The stable report code of one divergence:
/// `<kind>:window=<id>:app=<class>:<fields>:attempts=<n>:exhausted=<bool>`,
/// the class percent-encoded by `report_value`. A window without a class has
/// no `app` field: any marker in its place could also be a class.
fn divergence_code(row: &DivergenceRow) -> String {
    let divergence = &row.divergence;
    let kind = divergence_message(&divergence.kind)
        .as_str()
        .trim_start_matches("ui-debug-divergence-");
    let fields = match divergence.kind {
        DivergenceKind::FrameMismatch {
            requested,
            observed,
        } => format!(
            ":requested={}:observed={}",
            rect_code(requested),
            rect_code(observed)
        ),
        DivergenceKind::WrongWorkspace { expected, observed } => {
            format!(":expected={}:observed={}", expected.raw(), observed.raw())
        }
        DivergenceKind::StillMapped | DivergenceKind::Missing => String::new(),
    };
    format!(
        "{kind}:window={}{}{fields}:attempts={}:exhausted={}",
        window_code(divergence.window),
        row.app
            .as_deref()
            .map_or_else(String::new, |app| format!(":app={}", report_value(app))),
        divergence.attempts,
        divergence.exhausted,
    )
}

/// The stable report code of one explained geometry outcome.
fn outcome_code(outcome: &SettleOutcome) -> String {
    let status = match outcome.status {
        SettleStatus::Applied => "applied",
        SettleStatus::Clamped => "clamped",
        SettleStatus::Rejected => "rejected",
        SettleStatus::Suppressed => "suppressed",
    };
    format!(
        "{status}:window={}:requested={}:effective={}",
        window_code(outcome.window),
        rect_code(outcome.requested),
        rect_code(outcome.effective)
    )
}

/// The stable report code of one diagnostic row: its catalog id without the
/// `ui-debug-` area, then each argument as `:name=value`, the value
/// percent-encoded by `report_value`.
fn diagnostic_code(row: &DiagnosticRow) -> String {
    let mut code = row
        .message_id
        .as_str()
        .trim_start_matches("ui-debug-")
        .to_owned();
    for (name, value) in &row.args {
        code.push_str(&format!(":{name}={}", report_value(value)));
    }
    code
}

/// Joins report codes with `,`, or `-` for an empty list.
fn code_list<T>(items: &[T], code: impl Fn(&T) -> String) -> String {
    if items.is_empty() {
        "-".to_owned()
    } else {
        items.iter().map(code).collect::<Vec<_>>().join(",")
    }
}

/// Renders the typed snapshot as one `key=value` line with untranslated
/// identifiers, so a pasted report reads the same for every maintainer. Only the entries of
/// `file_warnings`, the ignored settings of the file, keep the sentence the page shows.
pub(super) fn diagnostic_line(summary: &DiagnosticSummary, file_warnings: &[String]) -> String {
    let scope = summary.scope.code();
    let arrangement = summary.arrangement.code();
    let outputs = if summary.outputs.is_empty() {
        "-".to_owned()
    } else {
        summary
            .outputs
            .iter()
            .map(|output| report_value(output))
            .collect::<Vec<_>>()
            .join(",")
    };
    let divergences = code_list(&summary.divergences, divergence_code);
    let geometry_outcomes = code_list(&summary.geometry_outcomes, outcome_code);
    let observation_failures = code_list(&summary.observation_failures, diagnostic_code);
    let missing_operations = code_list(&summary.missing_operations, diagnostic_code);
    let workspace_layout_warnings = code_list(&summary.workspace_layout_warnings, diagnostic_code);
    let workspace_assignment_diagnostics =
        code_list(&summary.workspace_assignment_diagnostics, diagnostic_code);
    let config_warnings: Vec<String> = summary
        .config_warnings
        .iter()
        .map(diagnostic_code)
        .chain(file_warnings.iter().map(|line| report_value(line)))
        .collect();
    let config_warnings = code_list(&config_warnings, String::clone);
    format!(
        "layout={}; scope={scope}; arrangement={arrangement}; main-pane-count={}; main-pane-ratio={:.3}; outputs={outputs}; {REPORT_WINDOWS_FIELD}{}; {REPORT_TILING_ENABLED_FIELD}{}; divergences={}; geometry-outcomes={}; missing-operations={missing_operations}; observation-failures={}; workspace-layout-warnings={}; workspace-assignment-diagnostics={}; config-warnings={}",
        layout_preview_slug(summary.layout),
        summary.main_pane_count,
        summary.main_pane_ratio,
        summary.window_count,
        summary.tiling_enabled,
        divergences,
        geometry_outcomes,
        observation_failures,
        workspace_layout_warnings,
        workspace_assignment_diagnostics,
        config_warnings,
    )
}
