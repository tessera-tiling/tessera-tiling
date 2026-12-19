// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

#[test]
fn a_failing_work_area_read_is_reported_and_the_output_remains_untiled() {
    let (mut session, _dir) = failing_session(|faults| faults.failing_work_area(connection_lost));

    let at_load = summary(&session);
    assert!(
        failure_detail(
            &at_load.observation_failures,
            tessera_i18n::ids::UI_DEBUG_OBSERVATION_STAGE_WORK_AREA
        )
        .is_some_and(|detail| detail.contains("mock connection lost")),
        "{:?}",
        at_load.observation_failures
    );
    // B-GeomFallback (§3.2 e §3.6 do contrato): sem work_area comprovada, o output fica sem tiling.
    let areas: Vec<Rect> = session.state().work_areas().values().copied().collect();
    assert!(areas.is_empty(), "expected no tiled areas, got {areas:?}");
    assert!(
        session.state().tiled_outputs().is_empty(),
        "output is untiled"
    );
    // Failures are per tick: a later tick reports them again.
    session.handle(Input::Tick).result.unwrap();
    assert!(
        failure_detail(
            &summary(&session).observation_failures,
            tessera_i18n::ids::UI_DEBUG_OBSERVATION_STAGE_WORK_AREA
        )
        .is_some()
    );
}

#[test]
fn a_failing_window_metadata_read_is_reported_with_the_window_not_as_an_inventory_failure() {
    let (mut session, _dir) = failing_session(|faults| faults.failing_metadata(connection_lost));
    session.handle(Input::Tick).result.unwrap();

    let failures = summary(&session).observation_failures;
    assert!(
        failure_detail(
            &failures,
            tessera_i18n::ids::UI_DEBUG_OBSERVATION_STAGE_WINDOW_METADATA
        )
        .is_some_and(|detail| {
            detail.contains("window 1") && detail.contains("mock connection lost")
        }),
        "{failures:?}"
    );
    // The tick read its inventory; only a metadata read failed.
    assert!(session.inventory_failure().is_none());
}

/// The failures a session lists for the window-metadata stage.
fn metadata_stage_failures(session: &App) -> Vec<tessera_ui::preferences::DiagnosticRow> {
    summary(session)
        .observation_failures
        .into_iter()
        .filter(|failure| {
            failure.message_id == tessera_i18n::ids::UI_DEBUG_OBSERVATION_STAGE_WINDOW_METADATA
        })
        .collect()
}

#[test]
fn a_backend_without_window_metadata_is_reported_once_however_many_ticks_pass() {
    // The shared fake answers `Ok(None)` for every window it has no metadata for.
    let mut fx = fixture(CONFIG);
    for _ in 0..5 {
        fx.session.handle(Input::Tick).result.unwrap();
    }

    let failures = metadata_stage_failures(&fx.session);
    assert_eq!(failures.len(), 1, "{failures:?}");
    let detail = failure_detail(
        &failures,
        tessera_i18n::ids::UI_DEBUG_OBSERVATION_STAGE_WINDOW_METADATA,
    )
    .expect("the failure carries its detail");
    assert_eq!(
        detail,
        tessera_i18n::Localizer::with_locale("en")
            .text("error-observation-window-metadata-unsupported")
    );
}

#[test]
fn a_backend_with_window_metadata_reports_nothing() {
    let mut fx = fixture(CONFIG);
    // Window 3 has no metadata: one window without a cache entry is not a report.
    for id in 1..=2 {
        fx.shared.metadata.lock().unwrap().insert(
            WindowId::new(id),
            tessera_backend::facets::WindowMetadata {
                class: "Example".into(),
                ..Default::default()
            },
        );
    }
    for _ in 0..3 {
        fx.session.handle(Input::Tick).result.unwrap();
    }

    let failures = metadata_stage_failures(&fx.session);
    assert!(failures.is_empty(), "{failures:?}");
}

/// The operation labels a session lists as missing, in report order.
fn missing_operation_names(summary: &tessera_ui::preferences::DiagnosticSummary) -> Vec<String> {
    summary
        .missing_operations
        .iter()
        .map(|row| {
            row.args
                .iter()
                .find_map(|(name, value)| (*name == "operation").then(|| value.clone()))
                .expect("operation arg")
        })
        .collect()
}

#[test]
fn an_absent_optional_facet_is_not_an_observation_failure() {
    // `FailingFactory` reports tiling-required outputs absent. Selection
    // degrades to diagnostic mode; the absence is a capability fact, not a read failure.
    let (session, _dir) = failing_session(FailingFactory::without_outputs);

    let failures = failures_except_metadata_stage(&session);
    assert!(failures.is_empty(), "{failures:?}");

    // Tiling is off and the missing operations are listed by their
    // operation labels, so nothing reports the session as able to tile.
    assert!(!session.state().policy.tiling_enabled);
    let summary = summary(&session);
    let missing = missing_operation_names(&summary);
    let localizer = tessera_i18n::Localizer::with_locale("en");
    assert_eq!(
        missing,
        [
            localizer.text("ui-operation-output-enumerate"),
            localizer.text("ui-operation-output-geometry-read"),
            localizer.text("ui-operation-output-observe"),
        ]
    );
}

#[test]
fn missing_window_move_and_resize_open_diagnostic_mode() {
    let (session, _dir) = failing_session(FailingFactory::without_window_move_resize);

    let localizer = tessera_i18n::Localizer::with_locale("en");
    let missing = missing_operation_names(&summary(&session));
    assert_eq!(
        missing,
        [
            localizer.text("ui-operation-window-move"),
            localizer.text("ui-operation-window-resize"),
        ]
    );
}

#[test]
fn an_empty_inventory_is_not_a_backend_without_window_metadata() {
    let mut fx = fixture(CONFIG);
    let mut inventory = snapshot();
    inventory.windows.clear();
    *fx.shared.inventory.lock().unwrap() = Some(inventory);
    fx.session.handle(Input::Tick).result.unwrap();

    assert!(fx.session.state().windows.is_empty());
    let failures = metadata_stage_failures(&fx.session);
    assert!(failures.is_empty(), "{failures:?}");
}

#[test]
fn a_single_workspace_desktop_has_a_workspace_count_of_one() {
    let mut fx = fixture(CONFIG);
    let mut inventory = snapshot();
    inventory.workspaces = vec![tessera_core::WorkspaceId::new(0)];
    inventory.workspace_names = vec!["1".into()];
    *fx.shared.inventory.lock().unwrap() = Some(inventory);
    fx.session.handle(Input::Tick).result.unwrap();
    assert_eq!(fx.session.state().workspace_count(), Some(1));
}
