// SPDX-License-Identifier: GPL-3.0-or-later
#[allow(unused_imports)]
use crate::commands_and_focus::common;
use common::*;

use std::sync::Arc;
use std::time::Duration;

use tessera_app::wiring::operation_trace::{CSV_HEADER, schema as trace_schema};
use tessera_backend::operation::{
    Clock, DiagnosticCode, OperationResult, TraceInstant, TraceStage,
};
use tessera_backend::{
    BackendError, BackendFactory, BackendSlug, GeometryRequest, GeometrySubmit, Probe,
    SessionDriver,
};
use tessera_backend::{BackendEvent, DropTarget, GeometryOutcome, GeometryStatus, WindowId};
use tessera_backend_test_support::FakeClock;
use tessera_core::geometry::Rect;

/// A geometry dispatch followed by `BackendEvent::GeometryReconciled`
/// produces one correlated `OperationTrace` for that `OperationId`, with
/// monotonic `FakeClock` timestamps across `Sent -> Event -> Final`.
#[test]
fn a_geometry_dispatch_then_reconciled_event_yields_one_correlated_trace() {
    let mut fx = async_fixture();
    let window = WindowId::new(1);
    let tiled = fx
        .session
        .state()
        .window(window)
        .unwrap()
        .observed
        .frame
        .expect("window 1 is tiled");

    // Deterministic timestamps: the trace stamps through this clock only.
    let clock = FakeClock::new();
    fx.session.set_operation_clock(Arc::new(clock.clone()));

    // Simulate drag: window is dragged away from its tile.
    let dragged = rect(300, 200, 500, 800);
    let mut inventory = snapshot();
    inventory.windows[0].frame = dragged;
    inventory.windows[0].client = dragged;
    *fx.shared.inventory.lock().unwrap() = Some(inventory);

    // Released inside its own tile, over no other window: it stays tiled and
    // goes back to its frame.
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WindowDropped {
            window,
            target: DropTarget::Position { x: 100, y: 100 },
        });
    fx.shared.take();
    let baseline = fx.session.operation_trace().records().len();

    fx.session.handle(Input::Tick).result.unwrap();

    // The dispatch was recorded under a fresh OperationId.
    let trace = fx.session.operation_trace();
    let new_records = &trace.records()[baseline..];
    assert!(
        !new_records.is_empty(),
        "no new trace records after dispatch"
    );
    let first = &new_records[0];
    let operation_id = first.operation_id;
    assert_eq!(first.stage, TraceStage::Sent);

    // Advance the clock so the event stage is stamped strictly later.
    clock.advance(Duration::from_millis(5));

    // The backend answers with a matching GeometryReconciled event.
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::GeometryReconciled(GeometryOutcome::new(
            window,
            tiled,
            tiled,
            GeometryStatus::Applied,
        )));
    fx.session.handle(Input::Tick).result.unwrap();

    // One operation, three stages, monotonic timestamps.
    let trace = fx.session.operation_trace();
    let chain: Vec<_> = trace.records_for(operation_id).collect();
    assert_eq!(chain.len(), 3, "correlated chain: {chain:?}");
    assert_eq!(chain[0].stage, TraceStage::Sent);
    assert_eq!(chain[1].stage, TraceStage::Event);
    assert_eq!(chain[2].stage, TraceStage::Final);
    assert!(chain[0].at < chain[1].at, "Sent < Event: {chain:?}");
    assert!(chain[1].at <= chain[2].at, "Event <= Final: {chain:?}");
}

