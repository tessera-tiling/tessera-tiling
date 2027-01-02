// SPDX-License-Identifier: GPL-3.0-or-later
use crate::wiring::frame_conciliation::trace::RelayoutCause;
use crate::wiring::session_helpers::{IsolatedFactory, Script, scripted_session};
use crate::wiring::{Clock, Input};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tessera_backend::{
    BackendError, BackendEvent, BackendFactory, BackendTick, SessionDriver, Snapshot, WindowInfo,
};
use tessera_core::Effect;
use tessera_core::WorkspaceId;
use tessera_core::geometry::Rect;
use tessera_core::layout::WindowId;

static SCRIPT: Script = Script::new();
static CACHED_TICKS: AtomicUsize = AtomicUsize::new(0);
static FRESH_TICKS: AtomicUsize = AtomicUsize::new(0);

/// The isolated backend, counting which tick the session asks for.
struct CountingFactory;

impl BackendFactory for CountingFactory {
    fn id(&self) -> tessera_backend::BackendSlug {
        IsolatedFactory(None).id()
    }

    fn probe(&self) -> tessera_backend::registry::Probe {
        IsolatedFactory(None).probe()
    }

    fn open(
        &self,
        probe: &tessera_backend::registry::Probe,
    ) -> Result<Box<dyn SessionDriver>, BackendError> {
        Ok(Box::new(CountingDriver(
            IsolatedFactory(Some(&SCRIPT)).open(probe)?,
        )))
    }
}

struct CountingDriver(Box<dyn SessionDriver>);

impl SessionDriver for CountingDriver {
    fn session_operations(&self) -> tessera_backend::OperationSet {
        self.0.session_operations()
    }

    fn snapshot(&self) -> Result<Snapshot, BackendError> {
        self.0.snapshot()
    }

    fn events(&self) -> Result<Vec<BackendEvent>, BackendError> {
        self.0.events()
    }

    fn tick(&self) -> Result<BackendTick, BackendError> {
        CACHED_TICKS.fetch_add(1, Ordering::SeqCst);
        self.0.tick()
    }

    fn tick_fresh(&self) -> Result<BackendTick, BackendError> {
        FRESH_TICKS.fetch_add(1, Ordering::SeqCst);
        self.0.tick()
    }

    fn screen_space(&self) -> tessera_backend::ScreenSpace {
        self.0.screen_space()
    }

    fn wrapped(&self) -> Option<&dyn SessionDriver> {
        Some(&*self.0)
    }
}

#[derive(Clone)]
struct TestClock(Arc<Mutex<Instant>>);

impl Clock for TestClock {
    fn now(&self) -> Instant {
        *self.0.lock().unwrap()
    }

    fn pause(&self, by: Duration) {
        *self.0.lock().unwrap() += by;
    }
}

/// Moves two nanoseconds on every reading, so two readings straddle a deadline.
struct SteppingClock(Arc<Mutex<Instant>>);

impl Clock for SteppingClock {
    fn now(&self) -> Instant {
        let mut next = self.0.lock().unwrap();
        let now = *next;
        *next += Duration::from_nanos(2);
        now
    }

    fn pause(&self, _: Duration) {}
}

#[test]
fn a_due_conciliator_deadline_asks_the_backend_for_a_fresh_tick() {
    let frame = Rect::new(0, 0, 500, 700).unwrap();
    *SCRIPT.windows.lock().unwrap() = vec![WindowInfo {
        window: WindowId::new(1),
        frame,
        client: frame,
        extents: Some(tessera_backend::FrameExtents::default()),
        state: tessera_backend_test_support::ordinary(),
        membership: WorkspaceId::new(0).into(),
        output: None,
    }];
    static FACTORY: CountingFactory = CountingFactory;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tessera.yml");
    std::fs::write(&path, "layouts: [tall]\n").unwrap();
    let mut session = scripted_session(path, &FACTORY);
    let now = Arc::new(Mutex::new(Instant::now()));
    session.set_clock(Box::new(TestClock(Arc::clone(&now))));
    session.observe_backend().unwrap();
    let deadline = session
        .frames
        .conciliator
        .next_deadline()
        .expect("the startup order awaits its confirmation");

    let (cached, fresh) = (
        CACHED_TICKS.load(Ordering::SeqCst),
        FRESH_TICKS.load(Ordering::SeqCst),
    );
    session.handle(Input::Tick).result.unwrap();
    assert_eq!(
        FRESH_TICKS.load(Ordering::SeqCst),
        fresh,
        "deadline not due"
    );
    assert_eq!(CACHED_TICKS.load(Ordering::SeqCst), cached + 1);

    *now.lock().unwrap() = deadline;
    session.handle(Input::Tick).result.unwrap();
    assert_eq!(
        FRESH_TICKS.load(Ordering::SeqCst),
        fresh + 1,
        "deadline due"
    );

    // The deadline falls between two readings: a drain that read the clock twice would
    // choose a cached tick at the first and judge the flush due at the second.
    let deadline = session
        .frames
        .conciliator
        .next_deadline()
        .expect("an order still awaits its confirmation");
    session.set_clock(Box::new(SteppingClock(Arc::new(Mutex::new(
        deadline - Duration::from_nanos(1),
    )))));
    let cached = CACHED_TICKS.load(Ordering::SeqCst);
    session.handle(Input::Tick).result.unwrap();
    assert_eq!(CACHED_TICKS.load(Ordering::SeqCst), cached + 1);
    // The tick was chosen before the deadline, so the flush must not judge the order
    // due against the inventory that came from before the tick.
    let decision = session.frames.reconciliation();
    assert!(
        decision.divergences.is_empty(),
        "{:?}",
        decision.divergences
    );
    assert!(
        decision.corrections.is_empty(),
        "{:?}",
        decision.corrections
    );
}

#[test]
fn resync_in_tile_after_tick_reports_dropped_effects_and_keeps_the_debt() {
    static FACTORY: IsolatedFactory = IsolatedFactory(None);
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tessera.yml");
    std::fs::write(&path, "layouts: [tall]\n").unwrap();
    let mut session = scripted_session(path, &FACTORY);
    session.state.validity.invalidate();
    session.effects.push(Effect::MinimizeWindow {
        window: WindowId::new(1),
    });

    session
        .tile_after_tick(Some(RelayoutCause::WindowTopology), true, Instant::now())
        .unwrap();

    assert!(session.effects.is_empty());
    assert_eq!(session.feedback.len(), 1, "the dropped command is reported");
    assert_eq!(
        session.frames.take_owed(),
        Some(RelayoutCause::WindowTopology),
        "the relayout stays owed"
    );
}

#[test]
fn a_failed_resync_flush_keeps_the_relayout_owed() {
    static FACTORY: IsolatedFactory = IsolatedFactory(None);
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tessera.yml");
    std::fs::write(&path, "layouts: [tall]\n").unwrap();
    let mut session = scripted_session(path, &FACTORY);
    // An effect aimed at an output that does not exist fails the flush.
    session.effects.push(Effect::MoveWindowToOutput {
        window: WindowId::new(1),
        output: tessera_core::OutputId::new(u32::MAX),
        operation: tessera_core::observed::MoveOperation::new(
            tessera_core::observed::MoveOrigin::User,
        ),
    });

    let paid = session.tile_after_tick(Some(RelayoutCause::WindowTopology), true, Instant::now());

    assert!(paid.is_err(), "the flush must fail");
    assert_eq!(
        session.frames.take_owed(),
        Some(RelayoutCause::WindowTopology),
        "the relayout stays owed"
    );
}
