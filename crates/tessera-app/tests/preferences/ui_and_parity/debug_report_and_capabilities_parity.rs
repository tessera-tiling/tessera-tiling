// SPDX-License-Identifier: GPL-3.0-or-later
//! The Debug section's model and copyable report, and the `--debug-info`
//! dump, in `en` and `pt-BR`.
//!
//! Capability facet statuses, the UI provider choice and its fallback reason,
//! observation failures and workspace warnings each reach the report; the
//! prose around them speaks the session language while the codes and facet
//! identifiers stay the same for every maintainer. Copy and Refresh are the
//! two actions of the section: Copy formats `debug_summary` of the model, and
//! Refresh rebuilds that model from the session (`preferences_model`).
//!
//! Needs no display itself; run it like the other parity proofs:
//! the `x11` live session runs `cargo test -p tessera-app --test debug_report_and_capabilities_parity -- --test-threads=1`.

#[allow(unused_imports)]
use crate::ui_and_parity::common;
use common::*;

use tessera_app::cli::debug_cli::{ConfigStatus, DebugInfoReport, UiRefusal, render_debug_info};
use tessera_app::wiring::preferences_model;
use tessera_backend::facets::WindowMetadata;
use tessera_backend::{
    Availability, BackendEvent, BackendOperation, CapabilityReport, DegradedReason,
    EnvironmentDebugInfo, OperationSet, WindowId,
};
use tessera_config::AppConfig;
use tessera_core::{ArrangementMode, TilingScope};
use tessera_i18n::Localizer;
use tessera_ui::preferences::{
    DebugRuntimeFacts, DiagnosticRow, diagnostic_snapshot_state, diagnostic_text,
};
use tessera_ui::{
    PreferencesModel, SnapshotState, UiChoice, UiFallback, UiProviderId, UiUnavailableReason,
    debug_summary,
};

const LOCALES: [&str; 2] = ["en", "pt-BR"];

/// A saved layout and a window assignment that name workspace 99, which the
/// fake desktop does not have.
fn config_with_workspace_warnings() -> String {
    format!(
        "{CONFIG}per-workspace-layouts: true\ntessera-workspace-layouts:\n  \"99\": wide\nworkspace-assignments:\n  - id: Example\n    workspace: 99\n"
    )
}

