// SPDX-License-Identifier: GPL-3.0-or-later
//! The About facts every provider shows come from one place.

use std::rc::Rc;
use tessera_core::layout::LayoutId;
use tessera_i18n::{Localizer, fluent_args, shipped_locales};
use tessera_ui::preferences::edit::ControlId;
use tessera_ui::preferences::{
    AboutField, AboutState, DebugRuntimeFacts, DiagnosticSummary, DiagnosticsState, WarningKind,
    WindowManagerId, WorkspaceAssignmentRow, copyright_line, hidden_controls, license_text,
};
use tessera_ui::{
    ArrangementChoice, PreferencesModel, ScopeChoice, debug_short_report, debug_summary,
};

/// "O que este sistema não oferece" lists capabilities, so two hidden controls
/// of the same capability, even with different reasons, are one line under its label.
#[test]
fn two_hidden_controls_of_one_capability_are_one_line() {
    let localizer = Localizer::with_locale("en");
    let mut model = PreferencesModel::new(&localizer);
    let unavailable = &mut model.general.unavailable;
    unavailable.insert("workspaces.assignments".into(), "Cannot move".into());
    unavailable.insert(ControlId::FollowThrown.id().into(), "Cannot list".into());

    let rows = hidden_controls(&model, &localizer);

    assert_eq!(rows.len(), 1, "{rows:?}");
    assert_eq!(rows[0].title, localizer.text("ui-about-cap-areas"));
    assert_eq!(rows[0].ids.len(), 2);
    assert!(rows[0].reason.contains("Cannot move") && rows[0].reason.contains("Cannot list"));
}

/// A hidden control that is not a capability (the one that would cover the
/// menu bar) has no line; the capability next to it keeps its own.
#[test]
fn a_hidden_control_that_is_not_a_capability_has_no_line() {
    let localizer = Localizer::with_locale("en");
    let mut model = PreferencesModel::new(&localizer);
    let unavailable = &mut model.general.unavailable;
    unavailable.insert(ControlId::IgnoreMenuBar.id().into(), "Menu bar".into());
    unavailable.insert(ControlId::FollowThrown.id().into(), "Cannot list".into());

    let rows = hidden_controls(&model, &localizer);

    assert_eq!(rows.len(), 1, "{rows:?}");
    assert_eq!(rows[0].title, localizer.text("ui-about-cap-areas"));
}

/// Saved area rules on a system without areas are a counted notice line.
#[test]
fn area_rules_without_areas_are_a_counted_notice_line() {
    let localizer = Rc::new(Localizer::with_locale("en"));
    let mut model = PreferencesModel::new(&localizer);
    model.workspace_assignment_rows = vec![WorkspaceAssignmentRow {
        id: "firefox".into(),
        window_titles: Vec::new(),
        destination: tessera_core::rules::RuleDestination::named(
            tessera_core::model::WorkspaceId::new(1),
        ),
        enabled: true,
    }];
    model
        .general
        .unavailable
        .insert("workspaces.assignments".into(), String::new());

    let entries = DiagnosticsState::new(model, Rc::clone(&localizer))
        .warning_entries()
        .expect("a notice");

    for (count, title) in [
        (1, "1 inactive workspace rule"),
        (3, "3 inactive workspace rules"),
    ] {
        let args = fluent_args!["count" => count];
        assert_eq!(
            localizer.text_with("ui-about-area-rules-title", &args),
            title
        );
        let line = localizer.text_with("ui-about-hidden-area-rules", &args);
        assert!(line.starts_with(&format!("{title}.")), "{line}");
        if count == 1 {
            assert!(
                entries.contains(&(WarningKind::Problem, line)),
                "{entries:?}"
            );
        }
    }
}

#[test]
fn copyright_is_the_license_line_with_the_symbol() {
    let line = copyright_line().expect("LICENSE has a copyright line");

    assert!(line.starts_with('©'), "{line}");
    assert!(!line.contains("(c)"), "{line}");
    assert!(license_text().contains(line.trim_start_matches('©').trim()));
}
/// The window manager the backend reported is a typed fact: the page names it from the
/// catalog in the language of the page, and no backend string is compared anywhere.
#[test]
fn about_names_macos_window_server_in_every_locale() {
    let base = Localizer::with_locale("en");
    let mut model = PreferencesModel::new(&base);
    model.about.window_manager = WindowManagerId::MacosWindowServer;

    for locale in ["en", "pt-BR"] {
        let localizer = Rc::new(Localizer::with_locale(locale));
        let named =
            AboutState::new(model.clone(), Rc::clone(&localizer)).fact(AboutField::WindowManager);
        assert_eq!(
            named,
            localizer.text("ui-about-window-manager-macos"),
            "{locale}"
        );
        assert_ne!(
            named, "WindowServer",
            "{locale}: the backend's name is not the contract"
        );
    }
}
#[test]
fn about_names_kwin_script_in_every_locale() {
    let base = Localizer::with_locale("en");
    let mut model = PreferencesModel::new(&base);
    model.about.window_manager = WindowManagerId::KWin;

    for locale in shipped_locales() {
        let localizer = Rc::new(Localizer::with_locale(locale));
        let named =
            AboutState::new(model.clone(), Rc::clone(&localizer)).fact(AboutField::WindowManager);
        assert_eq!(named, localizer.text("ui-about-kwin-script"), "{locale}");
        assert_ne!(
            named, "KWin",
            "{locale}: the backend's name is not the contract"
        );
    }
}

