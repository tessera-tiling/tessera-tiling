// SPDX-License-Identifier: GPL-3.0-or-later
//! Parity proof for the neutral Margins and Workspaces preference controls
//!
//! Every edit goes through the session's single preferences entry point, the
//! one both UI providers use, and is checked three ways: the running model,
//! the saved file (zero reload diagnostics) and a restart. Every rejection is
//! checked in `en` and `pt-BR`, and the valid edits made around it must
//! survive. The fake backend of `common` keeps the run headless.

#[allow(unused_imports)]
use crate::ui_and_parity::common;
use common::*;

use std::collections::BTreeMap;

use tessera_app::message_ids;
use tessera_app::wiring::preferences_model;
use tessera_backend::{BackendEvent, WindowId};
use tessera_config::load_config;
use tessera_core::WorkspaceId;
use tessera_core::commands::Command;
use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;
use tessera_ui::preferences::{WorkspaceAssignmentRow, diagnostic_text};
use tessera_ui::{Margins, PreferencesChange, uniform_margins};

const LOCALES: [&str; 2] = ["en", "pt-BR"];

fn localizer(locale: &str) -> Localizer {
    let localizer = Localizer::with_locale(locale);
    assert_eq!(localizer.locale(), locale, "the locale must be shipped");
    localizer
}

fn row(id: &str, titles: &[&str], workspace: u32) -> WorkspaceAssignmentRow {
    WorkspaceAssignmentRow {
        enabled: true,
        id: id.to_owned(),
        window_titles: titles.iter().map(|title| (*title).to_owned()).collect(),
        destination: tessera_core::rules::RuleDestination::named(
            tessera_core::model::WorkspaceId::new(workspace),
        ),
    }
}

/// Reloads the saved file, which must raise no diagnostic.
fn reload(fx: &Fixture) -> tessera_config::AppConfig {
    let (config, diagnostics) = load_config(&fx.config).expect("the saved file loads");
    assert!(
        diagnostics.is_empty(),
        "reload diagnostics: {diagnostics:?}"
    );
    config
}

#[test]
fn margin_gap_padding_and_single_window_edits_update_the_model_and_persist() {
    let mut fx = fixture(
        "layouts: [tall]\nwindow-margins: true\nwindow-margin-size: 8\nsmall-window-size: 420\nwindow-minimum-width: 100\nwindow-minimum-height: 100\n",
    );

    // Inner gap, on.
    apply_change(
        &mut fx.session,
        PreferencesChange::SetMargins(uniform_margins(true, 12)),
    )
    .unwrap();
    // Outer padding on the four sides.
    apply_change(&mut fx.session, PreferencesChange::SetPadding(24)).unwrap();
    // Margins on a single window.
    apply_change(
        &mut fx.session,
        PreferencesChange::SetSmartWindowMargins(true),
    )
    .unwrap();

    let model = preferences_model(&fx.session).general;
    assert!(model.window_margins);
    assert_eq!(model.window_margin_size, 12);
    assert_eq!(
        model.screen_padding,
        Margins {
            top: 24,
            right: 24,
            bottom: 24,
            left: 24
        }
    );
    assert!(model.smart_window_margins);

    // Turning the switch off keeps the size the user typed.
    apply_change(&mut fx.session, PreferencesChange::SetWindowMargins(false)).unwrap();
    assert!(!fx.session.config().window_margins);
    assert_eq!(fx.session.config().window_margin_size, 12);

    for config in [reload(&fx), reopen(&fx.config, &fx.shared).config().clone()] {
        assert!(!config.window_margins);
        assert_eq!(config.window_margin_size, 12);
        assert!(config.smart_window_margins);
        assert_eq!(
            [
                config.screen_padding_top,
                config.screen_padding_right,
                config.screen_padding_bottom,
                config.screen_padding_left
            ],
            [24; 4]
        );
        // No other size was reset by the margin edits.
        assert_eq!(config.small_window_size, 420);
        assert_eq!(config.window_minimum_width, 100);
        assert_eq!(config.window_minimum_height, 100);
    }
}

