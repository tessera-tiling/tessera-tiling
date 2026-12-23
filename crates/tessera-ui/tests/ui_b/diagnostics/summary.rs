// SPDX-License-Identifier: GPL-3.0-or-later
//! The summary the debug report shows: the session snapshot the report carries and the
//! report itself, in the reader's language.

use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;
use tessera_ui::preferences::{DebugRuntimeFacts, DiagnosticSummary};
use tessera_ui::{ArrangementChoice, PreferencesModel, ScopeChoice, debug_summary};

/// Typed session snapshot with a chosen window count; the rest is fixed.
fn session_snapshot(window_count: usize) -> DiagnosticSummary {
    DiagnosticSummary {
        layout: LayoutId::Tall,
        scope: ScopeChoice::AllOutputs,
        arrangement: ArrangementChoice::Shared,
        main_pane_count: 1,
        main_pane_ratio: 0.5,
        outputs: vec!["HDMI-1".into()],
        window_count,
        managed_window_count: window_count,
        tiling_enabled: true,
        divergences: vec![],
        geometry_outcomes: vec![],
        missing_operations: vec![],
        observation_failures: vec![],
        workspace_layout_warnings: vec![],
        workspace_assignment_diagnostics: vec![],
        config_warnings: vec![],
    }
}

#[test]
fn test_debug_summary_is_plain_markdown_and_localized() {
    let english = Localizer::with_locale("en");
    let portuguese = Localizer::with_locale("pt-BR");
    let mut model = PreferencesModel::new(&english);
    model.outputs = vec!["HDMI-1".into(), "eDP-1".into()];
    model.scope = ScopeChoice::Output("HDMI-1".into());
    model.selected_layout = LayoutId::Wide;

    let runtime = DebugRuntimeFacts::new(None, None, None).with_host_fact("gtk", "4.18.0");
    let en = debug_summary(&model, &english, &runtime);

    assert!(en.starts_with("# "), "{en}");
    assert!(en.contains("## "), "{en}");
    assert!(en.contains("- gtk: 4.18.0"), "{en}");
    assert!(en.contains("- locale: en"), "{en}");
    assert!(en.contains("HDMI-1, eDP-1"), "{en}");
    assert!(en.contains(&english.text("ui-debug-no-snapshot")), "{en}");
    assert!(en.contains("[x] "), "{en}");
    assert!(!en.contains("ui-"), "unresolved catalog id in:\n{en}");
    assert!(!en.contains('\u{2068}'), "stray bidi isolate in:\n{en}");

    let pt = debug_summary(&model, &portuguese, &runtime);
    assert!(pt.contains("- locale: pt-BR"), "{pt}");
    assert!(!pt.contains("ui-"), "unresolved catalog id in:\n{pt}");

    // A session snapshot replaces the placeholder.
    model.debug.diagnostic_summary = Some(session_snapshot(7));
    let with_snapshot = debug_summary(&model, &english, &DebugRuntimeFacts::default());
    assert!(
        with_snapshot.ends_with("windows=7; tiling-enabled=true; divergences=-; geometry-outcomes=-; missing-operations=-; observation-failures=-; workspace-layout-warnings=-; workspace-assignment-diagnostics=-; config-warnings=-"),
        "{with_snapshot}"
    );
    assert!(!with_snapshot.contains(&english.text("ui-debug-no-snapshot")));
}
