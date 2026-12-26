// SPDX-License-Identifier: GPL-3.0-or-later
//! Contract tests for atomic operation capabilities and binding conflict detection.
//!
//! Every type here is the production one: sessions are selected through
//! `BackendRegistry`, operations come from `BackendOperation`, and shortcut
//! collisions are classified by `BindingOwner`.
//!
//! Validates:
//! 1. Capabilities are atomic per operation rather than monolithic traits.
//! 2. A session lacking `WindowWorkspaceMove` stays eligible for tiling and reports
//!    `UnsupportedOperation` instead of a silent no-op.
//! 3. A backend lacking `WindowMove` is refused as a tiling backend.
//! 4. `BindingOwner::Occupied` supports `owner: Option<String>` and maps to the
//!    conflict detection tier (`none | registration-only | authoritative`).

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use tessera_backend::registry::{BackendFactory, BackendSlug, Probe, SessionDriver};
use tessera_backend::{
    BackendError, BackendEvent, BackendOperation, BackendRegistry, BackendSession, BindingOwner,
    OperationSet, ScreenSpace, UnresolvedReason, WindowFact, WindowFactSet,
};
use tessera_core::WorkspaceId;

use tessera_backend_test_support::assert_eq;
use tessera_backend_test_support::contract::fakes::{
    FacetDriver, PRIMARY, StubFactory, leaked, snapshot,
};

fn select(operations: &[BackendOperation]) -> Result<BackendSession, BackendError> {
    let factory = leaked(StubFactory::available(
        PRIMARY,
        OperationSet::from_slice(operations),
    ));
    BackendRegistry::new()
        .register(factory)
        .select(Some(PRIMARY))
}

fn unsupported_operation_of(result: Result<impl Sized, BackendError>) -> BackendOperation {
    match result {
        Err(BackendError::UnsupportedOperation { operation, .. }) => operation,
        Err(other) => panic!("expected UnsupportedOperation, got {other:?}"),
        Ok(_) => panic!("expected UnsupportedOperation, the facet exists"),
    }
}

#[test]
fn a_session_without_window_workspace_move_reports_unsupported_not_a_no_op() {
    let session = select(&BackendOperation::TILING_REQUIRED)
        .expect("a session without WindowWorkspaceMove stays eligible for tiling");

    assert!(
        !session
            .capabilities()
            .is_available(BackendOperation::WindowWorkspaceMove)
    );
    assert_eq!(
        unsupported_operation_of(session.window_workspace_move()),
        BackendOperation::WindowWorkspaceMove,
        "the omitted operation must name itself, never succeed silently"
    );
    assert!(
        session
            .snapshot()
            .expect("the session still observes")
            .windows
            .iter()
            .all(|window| window.membership == WorkspaceId::new(0).into()),
        "no window may move when the operation is unsupported"
    );
}

#[test]
fn a_backend_without_window_move_is_refused_for_tiling() {
    let operations: Vec<_> = BackendOperation::TILING_REQUIRED
        .into_iter()
        .filter(|operation| *operation != BackendOperation::WindowMove)
        .collect();

    assert_eq!(
        OperationSet::from_slice(&operations).missing_tiling_requirements(),
        vec![BackendOperation::WindowMove],
        "the diagnostic must identify WindowMove as the only missing operation"
    );
    assert_eq!(
        select(&operations).err(),
        Some(BackendError::missing_required_operation(
            PRIMARY,
            BackendOperation::WindowMove,
        ))
    );
}

#[test]
fn a_binding_collision_without_a_known_owner_is_registration_only() {
    let owner = BindingOwner::Occupied { owner: None };

    assert_eq!(owner.conflict_detection().to_string(), "registration-only");
    assert!(
        owner.to_string().contains("unknown owner"),
        "display output should indicate unknown owner: {owner}"
    );
}

#[test]
fn a_binding_collision_with_a_known_owner_is_authoritative() {
    let owner = BindingOwner::Occupied {
        owner: Some("xfce4-terminal".to_string()),
    };

    assert_eq!(owner.conflict_detection().to_string(), "authoritative");
    assert!(
        owner.to_string().contains("xfce4-terminal"),
        "display output should name owner: {owner}"
    );
}

#[test]
fn an_unresolved_binding_has_no_conflict_detection() {
    let unresolved = BindingOwner::Unresolved {
        reason: UnresolvedReason::KeyNotInLayout,
    };

    assert_eq!(unresolved.conflict_detection().to_string(), "none");
}

#[test]
fn a_grabbed_binding_collision_is_registration_only() {
    assert_eq!(
        BindingOwner::Grabbed.conflict_detection().to_string(),
        "registration-only",
        "a passive grab collision is RegistrationOnly"
    );
}

