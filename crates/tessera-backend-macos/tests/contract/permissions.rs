// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

// ── 1. sem_accessibility_move_is_denied_and_writes_nothing ─────────────────

#[test]
fn sem_accessibility_move_is_denied_and_writes_nothing() {
    let client = Arc::new(MockAxClient::new());
    client.set_trusted(false); // No TCC Accessibility trust

    let win_id = WindowId::new(42);
    let initial_rect = Rect::new(100, 100, 800, 600).expect("initial rect");
    client.add_window(make_test_window(win_id, initial_rect, true, true));

    let fake_clock = Arc::new(FakeClock::new());
    let session = MacOsAxSession::with_clock(client.clone(), fake_clock);

    let target_rect = Rect::new(200, 200, 900, 700).expect("target rect");
    let outcome = session
        .request(win_id, target_rect)
        .expect("request returns OperationResult");

    // Must return Denied(PermissionRequired)
    assert_eq!(
        outcome,
        OperationResult::Denied {
            reason: DiagnosticCode::PermissionRequired
        }
    );

    // Must perform zero writes to AX
    assert_eq!(client.write_count(), 0);
    assert_eq!(client.write_history(), Vec::new());

    // Window frame in client remains untouched
    let snap = client.window(win_id).expect("window exists");
    assert_eq!(snap.frame, initial_rect);
}

// ── 2. an_attribute_without_a_mutator_is_unsupported ───────────────────────

#[test]
fn an_attribute_without_a_mutator_is_unsupported() {
    let client = Arc::new(MockAxClient::new());
    client.set_trusted(true); // TCC trusted

    let win_id = WindowId::new(101);
    let initial_rect = Rect::new(100, 100, 500, 400).expect("initial rect");
    // Window is movable but NOT resizable (e.g. fixed dialog or calculator)
    client.add_window(make_test_window(win_id, initial_rect, true, false));

    let fake_clock = Arc::new(FakeClock::new());
    let session = MacOsAxSession::with_clock(client.clone(), fake_clock);

    let target_rect = Rect::new(150, 150, 600, 450).expect("target rect");
    let result = session
        .request(win_id, target_rect)
        .expect("should return Ok(OperationResult::Unsupported)");

    assert_eq!(
        result,
        OperationResult::Unsupported {
            reason: DiagnosticCode::OperationAbsent,
        }
    );

    // Must not write anything when attribute pre-check fails
    assert_eq!(client.write_count(), 0);
}

#[test]
fn an_unsupported_position_attribute_returns_unsupported_not_denied() {
    let client = Arc::new(MockAxClient::new());
    client.set_trusted(true);

    let win_id = WindowId::new(102);
    let initial_rect = Rect::new(100, 100, 500, 400).expect("initial rect");
    // Window is NEITHER movable nor resizable
    client.add_window(make_test_window(win_id, initial_rect, false, false));

    let fake_clock = Arc::new(FakeClock::new());
    let session = MacOsAxSession::with_clock(client.clone(), fake_clock);

    let target_rect = Rect::new(200, 200, 500, 400).expect("target rect");
    let result = session
        .request(win_id, target_rect)
        .expect("should return Ok(OperationResult::Unsupported)");

    assert_eq!(
        result,
        OperationResult::Unsupported {
            reason: DiagnosticCode::OperationAbsent,
        }
    );

    assert_eq!(client.write_count(), 0);
}

// ── 3. a_revoked_permission_invalidates_capabilities_before_the_next_mutation

#[test]
fn a_revoked_permission_invalidates_capabilities_before_the_next_mutation() {
    let client = Arc::new(MockAxClient::new());
    client.set_trusted(true); // Starts trusted

    let win_id = WindowId::new(201);
    let initial_rect = Rect::new(50, 50, 640, 480).expect("initial rect");
    client.add_window(make_test_window(win_id, initial_rect, true, true));

    let fake_clock = Arc::new(FakeClock::new());
    let session = MacOsAxSession::with_clock(client.clone(), fake_clock);

    // Initial check: the trusted session serves WindowMove
    assert!(OperationSet::served_by(&session).contains(BackendOperation::WindowMove));

    // First mutation succeeds when trusted
    let target1 = Rect::new(60, 60, 640, 480).expect("target1");
    let result1 = session.request(win_id, target1).expect("mutation 1 ok");
    assert!(result1.is_applied());
    let writes_while_trusted = client.write_count();
    assert!(writes_while_trusted > 0);

    // User revokes Accessibility permission in macOS System Settings at runtime
    client.set_trusted(false);

    // Second mutation: must revalidate TCC, invalidate capabilities and write nothing
    let target2 = Rect::new(70, 70, 640, 480).expect("target2");
    let result2 = session
        .request(win_id, target2)
        .expect("mutation 2 returns result");

    assert_eq!(
        result2,
        OperationResult::Denied {
            reason: DiagnosticCode::PermissionRequired
        }
    );

    // Zero additional writes after revocation
    assert_eq!(client.write_count(), writes_while_trusted);

    // The served operations follow the revocation: WindowMove is no longer served
    assert!(!OperationSet::served_by(&session).contains(BackendOperation::WindowMove));
}