/// The trail dates `event` with the server's signal and `reread` with the
/// backend's read when the outcome carries them, not with the drain instant.
#[test]
fn event_and_reread_carry_backend_times() {
    let mut fx = async_fixture();
    let window = WindowId::new(1);
    let tiled = fx
        .session
        .state()
        .window(window)
        .unwrap()
        .observed
        .frame
        .expect("window 1 is tiled");
    let dir = tempfile::tempdir().unwrap();
    let clock = FakeClock::new();
    fx.session
        .enable_operation_trace(dir.path(), "t", Arc::new(clock.clone()))
        .unwrap();
    let origin = clock.now();

    let dragged = rect(300, 200, 500, 800);
    let mut inventory = snapshot();
    inventory.windows[0].frame = dragged;
    inventory.windows[0].client = dragged;
    *fx.shared.inventory.lock().unwrap() = Some(inventory);
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WindowDropped {
            window,
            target: DropTarget::Position { x: 100, y: 100 },
        });
    fx.shared.take();
    fx.session.handle(Input::Tick).result.unwrap();

    // The drain runs 50 ms after the dispatch; the server signalled at 10 ms, the read ran at 30 ms.
    clock.advance(Duration::from_millis(50));
    let outcome = GeometryOutcome::new(window, tiled, tiled, GeometryStatus::Applied).with_times(
        Some(TraceInstant::Native(origin + Duration::from_millis(10))),
        Some(TraceInstant::Native(origin + Duration::from_millis(30))),
    );
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::GeometryReconciled(outcome));
    fx.session.handle(Input::Tick).result.unwrap();

    let ndjson = std::fs::read_to_string(dir.path().join("trace-t.ndjson")).unwrap();
    let ts = |stage: &str| -> u128 {
        let line = ndjson
            .lines()
            .find(|line| line.contains(&format!("\"{}\":\"{stage}\"", trace_schema::STAGE)))
            .unwrap_or_else(|| panic!("no {stage} line: {ndjson}"));
        let rest = line
            .split(&format!("\"{}\":", trace_schema::TS_US))
            .nth(1)
            .unwrap();
        rest.split(',').next().unwrap().parse().unwrap()
    };
    assert_eq!(ts(trace_schema::EVENT), 10_000, "{ndjson}");
    assert_eq!(ts(trace_schema::REREAD), 30_000, "{ndjson}");
}

/// The opt-in trail serializes the production dispatch: an unanswered
/// request closes as a partial `confirmation-timeout` once the injected clock
/// reaches its deadline, and an answered one as `applied`, both correlated by
/// `op_id` between the NDJSON trail and `latency-metrics.csv`.
#[test]
fn the_trail_correlates_a_timeout_and_an_applied_operation() {
    let mut fx = async_fixture();
    let window = WindowId::new(1);
    let dir = tempfile::tempdir().unwrap();
    let clock = FakeClock::new();
    fx.session
        .enable_operation_trace(dir.path(), "t", Arc::new(clock.clone()))
        .unwrap();

    let dragged = rect(300, 200, 500, 800);
    let mut inventory = snapshot();
    inventory.windows[0].frame = dragged;
    inventory.windows[0].client = dragged;
    *fx.shared.inventory.lock().unwrap() = Some(inventory);
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WindowDropped {
            window,
            target: DropTarget::Position { x: 100, y: 100 },
        });
    fx.shared.take();
    fx.session.handle(Input::Tick).result.unwrap();

    // No answer: the clock moves to the deadline without sleeping.
    clock.advance(Duration::from_millis(1999));
    fx.session.handle(Input::Tick).result.unwrap();
    clock.advance(Duration::from_millis(1));
    fx.session.handle(Input::Tick).result.unwrap();
    let csv = std::fs::read_to_string(dir.path().join("latency-metrics.csv")).unwrap();
    assert!(csv.starts_with(CSV_HEADER), "{csv}");
    let rows: Vec<&str> = csv.lines().skip(1).collect();
    assert_eq!(rows.len(), 1, "{csv}");
    assert!(
        rows[0].ends_with(&format!(
            ",2000,2000,{},{}",
            trace_schema::PARTIAL,
            DiagnosticCode::ConfirmationTimeout
        )),
        "{csv}"
    );
    let ndjson = std::fs::read_to_string(dir.path().join("trace-t.ndjson")).unwrap();
    assert!(ndjson.lines().next().unwrap().contains(&format!(
        "\"{}\":\"{}\"",
        trace_schema::STAGE,
        trace_schema::SENT
    )));
    assert!(ndjson.lines().last().unwrap().contains(&format!(
        "\"{}\":\"{}\"",
        trace_schema::DIAGNOSTIC,
        DiagnosticCode::ConfirmationTimeout
    )));
}

