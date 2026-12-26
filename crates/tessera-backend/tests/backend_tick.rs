// SPDX-License-Identifier: GPL-3.0-or-later
use std::sync::atomic::{AtomicUsize, Ordering};

use tessera_backend::{
    BackendError, BackendEvent, ObservationFailure, ObservationStage, SessionDriver, Snapshot,
};
use tessera_core::WorkspaceId;
use tessera_core::geometry::Rect;

struct Driver {
    snapshots: AtomicUsize,
}
impl SessionDriver for Driver {
    fn snapshot(&self) -> Result<Snapshot, BackendError> {
        self.snapshots.fetch_add(1, Ordering::SeqCst);
        Ok(Snapshot {
            screen: Rect::new(0, 0, 800, 600).unwrap(),
            active_window: None,
            windows: vec![],
            workspace: WorkspaceId::new(0),
            workspaces: vec![WorkspaceId::new(0)],
            elsewhere: tessera_core::observed::Observed::Known(Vec::new()),
            workspace_names: vec!["1".into()],
            workspace_keys: Vec::new(),
            outputs: vec![],
        })
    }
    fn events(&self) -> Result<Vec<BackendEvent>, BackendError> {
        Ok(vec![BackendEvent::OutputsChanged])
    }

    fn tick_fresh(&self) -> Result<tessera_backend::BackendTick, BackendError> {
        self.tick()
    }

    fn screen_space(&self) -> tessera_backend::ScreenSpace {
        tessera_backend::ScreenSpace::Root
    }
}

#[test]
fn the_default_tick_reads_the_snapshot_once() {
    let driver = Driver {
        snapshots: AtomicUsize::new(0),
    };
    let tick = driver.tick().unwrap();
    assert_eq!(driver.snapshots.load(Ordering::SeqCst), 1);
    assert_eq!(tick.events, vec![BackendEvent::OutputsChanged]);
    assert!(tick.snapshot.is_some());
    assert!(tick.failures.is_empty());
}

fn inventory_lost() -> BackendError {
    BackendError::protocol(
        tessera_backend::BackendOperation::WindowEnumerate,
        "read failed",
    )
}

struct BrokenInventory;
impl SessionDriver for BrokenInventory {
    fn snapshot(&self) -> Result<Snapshot, BackendError> {
        Err(inventory_lost())
    }
    fn events(&self) -> Result<Vec<BackendEvent>, BackendError> {
        Ok(vec![
            BackendEvent::OutputsChanged,
            BackendEvent::KeyboardLayoutChanged,
        ])
    }

    fn tick_fresh(&self) -> Result<tessera_backend::BackendTick, BackendError> {
        self.tick()
    }

    fn screen_space(&self) -> tessera_backend::ScreenSpace {
        tessera_backend::ScreenSpace::Root
    }
}

#[test]
fn the_default_tick_keeps_events_when_the_snapshot_fails() {
    // The default holds no state, so it cannot keep the drained events for a
    // later tick: it delivers them now, without an inventory, and says why.
    let tick = BrokenInventory
        .tick()
        .expect("drained events are delivered even without an inventory");
    assert_eq!(
        tick.events,
        vec![
            BackendEvent::OutputsChanged,
            BackendEvent::KeyboardLayoutChanged,
        ]
    );
    assert!(tick.snapshot.is_none());
    assert_eq!(
        tick.failures,
        vec![ObservationFailure {
            stage: ObservationStage::Snapshot,
            detail: inventory_lost().to_string(),
        }]
    );
}

#[test]
fn from_read_treats_no_inventory_as_a_wait_and_any_other_error_as_a_failure() {
    use tessera_backend::BackendTick;

    let events = vec![BackendEvent::OutputsChanged];
    let waiting = BackendTick::from_read(events.clone(), Err(BackendError::NoInventory));
    assert_eq!(waiting.events, events);
    assert!(waiting.snapshot.is_none());
    assert!(waiting.failures.is_empty());

    let failed = BackendTick::from_read(events.clone(), Err(inventory_lost()));
    assert_eq!(failed.events, events);
    assert_eq!(
        failed.failures,
        vec![ObservationFailure {
            stage: ObservationStage::Snapshot,
            detail: inventory_lost().to_string(),
        }]
    );
}

struct ConnectedObserver;
impl tessera_backend::BackendFactory for ConnectedObserver {
    fn id(&self) -> tessera_backend::BackendSlug {
        tessera_backend::BackendSlug::new("observer")
    }
    fn probe(&self) -> tessera_backend::Probe {
        tessera_backend::Probe::unavailable(tessera_backend::UnavailableReason::IntegrationAbsent {
            kind: tessera_backend::IntegrationKind::ShellExtension,
        })
    }
    fn open(&self, _: &tessera_backend::Probe) -> Result<Box<dyn SessionDriver>, BackendError> {
        unreachable!("an absent integration is never opened for operation")
    }
    fn open_inspection(&self) -> Result<Box<dyn SessionDriver>, BackendError> {
        Ok(Box::new(Driver {
            snapshots: AtomicUsize::new(0),
        }))
    }
}

#[test]
fn unreachable_signal_is_raised_again_only_when_the_injected_clock_passes_the_interval() {
    use std::sync::Arc;
    use std::time::Duration;
    use tessera_backend_test_support::FakeClock;

    let clock = FakeClock::new();
    let interval = Duration::from_secs(5);
    let factory: &'static ConnectedObserver = Box::leak(Box::new(ConnectedObserver));
    let session = tessera_backend::BackendRegistry::new()
        .register(factory)
        .select_unreachable_with(interval, Arc::new(clock.clone()))
        .expect("unreachable session");

    session.tick().unwrap();
    assert!(
        session.take_reconnected(),
        "first connection raises the signal"
    );

    clock.advance(interval - Duration::from_millis(1));
    session.tick().unwrap();
    assert!(!session.take_reconnected(), "no signal before the interval");

    clock.advance(Duration::from_millis(1));
    session.tick().unwrap();
    assert!(
        session.take_reconnected(),
        "signal at the interval on the fake clock"
    );
}