#[test]
fn a_duplicate_binding_collision_is_authoritative() {
    assert_eq!(
        BindingOwner::Duplicate.conflict_detection().to_string(),
        "authoritative",
        "an internal duplicate is Authoritative"
    );
}

#[test]
fn operations_are_atomic_a_session_offers_each_one_independently() {
    let operations: Vec<_> = BackendOperation::TILING_REQUIRED
        .into_iter()
        .chain([BackendOperation::WorkspaceActivate])
        .collect();
    let session = select(&operations).expect("eligible for tiling");
    let capabilities = session.capabilities();

    assert!(session.workspace_activation().is_ok());
    assert!(capabilities.is_available(BackendOperation::WorkspaceActivate));

    for (operation, result) in [
        (
            BackendOperation::WindowWorkspaceMove,
            session.window_workspace_move().err(),
        ),
        (
            BackendOperation::WindowSticky,
            session.window_sticky().err(),
        ),
        (
            BackendOperation::GlobalHotkeyRegister,
            session.hotkey_register().err(),
        ),
    ] {
        assert!(!capabilities.is_available(operation));
        assert!(
            matches!(
                result,
                Some(BackendError::UnsupportedOperation { operation: named, .. }) if named == operation
            ),
            "{operation} must be unsupported on its own"
        );
    }
}

#[test]
fn capabilities_are_the_operations_the_session_facets_serve() {
    let declared: Vec<_> = BackendOperation::TILING_REQUIRED
        .into_iter()
        .chain([BackendOperation::WorkspaceActivate])
        .collect();
    let session = select(&declared).expect("eligible for tiling");
    let served = OperationSet::served_by(&FacetDriver::new(
        OperationSet::from_slice(&declared),
        snapshot(),
    ));

    assert_eq!(session.capabilities().operations(), served);
}

/// A session whose observable facts the test narrows while it runs, as a revoked permission
/// narrows a live one.
struct NarrowingDriver {
    inner: FacetDriver,
    narrowed: Arc<AtomicBool>,
}

impl SessionDriver for NarrowingDriver {
    fn snapshot(&self) -> Result<tessera_backend::facets::Snapshot, BackendError> {
        self.inner.snapshot()
    }

    fn events(&self) -> Result<Vec<BackendEvent>, BackendError> {
        self.inner.events()
    }

    fn tick_fresh(&self) -> Result<tessera_backend::BackendTick, BackendError> {
        self.tick()
    }

    fn screen_space(&self) -> ScreenSpace {
        self.inner.screen_space()
    }

    fn observable_facts(&self) -> WindowFactSet {
        if self.narrowed.load(Ordering::Acquire) {
            WindowFactSet::from_slice(&[WindowFact::Iconic])
        } else {
            WindowFactSet::all()
        }
    }

    fn wrapped(&self) -> Option<&dyn SessionDriver> {
        Some(&self.inner)
    }
}

struct NarrowingFactory(Arc<AtomicBool>);

impl BackendFactory for NarrowingFactory {
    fn id(&self) -> BackendSlug {
        PRIMARY
    }

    fn probe(&self) -> Probe {
        Probe::available(OperationSet::from_slice(&BackendOperation::TILING_REQUIRED))
    }

    fn open(&self, probe: &Probe) -> Result<Box<dyn SessionDriver>, BackendError> {
        Ok(Box::new(NarrowingDriver {
            inner: FacetDriver::new(probe.operations(), snapshot()),
            narrowed: Arc::clone(&self.0),
        }))
    }
}

#[test]
fn capabilities_follow_the_live_session_with_one_event_per_change() {
    let narrowed = Arc::new(AtomicBool::new(false));
    let session = BackendRegistry::new()
        .register(leaked(NarrowingFactory(Arc::clone(&narrowed))))
        .select(Some(PRIMARY))
        .expect("eligible for tiling");
    let changes = |session: &BackendSession| {
        session
            .tick()
            .expect("the session ticks")
            .events
            .into_iter()
            .filter(|event| matches!(event, BackendEvent::CapabilitiesChanged))
            .count()
    };
    assert_eq!(
        session.capabilities().observable_facts(),
        WindowFactSet::all()
    );
    assert_eq!(changes(&session), 0, "an unchanged report emits nothing");

    narrowed.store(true, Ordering::Release);

    assert_eq!(changes(&session), 1);
    assert_eq!(
        session.capabilities().observable_facts(),
        WindowFactSet::from_slice(&[WindowFact::Iconic])
    );
    assert_eq!(changes(&session), 0, "the change is reported once");
}