/// A grant or a revocation is announced once as an invalidation the controller
/// answers by re-opening the session, and a session without trust reports no windows.
#[test]
fn a_trust_flip_is_announced_once_and_an_untrusted_snapshot_holds_no_windows() {
    use tessera_backend::{BackendEvent, SessionInvalidation};

    let reasons = |events: Vec<BackendEvent>| -> Vec<SessionInvalidation> {
        events
            .into_iter()
            .filter_map(|event| match event {
                BackendEvent::SessionInvalidated { reason, .. } => Some(reason),
                _ => None,
            })
            .collect()
    };
    let client = Arc::new(MockAxClient::new());
    client.set_trusted(false);
    client.add_window(make_test_window(
        WindowId::new(3),
        Rect::new(0, 0, 400, 300).expect("rect"),
        true,
        true,
    ));
    let session = MacOsAxSession::new(client.clone());
    assert!(session.events().expect("untrusted drain").is_empty());

    client.set_trusted(true);
    assert_eq!(
        reasons(session.events().expect("grant drain")),
        [SessionInvalidation::PermissionGranted]
    );
    assert!(reasons(session.events().expect("steady drain")).is_empty());

    client.set_trusted(false);
    assert_eq!(
        reasons(session.events().expect("revoke drain")),
        [SessionInvalidation::PermissionRevoked]
    );
    assert!(
        session.snapshot().expect("snapshot").windows.is_empty(),
        "a revoked session must not report a stale inventory"
    );
}

// ── 4. Spaces operations report Unavailable / Unsupported ──────────────────

#[test]
fn spaces_operations_report_unavailable_and_unsupported() {
    let client = Arc::new(MockAxClient::new());
    client.set_trusted(true);
    let session = MacOsAxSession::new(client.clone());

    // Facet accessors on SessionDriver must be None
    assert!(session.workspace_enumeration().is_none());
    assert!(session.workspace_activation().is_none());
    assert!(session.window_workspace_move().is_none());
    assert!(session.window_sticky().is_none());

    // The served operations name no Spaces operation
    let served = OperationSet::served_by(&session);
    for operation in [
        BackendOperation::WorkspaceEnumerate,
        BackendOperation::WorkspaceObserve,
        BackendOperation::WorkspaceActivate,
        BackendOperation::WindowWorkspaceMove,
        BackendOperation::WindowSticky,
    ] {
        assert!(!served.contains(operation), "{operation:?}");
    }
}

/// The live report narrows once when the permission is revoked, and names only the facts
/// Accessibility can read.
#[test]
fn a_revoked_trust_changes_the_live_report_once() {
    use tessera_backend::{WindowFact, WindowFactSet};

    let client = Arc::new(MockAxClient::observable());
    client.set_trusted(true);
    let factory: &'static MacOsAxFactory<MockAxClient> =
        Box::leak(Box::new(MacOsAxFactory::new(client.clone())));
    let session = BackendRegistry::new()
        .register(factory)
        .select(Some(factory.id()))
        .expect("the trusted mock opens a session");
    let changes = |session: &tessera_backend::BackendSession| {
        session
            .tick()
            .expect("the session ticks")
            .events
            .into_iter()
            .filter(|event| matches!(event, BackendEvent::CapabilitiesChanged))
            .count()
    };
    assert!(
        session
            .capabilities()
            .is_available(BackendOperation::WindowMove)
    );
    assert_eq!(
        session.capabilities().observable_facts(),
        WindowFactSet::from_slice(&[
            WindowFact::Iconic,
            WindowFact::Fullscreen,
            WindowFact::Modal,
            WindowFact::OffSpace,
            WindowFact::FixedSize,
        ])
    );
    assert_eq!(changes(&session), 0, "an unchanged report emits nothing");

    client.set_trusted(false);

    assert_eq!(changes(&session), 1);
    assert!(
        !session
            .capabilities()
            .is_available(BackendOperation::WindowMove)
    );
    assert_eq!(changes(&session), 0, "the revocation is reported once");
}