/// A session that has already seen both workspace warnings (a window of class
/// `Example` assigned to workspace 99 appeared) and whose next inventory read
/// fails when `fail_snapshot` is set.
fn session_with_warnings() -> Fixture {
    let mut fx = fixture(&config_with_workspace_warnings());
    fx.shared.metadata.lock().unwrap().insert(
        WindowId::new(4),
        WindowMetadata {
            title: "x".into(),
            pid: None,
            own_process: tessera_core::observed::Observed::Known(false),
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

    fx
}

fn set_snapshot_failing(fx: &mut Fixture, failing: bool) {
    *fx.shared.faults.fail_snapshot.lock().unwrap() = failing;
    fx.tick();
}

/// What the Copy button puts on the clipboard: the report of the model the
/// last Refresh built.
fn copied(fx: &Fixture) -> String {
    debug_summary(
        &preferences_model(&fx.session),
        fx.session.localizer(),
        &DebugRuntimeFacts::default(),
    )
}

fn rows(fx: &Fixture) -> Vec<DiagnosticRow> {
    let summary = preferences_model(&fx.session)
        .debug
        .diagnostic_summary
        .expect("the session reports a diagnostic summary");
    [
        summary.observation_failures,
        summary.workspace_layout_warnings,
        summary.workspace_assignment_diagnostics,
    ]
    .concat()
}

#[test]
fn the_report_carries_failures_and_workspace_warnings_in_both_locales() {
    let mut sentences = Vec::new();
    for locale in LOCALES {
        let mut fx = session_with_warnings();
        set_snapshot_failing(&mut fx, true);
        fx.handle(Input::Language(locale.into())).unwrap();

        let model = preferences_model(&fx.session);
        let summary = model.debug.diagnostic_summary.as_ref().unwrap();
        assert!(!summary.observation_failures.is_empty(), "{locale}");
        assert!(!summary.workspace_layout_warnings.is_empty(), "{locale}");
        assert!(
            !summary.workspace_assignment_diagnostics.is_empty(),
            "{locale}"
        );

        let report = copied(&fx);
        assert!(report.contains(&format!("- locale: {locale}")), "{report}");
        for code in [
            "observation-failures=observation-stage-snapshot:detail=",
            "workspace-layout-warnings=workspace-index-out-of-range:index=99",
            "workspace-assignment-diagnostics=workspace-assignment-out-of-range:window=0x00000004:index=99",
            "config-warnings=-",
        ] {
            assert!(report.contains(code), "{locale}: {code} in\n{report}");
        }
        assert!(!report.contains("ui-"), "{locale}: key leaked:\n{report}");

        let localizer = Localizer::with_locale(locale);
        sentences.push(
            rows(&fx)
                .iter()
                .map(|row| {
                    let text = diagnostic_text(row, &localizer);
                    assert!(!text.contains(row.message_id.as_str()), "{locale}: {text}");
                    assert!(!text.contains('{'), "{locale}: {text}");
                    text
                })
                .collect::<Vec<_>>(),
        );
    }
    assert_eq!(sentences[0].len(), sentences[1].len());
}

/// An empty set with `Native` for window focus, `Degraded` for window
/// move, and everything else unavailable.
/// minimize, and everything else unavailable.
fn mixed_capabilities() -> CapabilityReport {
    let operations = OperationSet::empty()
        .with(BackendOperation::WindowFocusRequest)
        .with(BackendOperation::WindowMove);
    CapabilityReport::from_operations_with_degradation(
        operations,
        &[(
            BackendOperation::WindowMove,
            DegradedReason::InputControlPermissionMissing,
        )],
    )
}

fn dump(
    locale: &str,
    capabilities: CapabilityReport,
    ui: Result<UiChoice, UiRefusal>,
) -> DebugInfoReport {
    DebugInfoReport {
        version: "9.9.9".to_owned(),
        locale: locale.to_owned(),
        desktop: None,
        session_type: None,
        display: None,
        host: vec![],
        config_path: None,
        config_status: ConfigStatus::Missing,
        scope: TilingScope::AllOutputs,
        arrangement: ArrangementMode::Shared,
        environment: EnvironmentDebugInfo {
            window_manager: None,
            current_desktop: None,
            desktop_count: 0,
            desktop_names: vec![],
            details: Vec::new(),
            active_window: None,
            monitors: vec![],
        },
        capabilities,
        reports_mouse_resize: false,
        backend_experimental: false,
        windows: vec![],
        apps: None,
        inspection_failures: vec![],
        ui,
        ui_plugins: vec![],
        hidden_controls: Default::default(),
    }
}

fn line<'a>(text: &'a str, prefix: &str) -> &'a str {
    text.lines()
        .find(|line| line.starts_with(prefix))
        .unwrap_or_else(|| panic!("no {prefix:?} line in:\n{text}"))
}

/// The dump's literal spelling of a status; a degradation's phrase is asserted separately.
fn dump_status(availability: &Availability) -> &'static str {
    match availability {
        Availability::Native => "native",
        Availability::Degraded(_) => "degraded",
        Availability::Unavailable => "unavailable",
    }
}

#[test]
fn the_dump_reports_facet_statuses_and_the_provider_fallback_in_both_locales() {
    let fallback = || {
        Ok(UiChoice {
            id: UiProviderId::GTK,
            fallback: Some(UiFallback {
                forced: Some("adwaita".to_owned()),
                reasons: vec![(
                    UiProviderId::ADWAITA,
                    UiUnavailableReason::Provider {
                        provider: UiProviderId::ADWAITA,
                        reason_id: tessera_i18n::ids::ERROR_UI_PROVIDER_ADWAITA_CANNOT_LOAD,
                        args: vec![
                            ("path", "libadwaita-1.so.0".to_owned()),
                            ("error", "no such file".to_owned()),
                        ],
                    },
                )],
                ..Default::default()
            }),
        })
    };
    let capabilities = mixed_capabilities();
    let mut facet_lines = Vec::new();
    for locale in LOCALES {
        let text = render_debug_info(&dump(locale, capabilities.clone(), fallback()), false);

        // Every facet reports its own status, as stable identifiers.
        let facets = line(&text, "capabilities: ");
        for operation in BackendOperation::ALL {
            let availability = capabilities.availability(operation);
            if availability.degraded_reason().is_some() {
                continue;
            }
            let status = format!("{operation}={}", dump_status(availability));
            assert!(facets.contains(&status), "{locale}: {status} in {facets}");
        }
        let degraded = format!(
            "window_move=degraded ({})",
            tessera_i18n::Localizer::with_locale(locale)
                .text("error-app-degraded-accessibility-permission")
        );
        assert!(facets.contains(&degraded), "{facets}");
        let unavailable = line(&text, "unavailable-operations: ");
        assert!(!unavailable.contains("window-move"), "{unavailable}");
        facet_lines.push(unavailable.to_owned());

        assert!(text.contains("ui-provider: gtk"), "{text}");
        let fallback_line = line(&text, "ui-provider-fallback: ");
        assert!(
            fallback_line.contains("TESSERA_UI=adwaita"),
            "{fallback_line}"
        );
        let reason = format!(
            "adwaita: {}",
            Localizer::with_locale(locale).text_with_pairs(
                "error-ui-provider-adwaita-cannot-load",
                &[
                    ("path", "libadwaita-1.so.0".to_owned()),
                    ("error", "no such file".to_owned()),
                ],
            )
        );
        assert!(fallback_line.contains(&reason), "{fallback_line}");
        assert!(!fallback_line.contains("cli-debug-info"), "{fallback_line}");

        let refusal = UiRefusal("no display".to_owned());
        let report = dump(locale, capabilities.clone(), Err(refusal.clone()));
        assert_eq!(report.ui.as_ref().unwrap_err(), &refusal);
        let none = render_debug_info(&report, false);
        let none_line = line(&none, "ui-provider: ");
        assert!(none_line.contains(refusal.as_str()), "{none_line}");
        assert!(!none_line.contains("cli-debug-info"), "{none_line}");
    }
    // The facet identifiers and statuses are not translated.
    assert_eq!(facet_lines[0], facet_lines[1]);
}

