// SPDX-License-Identifier: Elastic-2.0
//! The state of each script on the Layouts page: whether the engine loads it.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tessera_app::wiring::{App, Input, preferences_model};
use tessera_app_test_support::harness::{CONFIG, Fixture, fixture_in, free, pro, settle};
use tessera_pro::custom_layout::LayoutEvaluator;
use tessera_protocol::request::{LayoutOperation, LayoutRequest};
use tessera_protocol::response::LayoutResponse;
use tessera_ui::preferences::CustomLayoutStatus;
use tessera_worker::CustomLayoutError;
use tessera_worker::engine::LayoutEngine;

use super::install_sidecar;

const GOOD: &str =
    "function layout() { return { getFrameAssignments: function() { return {}; } }; }";

/// The answer of the engine. A script that ends gets a minute instead of the limit of the product:
/// a busy machine can hold the test back for longer than that limit.
fn answer(mut request: LayoutRequest) -> LayoutResponse {
    if !request.source.contains("while (true)") {
        request.timeout_ms = 60_000;
    }
    LayoutEngine::new().evaluate(&request)
}

/// The engine of the worker, which records what it ran and how many ran at once.
#[derive(Default)]
struct Engine {
    ran: Mutex<Vec<LayoutOperation>>,
    running: AtomicUsize,
    most_at_once: AtomicUsize,
}

impl LayoutEvaluator for Engine {
    fn evaluate(
        &self,
        request: LayoutRequest,
        _deadline: Duration,
    ) -> Result<LayoutResponse, CustomLayoutError> {
        let running = self.running.fetch_add(1, Ordering::SeqCst) + 1;
        self.most_at_once.fetch_max(running, Ordering::SeqCst);
        self.ran.lock().unwrap().push(request.operation.clone());
        let response = answer(request);
        self.running.fetch_sub(1, Ordering::SeqCst);
        Ok(response)
    }
}

/// The engine behind the pause of the worker client: a script that names `endless` misses its
/// deadline, and after three misses in a row every request is refused.
#[derive(Default)]
struct PausingWorker {
    misses: AtomicUsize,
}

impl LayoutEvaluator for PausingWorker {
    fn evaluate(
        &self,
        request: LayoutRequest,
        deadline: Duration,
    ) -> Result<LayoutResponse, CustomLayoutError> {
        if self.misses.load(Ordering::SeqCst) >= 3 {
            return Err(CustomLayoutError::WorkerFailed("paused".into()));
        }
        if request.source.contains("endless") {
            self.misses.fetch_add(1, Ordering::SeqCst);
            return Err(CustomLayoutError::DeadlineExceeded { deadline });
        }
        self.misses.store(0, Ordering::SeqCst);
        Ok(answer(request))
    }

    fn isolated(&self) -> Option<Arc<dyn LayoutEvaluator>> {
        Some(Arc::new(Self::default()))
    }
}

/// Three scripts without an end, then a good one, all of them checked.
fn a_good_script_after_three_endless_ones() -> (Fixture, Vec<CustomLayoutStatus>) {
    let mut fx = fixture_over(
        &[
            ("a", "endless"),
            ("b", "endless"),
            ("c", "endless"),
            ("good", GOOD),
        ],
        Arc::new(PausingWorker::default()),
    );
    let rows = answered(&mut fx.session);
    (fx, rows)
}

/// A Pro session over `scripts`, each a name and its source, whose engine records.
fn session(scripts: &[(&str, &str)]) -> (Fixture, Arc<Engine>) {
    let engine = Arc::new(Engine::default());
    (fixture_over(scripts, Arc::clone(&engine) as _), engine)
}