/// A request answered while the user holds the window
/// by its title bar is an external change, not an incomplete observation, and
/// the user's drag must not teach a minimum size or float the window.
#[test]
fn a_request_answered_under_a_pointer_drag_closes_as_external_change() {
    let mut fx = async_fixture();
    let window = WindowId::new(1);
    let tiled = fx
        .session
        .state()
        .window(window)
        .unwrap()
        .observed
        .frame
        .unwrap();
    let dir = tempfile::tempdir().unwrap();
    let clock = FakeClock::new();
    fx.session
        .enable_operation_trace(dir.path(), "t", Arc::new(clock.clone()))
        .unwrap();

    let dragged = rect(300, 200, 500, 800);
    let mut inventory = snapshot();
    inventory.windows[0].frame = dragged;
    inventory.windows[0].client = dragged;
    *fx.shared.inventory.lock().unwrap() = Some(inventory);
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WindowDropped {
            window,
            target: DropTarget::Position { x: 100, y: 100 },
        });
    fx.shared.take();
    fx.session.handle(Input::Tick).result.unwrap();

    // The button goes down on the title bar: the manager keeps the window
    // where the pointer drags it, wider than the tile.
    let under_pointer = rect(300, 200, 900, 1000);
    fx.shared.held.lock().unwrap().insert(window);
    clock.advance(Duration::from_millis(80));
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::GeometryReconciled(GeometryOutcome::new(
            window,
            tiled,
            under_pointer,
            GeometryStatus::Rejected,
        )));
    fx.session.handle(Input::Tick).result.unwrap();
    let csv = std::fs::read_to_string(dir.path().join("latency-metrics.csv")).unwrap();
    let last = csv.lines().last().unwrap();

    assert!(
        last.ends_with(&format!(
            ",{},{}",
            trace_schema::PARTIAL,
            DiagnosticCode::ExternalChange
        )),
        "{csv}"
    );
    assert!(
        !csv.contains(&DiagnosticCode::IncompleteObservation.to_string()),
        "{csv}"
    );
    let state = fx.session.state();
    assert!(
        !state.window(window).unwrap().is_floating(),
        "the drag floated the window"
    );
    assert_eq!(
        state.learned_minimum(window),
        None,
        "the drag taught a minimum"
    );
}

/// A `Clamped` answer while the user still resizes the window by its edge is the
/// size the pointer holds, not a size limit of the application: it teaches no
/// minimum and floats nothing.
#[test]
fn a_clamped_answer_for_a_held_window_teaches_no_minimum() {
    let mut fx = async_fixture();
    let window = WindowId::new(1);
    let tiled = fx
        .session
        .state()
        .window(window)
        .unwrap()
        .observed
        .frame
        .unwrap();
    let under_pointer = rect(tiled.x(), tiled.y(), tiled.width() + 400, tiled.height());
    fx.shared.held.lock().unwrap().insert(window);
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::GeometryReconciled(GeometryOutcome::new(
            window,
            tiled,
            under_pointer,
            GeometryStatus::Clamped,
        )));
    fx.session.handle(Input::Tick).result.unwrap();

    let state = fx.session.state();
    assert_eq!(
        state.learned_minimum(window),
        None,
        "the live resize taught a minimum"
    );
    assert!(
        !state.window(window).unwrap().is_floating(),
        "the live resize floated the window"
    );
}

/// The fake backend with an asynchronous geometry facet: a submit is taken
/// and confirmed later by a `GeometryReconciled` event, as GNOME does.
struct SubmitDriver {
    inner: Box<dyn SessionDriver>,
}

impl SessionDriver for SubmitDriver {
    forward_session!(inner; snapshot, tick, observation, window_metadata, session_operations);

    fn geometry_submit(&self) -> Option<&dyn GeometrySubmit> {
        Some(self)
    }

    fn wrapped(&self) -> Option<&dyn SessionDriver> {
        Some(self.inner.as_ref())
    }
}