/// The session of `reportText()`: AppKit on macOS, tiling on, two monitors,
/// nine windows, five rules, the four-layout cycle, and no workspace API.
fn reference_session(localizer: &Localizer) -> PreferencesModel {
    let mut model = PreferencesModel::new(localizer);
    model.about.ui_provider = "AppKit".into();
    model.about.session = tessera_ui::preferences::SessionKind::MacosAqua { major: 27 };
    model.tiling_enabled = true;
    model.outputs = vec!["Built-in".into(), "/home/alice/DP-1".into()];
    model.layouts.active_cycle = vec![
        LayoutId::Tall,
        LayoutId::Wide,
        LayoutId::Column,
        LayoutId::Maximized,
    ];
    model.workspace_assignment_rows = (0..5)
        .map(|index| WorkspaceAssignmentRow {
            id: format!("app-{index}"),
            window_titles: vec!["Secret document".into()],
            destination: tessera_core::rules::RuleDestination::named(
                tessera_core::model::WorkspaceId::new(1),
            ),
            enabled: true,
        })
        .collect();
    model
        .general
        .unavailable
        .insert("workspaces.assignments".into(), "No Spaces API".into());
    model.debug.diagnostic_summary = Some(DiagnosticSummary {
        layout: LayoutId::Tall,
        scope: ScopeChoice::AllOutputs,
        arrangement: ArrangementChoice::Shared,
        main_pane_count: 1,
        main_pane_ratio: 0.5,
        outputs: vec!["Built-in".into()],
        window_count: 9,
        managed_window_count: 7,
        tiling_enabled: true,
        divergences: vec![],
        geometry_outcomes: vec![],
        missing_operations: vec![],
        observation_failures: vec![],
        workspace_layout_warnings: vec![],
        workspace_assignment_diagnostics: vec![],
        config_warnings: vec![],
    });
    model
}

#[test]
fn the_page_report_names_what_the_session_did_not_report() {
    let localizer = Localizer::with_locale("en");
    let mut model = PreferencesModel::new(&localizer);
    model.tiling_enabled = false;
    let report = debug_short_report(&model, &localizer);
    let unknown = localizer.text("ui-about-unknown");

    assert!(
        report.contains(&format!("Interface: {unknown}")),
        "{report}"
    );
    assert!(report.contains(&format!("Windows: {unknown}")), "{report}");
    assert!(report.contains("Window organizing: off"), "{report}");
}

#[test]
fn the_page_report_is_short_private_and_translated_everywhere() {
    for locale in shipped_locales() {
        let localizer = Localizer::with_locale(locale);
        let model = reference_session(&localizer);
        let report = debug_short_report(&model, &localizer);

        assert_eq!(report.lines().count(), 13, "{locale}:\n{report}");
        assert!(!report.contains("ui-report-"), "{locale}:\n{report}");
        assert!(!report.contains(['\u{2068}', '\u{2069}']), "{locale}");
        for secret in ["Secret document", "/home/alice", "DP-1"] {
            assert!(!report.contains(secret), "{locale}: {secret} in\n{report}");
        }
        // The technical text stays behind "Copy" and `tessera --debug-info`.
        assert_ne!(
            report,
            debug_summary(&model, &localizer, &DebugRuntimeFacts::default())
        );
    }
}

/// The Notices rows are a bold title and a line under it: the shortcut conflict
/// and the failed save carry both in every language, split at the first sentence.
#[test]
fn a_conflict_and_a_failed_save_are_a_title_and_a_text_in_every_language() {
    use tessera_ui::preferences::split_sentence;
    use tessera_ui::{ShortcutAction, ShortcutCollisionRow};
    for locale in shipped_locales() {
        let localizer = Rc::new(Localizer::with_locale(locale));
        let mut model = PreferencesModel::new(&localizer);
        model.shortcuts.collisions.push(ShortcutCollisionRow {
            command: ShortcutAction::CycleLayoutForward.action_id().into(),
            accelerator: "<Super>space".to_owned(),
            owner: "org.example.Owner".to_owned(),
        });
        model.debug.last_write_failure = Some("disk full".to_owned());
        let entries = DiagnosticsState::new(model, Rc::clone(&localizer))
            .warning_entries()
            .expect("two warnings");
        for kind in [WarningKind::Conflict, WarningKind::Failure] {
            let (_, text) = entries
                .iter()
                .find(|(entry_kind, _)| *entry_kind == kind)
                .unwrap_or_else(|| panic!("{locale}: no {kind:?} in {entries:?}"));
            let (title, body) = split_sentence(text);
            assert!(!title.is_empty(), "{locale} {kind:?}: {text}");
            assert!(
                body.is_some(),
                "{locale} {kind:?}: one sentence only: {text}"
            );
        }
    }
}

/// The debug buttons are named by the anchors the core publishes, so a provider reads them
/// instead of spelling them.
#[test]
fn the_debug_actions_are_named_by_the_published_anchors() {
    use tessera_ui::preferences::pages::about::{
        Action, DEBUG_COPY, DEBUG_REFRESH, DEBUG_RESET_LAYOUTS, anchor_of,
    };
    assert_eq!(anchor_of(Action::Refresh), Some(DEBUG_REFRESH));
    assert_eq!(anchor_of(Action::ResetLayouts), Some(DEBUG_RESET_LAYOUTS));
    assert_eq!(anchor_of(Action::CopyReport), Some(DEBUG_COPY));
    assert_eq!(anchor_of(Action::Install), None);
}