#[test]
fn per_side_margins_the_file_cannot_hold_are_refused_localized_without_losing_edits() {
    let mut fx = fixture("layouts: [tall]\n");
    apply_change(
        &mut fx.session,
        PreferencesChange::SetMargins(uniform_margins(true, 7)),
    )
    .unwrap();
    let config = fx.session.config().clone();
    let state = fx.session.state().clone();
    let file = std::fs::read(&fx.config).unwrap();

    let error = apply_change(
        &mut fx.session,
        PreferencesChange::SetMargins(Margins {
            top: 1,
            right: 2,
            bottom: 3,
            left: 4,
        }),
    )
    .unwrap_err();

    assert_eq!(error.message_id(), message_ids::PREFERENCES_CHANGE);
    assert_eq!(error.detail(), Some("window-margin-size"));
    for locale in LOCALES {
        let localizer = localizer(locale);
        let text = error.render(&localizer);
        assert!(text.starts_with(&localizer.text(message_ids::PREFERENCES_CHANGE)));
        assert!(text.contains("window-margin-size"), "{text}");
    }

    assert_eq!(fx.session.config(), &config, "the valid edit is kept");
    assert_eq!(fx.session.state(), &state);
    assert_eq!(
        std::fs::read(&fx.config).unwrap(),
        file,
        "the file is untouched"
    );
}

#[test]
fn per_workspace_layouts_and_assignments_update_the_model_and_persist() {
    let mut fx = fixture(
        "layouts:\n  - tall\n  - wide\n  - column\nwindow-margins: true\nwindow-margin-size: 8\n",
    );

    for (workspace, layout) in [(1, LayoutId::Wide), (2, LayoutId::Column)] {
        apply_change(
            &mut fx.session,
            PreferencesChange::SetWorkspaceLayout { workspace, layout },
        )
        .unwrap();
    }
    let rows = vec![
        row("Browser", &["Invoice *"], 2),
        row("   ", &[], 1),
        row("Editor", &[], 1),
    ];
    apply_change(
        &mut fx.session,
        PreferencesChange::SetWorkspaceAssignments(rows),
    )
    .unwrap();

    let expected_layouts = BTreeMap::from([(1, LayoutId::Wide), (2, LayoutId::Column)]);
    let expected_rows = vec![row("Browser", &["Invoice *"], 2), row("Editor", &[], 1)];
    let model = preferences_model(&fx.session);
    assert_eq!(
        model
            .workspace_layout_rows
            .iter()
            .filter(|row| row.workspace == 1 || row.workspace == 2)
            .map(|row| (row.workspace, row.layout))
            .collect::<BTreeMap<_, _>>(),
        expected_layouts
    );
    assert_eq!(
        model.workspace_assignment_rows, expected_rows,
        "blank id dropped"
    );

    // Zero diagnostics on reload, and the same state after a restart.
    assert_eq!(reload(&fx).workspace_layouts(), expected_layouts);
    let mut restarted = reopen(&fx.config, &fx.shared);
    assert_eq!(
        preferences_model(&restarted).workspace_assignment_rows,
        expected_rows
    );
    restarted
        .handle(tessera_app::wiring::Input::Command(
            Command::SelectWorkspace(WorkspaceId::new(1)),
        ))
        .result
        .map(drop)
        .unwrap();
    let mut snap = snapshot();
    snap.workspace = snap.workspaces[1];
    *fx.shared.inventory.lock().unwrap() = Some(snap);
    restarted
        .handle(tessera_app::wiring::Input::Tick)
        .result
        .unwrap();
    assert_eq!(restarted.state().effective(None).layout(), LayoutId::Wide);

    // The margins were not touched by the workspace edits.
    assert!(fx.session.config().window_margins);
    assert_eq!(fx.session.config().window_margin_size, 8);
}