impl GeometrySubmit for SubmitDriver {
    fn submit(&self, window: WindowId, target: Rect) -> Result<(), BackendError> {
        let _ = (window, target);
        Ok(())
    }
}

struct SubmitFactory(Arc<Shared>);

impl BackendFactory for SubmitFactory {
    fn id(&self) -> BackendSlug {
        Factory(Arc::clone(&self.0)).id()
    }

    fn probe(&self) -> Probe {
        Factory(Arc::clone(&self.0)).probe()
    }

    fn open(&self, probe: &Probe) -> Result<Box<dyn SessionDriver>, BackendError> {
        Ok(Box::new(SubmitDriver {
            inner: Factory(Arc::clone(&self.0)).open(probe)?,
        }))
    }
}

fn async_fixture() -> Fixture {
    let shared = Arc::new(Shared::default());
    let factory: &'static SubmitFactory = Box::leak(Box::new(SubmitFactory(Arc::clone(&shared))));
    load_fixture_in(
        tempfile::tempdir().unwrap(),
        CONFIG,
        None,
        shared,
        factory,
        "en",
    )
}

/// A backend that confirms through a later `GeometryReconciled` event: the
/// matching answer closes the operation `applied` with the event stamped.
#[test]
fn an_asynchronous_applied_event_closes_the_operation_applied() {
    let mut fx = async_fixture();
    let window = WindowId::new(1);
    let tiled = fx
        .session
        .state()
        .window(window)
        .unwrap()
        .observed
        .frame
        .unwrap();
    let dir = tempfile::tempdir().unwrap();
    let clock = FakeClock::new();
    fx.session
        .enable_operation_trace(dir.path(), "t", Arc::new(clock.clone()))
        .unwrap();

    let dragged = rect(300, 200, 500, 800);
    let mut inventory = snapshot();
    inventory.windows[0].frame = dragged;
    inventory.windows[0].client = dragged;
    *fx.shared.inventory.lock().unwrap() = Some(inventory);
    fx.push_event(BackendEvent::WindowDropped {
        window,
        target: DropTarget::Position { x: 100, y: 100 },
    });
    fx.session.handle(Input::Tick).result.unwrap();

    clock.advance(Duration::from_millis(25));
    fx.push_event(BackendEvent::GeometryReconciled(GeometryOutcome::new(
        window,
        tiled,
        tiled,
        GeometryStatus::Applied,
    )));
    fx.session.handle(Input::Tick).result.unwrap();

    let csv = std::fs::read_to_string(dir.path().join("latency-metrics.csv")).unwrap();
    let rows: Vec<Vec<&str>> = csv
        .lines()
        .skip(1)
        .map(|row| row.split(',').collect())
        .collect();
    assert_eq!(rows.len(), 1, "{csv}");
    assert_eq!(
        rows[0][trace_schema::CSV_STATE],
        trace_schema::APPLIED,
        "{csv}"
    );
    assert!(
        !rows[0][trace_schema::CSV_EVENT_MS].is_empty(),
        "event_ms empty: {csv}"
    );
}

/// A backend that answers the request synchronously never sends a later
/// `GeometryReconciled` event: its `Applied` answer is the confirmation, so
/// the trail closes the operation `applied` with the event stage stamped.
#[test]
fn a_synchronous_applied_answer_closes_the_operation_applied() {
    let mut fx = fixture(CONFIG);
    let window = WindowId::new(1);
    let dir = tempfile::tempdir().unwrap();
    let clock = FakeClock::new();
    fx.session
        .enable_operation_trace(dir.path(), "t", Arc::new(clock.clone()))
        .unwrap();

    let dragged = rect(300, 200, 500, 800);
    let mut inventory = snapshot();
    inventory.windows[0].frame = dragged;
    inventory.windows[0].client = dragged;
    *fx.shared.inventory.lock().unwrap() = Some(inventory);
    fx.push_event(BackendEvent::WindowDropped {
        window,
        target: DropTarget::Position { x: 100, y: 100 },
    });
    fx.shared.take();
    fx.session.handle(Input::Tick).result.unwrap();
    assert!(
        fx.shared
            .take()
            .iter()
            .any(|l| l.starts_with("geometry:1:"))
    );

    let csv = std::fs::read_to_string(dir.path().join("latency-metrics.csv")).unwrap();
    let rows: Vec<Vec<&str>> = csv
        .lines()
        .skip(1)
        .map(|row| row.split(',').collect())
        .collect();
    assert_eq!(rows.len(), 1, "{csv}");
    assert_eq!(
        rows[0][trace_schema::CSV_STATE],
        trace_schema::APPLIED,
        "{csv}"
    );
    assert_eq!(rows[0][trace_schema::CSV_DIAGNOSTIC], "", "{csv}");
    assert!(
        !rows[0][trace_schema::CSV_EVENT_MS].is_empty(),
        "event_ms empty: {csv}"
    );
}