fn fixture_over(scripts: &[(&str, &str)], evaluator: Arc<dyn LayoutEvaluator>) -> Fixture {
    tessera_pro::i18n::register();
    let dir = tempfile::tempdir().unwrap();
    let layouts = dir.path().join("layouts");
    std::fs::create_dir(&layouts).unwrap();
    for (name, source) in scripts {
        std::fs::write(layouts.join(format!("{name}.js")), source).unwrap();
    }
    let mut fx = fixture_in(dir, CONFIG, None);
    install_sidecar(&mut fx.session, evaluator, None);
    fx
}

fn statuses(session: &App) -> Vec<CustomLayoutStatus> {
    preferences_model(session)
        .layouts
        .custom_layouts
        .into_iter()
        .map(|row| row.status)
        .collect()
}

/// Ticks until every script has a state.
fn answered(session: &mut App) -> Vec<CustomLayoutStatus> {
    loop {
        let rows = statuses(session);
        if !rows.contains(&CustomLayoutStatus::Unknown) {
            return rows;
        }
        assert!(
            session.wait_for_custom_layout(Duration::from_secs(10)),
            "the engine never answered: {rows:?}"
        );
        session.handle(Input::Tick).result.unwrap();
    }
}

#[test]
fn a_script_with_a_syntax_error_does_not_load_and_says_why() {
    let (mut fx, engine) = session(&[
        ("broken", "function layout() {\n  return {{;\n}"),
        ("good", GOOD),
        ("other", GOOD),
    ]);

    let rows = answered(&mut fx.session);

    let CustomLayoutStatus::Fails(reason) = &rows[0] else {
        panic!("a syntax error shows as loaded: {rows:?}");
    };
    assert!(reason.contains("invalid property name"), "{reason}");
    assert_eq!(
        rows[1..],
        [CustomLayoutStatus::Loads, CustomLayoutStatus::Loads]
    );
    assert_eq!(
        *engine.ran.lock().unwrap(),
        vec![LayoutOperation::Describe; 3]
    );
    assert_eq!(engine.most_at_once.load(Ordering::SeqCst), 1);
}

#[test]
fn a_script_without_an_end_does_not_load_and_the_next_one_still_does() {
    let (mut fx, _) = session(&[("endless", "while (true) {}"), ("good", GOOD)]);

    let rows = answered(&mut fx.session);

    assert!(matches!(rows[0], CustomLayoutStatus::Fails(_)), "{rows:?}");
    assert_eq!(rows[1], CustomLayoutStatus::Loads);
}

#[test]
fn no_script_runs_without_a_license_and_each_runs_once_one_is_there() {
    let (mut fx, _) = session(&[]);
    fx.session.with_feature_access(free());
    let layouts = fx.config.parent().unwrap().join("layouts");
    std::fs::write(layouts.join("good.js"), GOOD).unwrap();
    let engine = Arc::new(Engine::default());
    install_sidecar(&mut fx.session, Arc::clone(&engine) as _, None);
    fx.session.handle(Input::Tick).result.unwrap();

    assert_eq!(statuses(&fx.session), [CustomLayoutStatus::Unknown]);
    assert!(!fx.session.wait_for_custom_layout(Duration::from_millis(50)));
    assert!(engine.ran.lock().unwrap().is_empty());

    fx.session.with_feature_access(pro());
    assert_eq!(answered(&mut fx.session), [CustomLayoutStatus::Loads]);
}

#[test]
fn a_good_script_loads_after_three_endless_ones() {
    let (_fx, rows) = a_good_script_after_three_endless_ones();

    assert!(
        rows[..3]
            .iter()
            .all(|row| matches!(row, CustomLayoutStatus::Fails(_))),
        "{rows:?}"
    );
    assert_eq!(rows[3], CustomLayoutStatus::Loads);
}

#[test]
fn endless_scripts_in_the_folder_do_not_stop_a_layout_in_use() {
    let (mut fx, _) = a_good_script_after_three_endless_ones();

    fx.handle(Input::Action("select-custom-good".into()))
        .unwrap();
    let mut told = settle(&mut fx.session);
    told.extend(fx.take_feedback());

    assert_eq!(told, Vec::<String>::new());
}
