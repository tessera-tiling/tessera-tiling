// SPDX-License-Identifier: GPL-3.0-or-later
//! The Markdown sections of the full debug report, one function per heading.
use super::REPORT_LOCALE_PREFIX;

use super::codes::{diagnostic_line, report_value};
use crate::preferences::{DebugRuntimeFacts, PreferencesModel, layout_label, layout_preview_slug};
use tessera_i18n::Localizer;

fn flag(on: bool) -> &'static str {
    if on { "[x]" } else { "[ ]" }
}

pub(super) fn header_section(localizer: &Localizer, runtime: &DebugRuntimeFacts) -> Vec<String> {
    let mut lines = vec![
        format!("# {}", localizer.text("ui-preferences-title")),
        String::new(),
        format!("- version: {}", env!("CARGO_PKG_VERSION")),
        format!("{REPORT_LOCALE_PREFIX}{}", localizer.locale()),
    ];
    lines.extend(runtime.lines().into_iter().map(|line| format!("- {line}")));
    lines
}

pub(super) fn layouts_section(model: &PreferencesModel, localizer: &Localizer) -> Vec<String> {
    vec![
        String::new(),
        format!("## {}", localizer.text("ui-tab-layouts")),
        format!(
            "- {}: {}",
            localizer.text("ui-label-layout"),
            layout_label(model.selected_layout, localizer)
        ),
        format!(
            "- {}: {}",
            localizer.text("ui-tab-layouts"),
            model
                .layouts
                .active_cycle
                .iter()
                .map(|&id| layout_preview_slug(id))
                .collect::<Vec<_>>()
                .join(", ")
        ),
        format!(
            "- {}: {}",
            localizer.text("ui-label-main-pane-count"),
            model.main_pane_count
        ),
        format!(
            "- {}: {}",
            localizer.text("ui-label-main-pane-ratio"),
            model.main_pane_ratio_percent
        ),
    ]
}

pub(super) fn scope_section(model: &PreferencesModel, localizer: &Localizer) -> Vec<String> {
    vec![
        String::new(),
        format!("## {}", localizer.text("ui-section-scope")),
        format!(
            "- {}: {}",
            localizer.text("ui-label-scope"),
            model.scope.label(localizer)
        ),
        format!(
            "- {}: {}",
            localizer.text("ui-section-arrangement"),
            localizer.text(model.arrangement.message_id().as_str())
        ),
        format!(
            "- {}: {}",
            localizer.text("ui-label-output"),
            if model.outputs.is_empty() {
                localizer.text("ui-no-output")
            } else {
                model.outputs.join(", ")
            }
        ),
    ]
}

pub(super) fn general_section(model: &PreferencesModel, localizer: &Localizer) -> Vec<String> {
    let general = &model.general;
    let padding = general.screen_padding;
    vec![
        String::new(),
        format!("## {}", localizer.text("ui-debug-report-settings")),
        format!(
            "- {} {}: {}",
            flag(general.window_margins),
            localizer.text("ui-label-window-margins"),
            general.window_margin_size
        ),
        format!(
            "- screen-padding (top/right/bottom/left): {}/{}/{}/{}",
            padding.top, padding.right, padding.bottom, padding.left
        ),
        format!(
            "- {}: {}",
            localizer.text("ui-label-window-max-count"),
            general.window_max_count
        ),
    ]
}

pub(super) fn rules_section(model: &PreferencesModel, localizer: &Localizer) -> Vec<String> {
    let floating = &model.floating;
    let applications = floating
        .applications
        .iter()
        .map(|app| report_value(&app.bundle_id))
        .collect::<Vec<_>>()
        .join(", ");
    vec![
        String::new(),
        format!("## {}", localizer.text("ui-tab-rules")),
        format!(
            "- {}: {}",
            localizer.text("ui-label-floating-applications"),
            if applications.is_empty() {
                "-"
            } else {
                applications.as_str()
            }
        ),
        format!(
            "- {} {}: {}",
            flag(floating.float_small_windows),
            localizer.text("ui-label-small-window-threshold"),
            floating.small_window_threshold
        ),
    ]
}

pub(super) fn mouse_section(model: &PreferencesModel, localizer: &Localizer) -> Vec<String> {
    let mouse = &model.mouse;
    let mut lines = vec![
        String::new(),
        format!("## {}", localizer.text("ui-tab-mouse")),
    ];
    for (id, on) in [
        ("ui-label-mouse-follows-focus", mouse.mouse_follows_focus),
        ("ui-label-focus-follows-mouse", mouse.focus_follows_mouse),
        ("ui-label-mouse-swaps-windows", mouse.mouse_swaps_windows),
        (
            "ui-label-mouse-resizes-windows",
            mouse.mouse_resizes_windows,
        ),
    ] {
        lines.push(format!("- {} {}", flag(on), localizer.text(id)));
    }
    lines
}

pub(super) fn debug_section(model: &PreferencesModel, localizer: &Localizer) -> Vec<String> {
    let mut lines = vec![
        String::new(),
        format!("## {}", localizer.text("ui-tab-about-diagnostics")),
        match &model.debug.diagnostic_summary {
            Some(summary) => diagnostic_line(
                summary,
                &model
                    .debug
                    .file_warnings
                    .iter()
                    .map(|w| w.report_row.clone())
                    .collect::<Vec<_>>(),
            ),
            None => localizer.text("ui-debug-no-snapshot"),
        },
    ];
    // The backend, spelled as `tessera --debug-info` does: its id, the experimental
    // status and each operation's availability code.
    if let Some(backend) = &model.debug.backend {
        lines.push(format!("- backend: {}", report_value(&backend.id)));
        if backend.experimental {
            lines.push(format!(
                "- backend-status: {}",
                localizer.text("log-info-backend-experimental")
            ));
        }
        lines.push(format!(
            "- capabilities: {}",
            backend
                .capabilities
                .iter()
                .map(|(operation, status)| format!("{operation}={status}"))
                .collect::<Vec<_>>()
                .join(" ")
        ));
    }
    // The system error of a configuration the session could not write: the
    // one place it may appear, redacted and on one line like any free text.
    if let Some(detail) = &model.debug.last_write_failure {
        lines.push(format!("- write_failure: {}", report_value(detail)));
    }
    lines
}