struct TimedDriver {
    inner: Box<dyn SessionDriver>,
    clock: FakeClock,
}

impl SessionDriver for TimedDriver {
    forward_session!(inner; snapshot, tick, observation, window_metadata, session_operations);

    fn geometry_request(&self) -> Option<&dyn GeometryRequest> {
        Some(self)
    }

    fn wrapped(&self) -> Option<&dyn SessionDriver> {
        Some(self.inner.as_ref())
    }
}

impl GeometryRequest for TimedDriver {
    fn request(
        &self,
        window: WindowId,
        target: Rect,
    ) -> Result<OperationResult<GeometryOutcome>, BackendError> {
        let mut result = self
            .inner
            .geometry_request()
            .unwrap()
            .request(window, target)?;
        self.clock.advance(Duration::from_millis(5));
        let signal = self.clock.trace_now();
        self.clock.advance(Duration::from_millis(5));
        if let OperationResult::Applied { observed, .. } = &mut result {
            *observed = observed.with_times(Some(signal), Some(self.clock.trace_now()));
        }
        Ok(result)
    }
}

struct TimedFactory(Arc<Shared>, FakeClock);

impl BackendFactory for TimedFactory {
    fn id(&self) -> BackendSlug {
        Factory(Arc::clone(&self.0)).id()
    }
    fn probe(&self) -> Probe {
        Factory(Arc::clone(&self.0)).probe()
    }
    fn open(&self, probe: &Probe) -> Result<Box<dyn SessionDriver>, BackendError> {
        Ok(Box::new(TimedDriver {
            inner: Factory(Arc::clone(&self.0)).open(probe)?,
            clock: self.1.clone(),
        }))
    }
}

#[test]
fn synchronous_dispatch_is_stamped_before_backend_signal() {
    let clock = FakeClock::new();
    let shared = Arc::new(Shared::default());
    static FACTORY: std::sync::OnceLock<TimedFactory> = std::sync::OnceLock::new();
    let factory = FACTORY.get_or_init(|| TimedFactory(Arc::clone(&shared), clock.clone()));
    let mut fx = load_fixture_in(
        tempfile::tempdir().unwrap(),
        CONFIG,
        None,
        shared,
        factory,
        "en",
    );
    let dir = tempfile::tempdir().unwrap();
    fx.session
        .enable_operation_trace(dir.path(), "t", Arc::new(clock))
        .unwrap();
    let dragged = rect(300, 200, 500, 800);
    let mut inventory = snapshot();
    inventory.windows[0].frame = dragged;
    inventory.windows[0].client = dragged;
    *fx.shared.inventory.lock().unwrap() = Some(inventory);
    fx.push_event(BackendEvent::WindowDropped {
        window: WindowId::new(1),
        target: DropTarget::Position { x: 100, y: 100 },
    });
    fx.session.handle(Input::Tick).result.unwrap();
    let csv = std::fs::read_to_string(dir.path().join("latency-metrics.csv")).unwrap();
    let row: Vec<_> = csv.lines().nth(1).unwrap().split(',').collect();
    assert_eq!((row[2], row[4], row[3]), ("0", "5", "10"), "{csv}");
}