#[test]
fn an_invalid_workspace_layout_is_refused_in_en_and_pt_br_keeping_valid_edits() {
    let mut fx = fixture("layouts:\n  - tall\n  - wide\nwindow-margin-size: 8\n");
    apply_change(
        &mut fx.session,
        PreferencesChange::SetWorkspaceLayout {
            workspace: 1,
            layout: LayoutId::Wide,
        },
    )
    .unwrap();
    let config = fx.session.config().clone();
    let state = fx.session.state().clone();
    let file = std::fs::read(&fx.config).unwrap();

    // The fake desktop has three workspaces, so index 99 does not exist.
    let error = apply_change(
        &mut fx.session,
        PreferencesChange::SetWorkspaceLayout {
            workspace: 99,
            layout: LayoutId::Tall,
        },
    )
    .unwrap_err();

    assert_eq!(
        error.message_id(),
        tessera_i18n::ids::ERROR_APP_COMMAND_INVALID_VALUE
    );
    let english = error.render(&localizer("en"));
    for locale in LOCALES {
        let localizer = localizer(locale);
        let text = error.render(&localizer);
        assert!(
            text.starts_with(&localizer.text("error-app-command-invalid-value")),
            "{text}"
        );
        if locale == "pt-BR" {
            assert_ne!(
                text, english,
                "pt-BR must render its own localized sentence"
            );
        }
    }

    assert_eq!(fx.session.config(), &config);
    assert_eq!(fx.session.state(), &state);
    assert_eq!(std::fs::read(&fx.config).unwrap(), file);
    assert_eq!(
        reload(&fx).workspace_layouts(),
        BTreeMap::from([(1, LayoutId::Wide)]),
        "the valid edit survives and workspace 99 is never written"
    );
}

#[test]
fn an_assignment_to_a_missing_workspace_is_reported_localized_and_keeps_valid_rows() {
    let mut fx = fixture("layouts: [tall]\nwindow-margin-size: 8\n");
    let rows = vec![row("Editor", &[], 1), row("Example", &[], 99)];
    apply_change(
        &mut fx.session,
        PreferencesChange::SetWorkspaceAssignments(rows.clone()),
    )
    .unwrap();

    // A window of the assigned class opens: the rule names a workspace the
    // desktop does not have, so the window stays and the Debug tab says why.
    fx.shared.metadata.lock().unwrap().insert(
        WindowId::new(4),
        tessera_backend::facets::WindowMetadata {
            pid: None,
            own_process: tessera_core::observed::Observed::Known(false),
            title: "x".into(),
            instance: "x".into(),
            class: "Example".into(),
            app_names: Vec::new(),
            parent: tessera_core::observed::ParentRelation::KnownNone,
            window_types: vec![],
            accepts_input: None,
            minimum_size: None,
            maximum_size: None,
        },
    );
    let mut inventory = snapshot();
    inventory
        .windows
        .push(window(4, SCREEN_A, rect(0, 0, 300, 300)));
    *fx.shared.inventory.lock().unwrap() = Some(inventory);
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WindowAppeared(WindowId::new(4)));
    fx.tick();

    let warnings = preferences_model(&fx.session)
        .debug
        .diagnostic_summary
        .expect("the session reports a diagnostic summary")
        .workspace_assignment_diagnostics;
    let [warning] = warnings.as_slice() else {
        panic!("one assignment warning expected: {warnings:?}");
    };
    assert_eq!(
        warning.message_id,
        tessera_i18n::ids::UI_DEBUG_WORKSPACE_ASSIGNMENT_OUT_OF_RANGE
    );
    assert!(warning.args.contains(&("index", "99".to_owned())));
    for locale in LOCALES {
        let text = diagnostic_text(warning, &localizer(locale));
        assert!(text.contains("99"), "{locale}: {text}");
        assert!(
            !text.contains("{ $"),
            "{locale}: unresolved placeholder: {text}"
        );
    }

    // The window did not move, and the valid row is still saved.
    assert_eq!(
        fx.session
            .state()
            .window(WindowId::new(4))
            .unwrap()
            .observed
            .membership,
        tessera_core::observed::WindowMembership::One(tessera_core::WorkspaceId::new(0))
    );
    assert_eq!(
        preferences_model(&fx.session).workspace_assignment_rows,
        rows
    );
    assert_eq!(
        preferences_model(&reopen(&fx.config, &fx.shared)).workspace_assignment_rows,
        rows
    );
}
