// SPDX-License-Identifier: GPL-3.0-or-later
use common::driver_decorators::{FailingFactory, connection_lost};
use common::*;
use tessera_app_test_support::harness as common;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use tessera_app::wiring::{App, observation_stage_message_id, preferences_model};
use tessera_backend::{
    BackendEvent, GeometryOutcome, GeometryStatus, ShortcutAction, Snapshot, WindowId,
};
use tessera_core::geometry::Rect;

/// The detail of the failure listed with catalog id `id`, if any.
fn failure_detail(
    failures: &[tessera_ui::preferences::DiagnosticRow],
    id: tessera_i18n::Message,
) -> Option<&str> {
    failures
        .iter()
        .find(|failure| failure.message_id == id)
        .and_then(|failure| {
            failure
                .args
                .iter()
                .find_map(|(name, value)| (*name == "detail").then_some(value.as_str()))
        })
}

fn summary(session: &App) -> tessera_ui::preferences::DiagnosticSummary {
    preferences_model(session)
        .debug
        .diagnostic_summary
        .expect("the session reports a diagnostic summary")
}

/// The failures of every stage but the window-metadata one: the shared fake lists no metadata,
/// which the tests of other stages must not trip over.
fn failures_except_metadata_stage(session: &App) -> Vec<tessera_ui::preferences::DiagnosticRow> {
    summary(session)
        .observation_failures
        .into_iter()
        .filter(|failure| {
            failure.message_id
                != observation_stage_message_id(tessera_backend::ObservationStage::WindowMetadata)
        })
        .collect()
}

/// A session over the shared fake backend, decorated as `faults` says.
fn failing_session(
    faults: impl FnOnce(FailingFactory) -> FailingFactory,
) -> (App, tempfile::TempDir) {
    let fixture = failing_fixture(Arc::new(Shared::default()), faults);
    (fixture.session, fixture._dir)
}

/// A session over `shared`, decorated as `faults` says.
fn failing_fixture(
    shared: Arc<Shared>,
    faults: impl FnOnce(FailingFactory) -> FailingFactory,
) -> Fixture {
    let factory: &'static FailingFactory =
        Box::leak(Box::new(faults(FailingFactory::new(Arc::clone(&shared)))));
    load_fixture_in(
        tempfile::tempdir().unwrap(),
        CONFIG,
        None,
        shared,
        factory,
        "en",
    )
}

mod batch;
mod relayout;
mod reporting;
mod summary;
mod work_area_fallback;
