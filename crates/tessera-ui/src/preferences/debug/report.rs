// SPDX-License-Identifier: GPL-3.0-or-later
//! The copyable report of the Debug tab: plain Markdown, untranslated codes,
//! and every absolute path redacted at the point of emission.

use crate::preferences::{DebugRuntimeFacts, PreferencesModel, edit, layout_entry, layout_label};
use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;

use crate::redact::redact_paths;
use sections::{
    debug_section, general_section, header_section, layouts_section, mouse_section, rules_section,
    scope_section,
};

mod codes;
mod sections;

/// Prefix of the window-count field in the technical report.
pub const REPORT_WINDOWS_FIELD: &str = "windows=";

/// Prefix of the locale line in the technical report.
pub const REPORT_LOCALE_PREFIX: &str = "- locale: ";

/// Prefix of the tiling-enabled field in the technical report.
pub const REPORT_TILING_ENABLED_FIELD: &str = "tiling-enabled=";
/// Plain-text markdown summary of the session, ready for a bug report.
///
/// `runtime` carries the typed facts the toolkit layer can only learn from a live
/// display (toolkit version, display name); the rest comes from `model`.
/// Labels reuse the catalog; identifiers and values stay untranslated on
/// purpose so a pasted report reads the same for every maintainer.
///
/// The report leaves the machine, so it never carries a window title (floating
/// rules list only application classes) and every absolute path in the text,
/// including a session snapshot supplied by a producer, is redacted here at the
/// point of emission.
pub fn debug_summary(
    model: &PreferencesModel,
    localizer: &Localizer,
    runtime: &DebugRuntimeFacts,
) -> String {
    let lines = [
        header_section(localizer, runtime),
        layouts_section(model, localizer),
        scope_section(model, localizer),
        general_section(model, localizer),
        rules_section(model, localizer),
        mouse_section(model, localizer),
        debug_section(model, localizer),
    ]
    .concat();

    // Fluent wraps placeables in bidi isolates; a pasted report must stay plain.
    // The redaction stays the last step, over the whole text.
    redact_paths(&lines.join("\n").replace(['\u{2068}', '\u{2069}'], ""))
}

/// The short report the About page shows: thirteen translated
/// lines in the order of the `reportText()`. The technical text
/// stays in [`debug_summary`], behind "Copy" and `tessera --debug-info`.
///
/// It carries counts and session facts only, never a window title, and any
/// path a producer put in a fact is redacted like in the full report.
pub fn debug_short_report(model: &PreferencesModel, localizer: &Localizer) -> String {
    let unknown = || localizer.text("ui-about-unknown");
    let fact = |value: &str| {
        if value.is_empty() {
            unknown()
        } else {
            value.to_owned()
        }
    };
    let line = |id: &str, name: &'static str, value: String| {
        localizer.text_with_pairs(id, &[(name, value)])
    };
    let windows = model
        .debug
        .diagnostic_summary
        .as_ref()
        .map_or_else(unknown, |summary| summary.window_count.to_string());
    let cycle = model
        .layouts
        .cycle()
        .iter()
        .map(|id| layout_label(*id, localizer))
        .collect::<Vec<_>>()
        .join(", ");

    let mut lines = vec![
        localizer.text_with_pairs(
            "ui-report-title",
            &[
                ("app", crate::APP_NAME.to_owned()),
                ("version", env!("CARGO_PKG_VERSION").to_owned()),
            ],
        ),
        line(
            "ui-report-interface",
            "value",
            fact(&model.about.ui_provider),
        ),
        line(
            "ui-report-session",
            "value",
            fact(&model.about.session.text(localizer)),
        ),
        localizer.text(if model.tiling_enabled {
            "ui-report-tiling-on"
        } else {
            "ui-report-tiling-off"
        }),
        line(
            "ui-report-monitors",
            "count",
            model.outputs.len().to_string(),
        ),
        line("ui-report-windows", "count", windows),
        line(
            "ui-report-rules",
            "count",
            model.rules().rows.len().to_string(),
        ),
        line("ui-report-cycle", "layouts", cycle),
    ];
    // The four capabilities, each read from the control that needs it.
    for (label, control) in [
        ("ui-report-capability-workspaces", edit::ASSIGNMENTS),
        ("ui-report-capability-click-picker", "rules.click-picker"),
        (
            "ui-report-capability-tray",
            edit::ControlId::ShowTrayIcon.id(),
        ),
        (
            "ui-report-capability-agents",
            edit::ControlId::McpEnabled.id(),
        ),
    ] {
        let state = if model.general.control_offered(control) {
            "ui-report-capability-available"
        } else {
            "ui-report-capability-unavailable"
        };
        lines.push(line(state, "capability", localizer.text(label)));
    }
    lines.push(localizer.text("ui-report-privacy"));

    redact_paths(&lines.join("\n").replace(['\u{2068}', '\u{2069}'], ""))
}

/// Spelled-out slug for preview assets and action suffixes (`three-column-left`).
pub fn layout_preview_slug(layout: LayoutId) -> &'static str {
    let action = layout_entry(layout).action;
    action.strip_prefix("layout-").unwrap_or(action)
}