#[test]
fn the_debug_tab_shows_the_same_ui_provider_lines_as_debug_info() {
    let choice = || UiChoice {
        id: UiProviderId::GTK,
        fallback: Some(UiFallback {
            forced: Some("adwaita".to_owned()),
            reasons: vec![(
                UiProviderId::ADWAITA,
                UiUnavailableReason::Provider {
                    provider: UiProviderId::ADWAITA,
                    reason_id: tessera_i18n::ids::ERROR_UI_PROVIDER_ADWAITA_CANNOT_LOAD,
                    args: vec![
                        ("path", "libadwaita-1.so.0".to_owned()),
                        ("error", "no such file".to_owned()),
                    ],
                },
            )],
            ..Default::default()
        }),
    };
    let cli = render_debug_info(&dump("en", mixed_capabilities(), Ok(choice())), false);
    let mut fx = fixture(CONFIG);
    fx.session.bind_ui(tessera_app::wiring::UiBinding {
        choice: Some(choice()),
        ..tessera_app::wiring::UiBinding::new(tessera_ui::Design::Gnome)
    });
    let model = preferences_model(&fx.session);
    // Like debug.rs: the tab's runtime facts come from the model's provider.
    let runtime = DebugRuntimeFacts::default().with_ui_choice(model.debug.ui_provider.as_ref());
    let tab = debug_summary(&model, fx.session.localizer(), &runtime);
    // The tab is a Markdown list (`- ` bullets); the CLI dump is plain text.
    let bare = |tab_line: &str| tab_line.strip_prefix("- ").unwrap().to_owned();
    assert_eq!(
        bare(line(&tab, "- ui-provider: ")),
        line(&cli, "ui-provider: ")
    );
    // The tab carries ids and the override only (load errors are paths), so
    // its fallback line must be a token-for-token subset of the CLI's.
    let tab_fallback = bare(line(&tab, "- ui-provider-fallback: "));
    assert_eq!(
        tab_fallback,
        "ui-provider-fallback: TESSERA_UI=adwaita; adwaita"
    );
    let cli_fallback = line(&cli, "ui-provider-fallback: ");
    for token in ["TESSERA_UI=adwaita", "adwaita: "] {
        assert!(cli_fallback.contains(token), "{cli_fallback}");
    }
}

#[test]
fn the_session_capability_report_reaches_the_dump_unchanged() {
    let capabilities = CapabilityReport::from_operations(OperationSet::tiling_required());
    let text = render_debug_info(
        &dump("pt-BR", capabilities.clone(), Err(UiRefusal(String::new()))),
        false,
    );
    let facets = line(&text, "capabilities: ");
    for operation in BackendOperation::ALL {
        let status = format!(
            "{operation}={}",
            dump_status(capabilities.availability(operation))
        );
        assert!(facets.contains(&status), "{status} in {facets}");
    }
    let json: serde_json::Value = serde_json::from_str(&render_debug_info(
        &dump("pt-BR", capabilities.clone(), Err(UiRefusal(String::new()))),
        true,
    ))
    .unwrap();
    for operation in BackendOperation::ALL {
        assert_eq!(
            json["capabilities"][operation.to_string()],
            dump_status(capabilities.availability(operation)),
            "{operation}"
        );
    }
}

#[test]
fn the_report_names_the_backend_and_its_capabilities_like_debug_info() {
    let fx = fixture(CONFIG);
    let report = copied(&fx);
    let backend = fx.session.backend();
    assert_eq!(
        line(&report, "- backend: "),
        format!("- backend: {}", backend.id().as_str())
    );
    // The tab spells each operation's availability as a closed code; the CLI line spells the
    // same operations and the same stable codes (a degradation's prose aside).
    let tab = line(&report, "- capabilities: ");
    let cli = render_debug_info(
        &dump(
            "en",
            backend.capabilities().clone(),
            Err(UiRefusal("none".into())),
        ),
        false,
    );
    let cli = line(&cli, "capabilities: ");
    assert!(tab.contains("mouse_resize=unavailable"), "{tab}");
    assert!(cli.contains("mouse_resize=unavailable"), "{cli}");
    for operation in tessera_backend::BackendOperation::ALL {
        let code = dump_status(backend.capabilities().availability(operation));
        assert!(
            tab.contains(&format!("{operation}={code}")),
            "{operation}={code} in {tab}"
        );
        assert!(cli.contains(&format!("{operation}={code}")), "{cli}");
    }
    assert_eq!(
        report.contains("- backend-status: "),
        backend.support_tier().is_experimental()
    );
}

#[test]
fn copy_and_refresh_replace_the_snapshot_and_keep_what_did_not_change() {
    let mut fx = session_with_warnings();
    let localizer = Localizer::with_locale("en");

    // Before any Refresh the section has no snapshot to copy.
    let empty = PreferencesModel::from_config(&AppConfig::default(), &localizer);
    assert_eq!(
        diagnostic_snapshot_state(empty.debug.diagnostic_summary.as_ref()),
        SnapshotState::Missing
    );
    assert!(
        debug_summary(&empty, &localizer, &DebugRuntimeFacts::default())
            .contains(&localizer.text("ui-debug-no-snapshot"))
    );

    // Refresh collects the session: the snapshot is now there.
    set_snapshot_failing(&mut fx, true);
    let model = preferences_model(&fx.session);
    assert_eq!(
        diagnostic_snapshot_state(model.debug.diagnostic_summary.as_ref()),
        SnapshotState::Collected
    );
    let failing = copied(&fx);
    assert!(failing.contains("observation-stage-snapshot"), "{failing}");

    // Copy and Refresh again without a change: the same report, byte for byte.
    assert_eq!(copied(&fx), failing);
    assert_eq!(preferences_model(&fx.session), model);

    // The failure goes away: Refresh drops it and keeps the workspace warnings.
    set_snapshot_failing(&mut fx, false);
    let healed = copied(&fx);
    assert_ne!(healed, failing);
    assert!(healed.contains("observation-failures=-"), "{healed}");
    assert!(
        healed.contains("workspace-index-out-of-range:index=99"),
        "{healed}"
    );
    assert!(
        healed.contains("workspace-assignment-out-of-range"),
        "{healed}"
    );

    // A language switch relabels the report; the codes stay as they were.
    fx.handle(Input::Language("pt-BR".into())).unwrap();
    let portuguese = copied(&fx);
    assert!(portuguese.contains("- locale: pt-BR"), "{portuguese}");
    assert!(
        portuguese.contains("workspace-index-out-of-range:index=99"),
        "{portuguese}"
    );
}

#[test]
fn the_section_actions_and_state_sentences_are_translated() {
    let english = Localizer::with_locale("en");
    let portuguese = Localizer::with_locale("pt-BR");
    for id in [
        "ui-button-copy-debug-info",
        "ui-debug-refresh",
        "ui-debug-refreshed",
        "ui-debug-copy-confirmed",
        "ui-debug-privacy-warning",
        "ui-debug-snapshot-missing",
        "ui-debug-snapshot-collected",
        "ui-debug-snapshot-failed",
        "ui-debug-no-snapshot",
    ] {
        let (en, pt) = (english.text(id), portuguese.text(id));
        assert!(!en.is_empty() && en != id, "en: {id} -> {en}");
        assert!(!pt.is_empty() && pt != id, "pt-BR: {id} -> {pt}");
    }
}
