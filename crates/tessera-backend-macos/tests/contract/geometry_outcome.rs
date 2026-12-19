// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use tessera_backend::facets::GeometryOutcome;
use tessera_backend::timing::FRAME_SETTLE_TIMEOUT;

// ── geometry outcome: Rejected vs Clamped, async landing, fixed-size move ──

pub(crate) fn request_outcome(
    client: &Arc<MockAxClient>,
    window: WindowId,
    target: Rect,
) -> OperationResult<tessera_backend::facets::GeometryOutcome> {
    let session = MacOsAxSession::with_clock(client.clone(), Arc::new(FakeClock::new()));
    session.request(window, target).expect("request ok")
}

pub(crate) fn status_of(
    result: OperationResult<tessera_backend::facets::GeometryOutcome>,
) -> GeometryStatus {
    match result {
        OperationResult::Applied { observed, .. } => observed.status,
        OperationResult::Partial {
            observed: Some(observed),
            ..
        } => observed.status,
        other => panic!("expected an observed outcome, got {other:?}"),
    }
}

pub(crate) fn inventory_frame(client: &Arc<MockAxClient>, window: WindowId) -> Rect {
    client
        .windows()
        .expect("inventory")
        .into_iter()
        .find(|snapshot| snapshot.window_id == window)
        .expect("window listed")
        .frame
}

pub(crate) fn reconciled(events: Vec<BackendEvent>) -> Vec<GeometryOutcome> {
    events
        .into_iter()
        .filter_map(|event| match event {
            BackendEvent::GeometryReconciled(outcome) => Some(outcome),
            _ => None,
        })
        .collect()
}

/// The one outcome the session publishes once the settle deadline has passed.
pub(crate) fn settled_at_deadline(
    session: &MacOsAxSession<MockAxClient>,
    clock: &FakeClock,
) -> GeometryOutcome {
    clock.advance(FRAME_SETTLE_TIMEOUT);
    let mut outcomes = reconciled(session.events().expect("drain"));
    assert_eq!(outcomes.len(), 1, "one settled outcome, got {outcomes:?}");
    outcomes.remove(0)
}

/// A write no read ever confirms is not applied: once the settle deadline passed, the frame
/// the window kept answers it as a refusal, delivered by the next drain.
#[test]
fn a_write_never_applied_is_rejected_at_the_deadline() {
    let client = Arc::new(MockAxClient::new());
    let win = WindowId::new(423);
    let before = Rect::new(100, 100, 500, 400).expect("rect");
    client.add_window(make_test_window(win, before, true, true));
    client.set_apply_lag(win, usize::MAX);
    let clock = Arc::new(FakeClock::new());
    let session = MacOsAxSession::with_clock(client.clone(), clock.clone());
    let target = Rect::new(0, 0, 300, 200).expect("target");
    assert!(matches!(
        session.request(win, target).expect("request ok"),
        OperationResult::PendingConfirmation { .. }
    ));
    assert_eq!(reconciled(session.events().expect("drain")), Vec::new());

    clock.advance(FRAME_SETTLE_TIMEOUT);
    assert_eq!(
        reconciled(session.events().expect("drain")),
        vec![GeometryOutcome::new(
            win,
            target,
            before,
            GeometryStatus::Rejected
        )]
    );
}

/// A window that closes while its write is pending costs another pending write nothing: the
/// other one is still answered.
#[test]
fn a_vanished_window_does_not_consume_another_windows_outcome() {
    let client = Arc::new(MockAxClient::new());
    let (gone, kept) = (WindowId::new(424), WindowId::new(425));
    let before = Rect::new(100, 100, 500, 400).expect("rect");
    for win in [gone, kept] {
        client.add_window(make_test_window(win, before, true, true));
        client.set_apply_lag(win, usize::MAX);
    }
    let clock = Arc::new(FakeClock::new());
    let session = MacOsAxSession::with_clock(client.clone(), clock.clone());
    let target = Rect::new(0, 0, 300, 200).expect("target");
    for win in [gone, kept] {
        assert!(matches!(
            session.request(win, target).expect("request ok"),
            OperationResult::PendingConfirmation { .. }
        ));
    }

    client.remove_window(gone);
    clock.advance(FRAME_SETTLE_TIMEOUT);
    assert_eq!(
        reconciled(session.events().expect("drain")),
        vec![GeometryOutcome::new(
            kept,
            target,
            before,
            GeometryStatus::Rejected
        )]
    );
}

/// An app that has not applied the write yet shows the frame it had: that is a write
/// still pending, not a refusal, so the reconciler re-observes and retries.
#[test]
fn a_write_the_app_has_not_applied_is_pending_not_rejected() {
    let client = Arc::new(MockAxClient::new());
    let win = WindowId::new(410);
    let before = Rect::new(100, 100, 500, 400).expect("rect");
    client.add_window(make_test_window(win, before, true, true));
    client.set_apply_lag(win, usize::MAX);

    let result = request_outcome(&client, win, Rect::new(0, 0, 300, 200).expect("target"));
    match result {
        OperationResult::PendingConfirmation { operation_id, .. } => {
            assert_eq!(operation_id, OperationId::FIRST);
        }
        other => panic!("expected PendingConfirmation, got {other:?}"),
    }
    assert_eq!(
        client.window_reads(win),
        2,
        "one read before the write, one after"
    );
    assert_eq!(inventory_frame(&client, win), before);
}

/// AX writes land asynchronously: the single reread still shows the old frame, so the
/// request is pending; the inventory reads that follow are what see the frame land.
#[test]
fn a_write_still_landing_after_the_reread_is_pending_until_the_inventory_reads_it() {
    let client = Arc::new(MockAxClient::new());
    let win = WindowId::new(411);
    client.add_window(make_test_window(
        win,
        Rect::new(100, 100, 500, 400).expect("rect"),
        true,
        true,
    ));
    client.set_apply_lag(win, 2);

    let target = Rect::new(0, 0, 300, 200).expect("target");
    assert!(matches!(
        request_outcome(&client, win, target),
        OperationResult::PendingConfirmation { .. }
    ));
    assert_ne!(inventory_frame(&client, win), target);
    assert_eq!(inventory_frame(&client, win), target);
}

/// A frame that moved and stopped at something other than the request is the app's own
/// clamp, reported by the request itself when the write needs no time to land.
#[test]
fn a_size_clamp_without_lag_is_clamped() {
    let client = Arc::new(MockAxClient::new());
    let win = WindowId::new(412);
    client.add_window(make_test_window(
        win,
        Rect::new(100, 100, 800, 600).expect("rect"),
        true,
        true,
    ));
    client.set_window_size_constraints(win, Some((500, 100)), None);

    let result = request_outcome(&client, win, Rect::new(0, 0, 300, 200).expect("target"));
    let OperationResult::Partial {
        observed: Some(observed),
        ..
    } = result
    else {
        panic!("a clamp seen by the first reread is answered at once, got {result:?}");
    };
    assert_eq!(observed.status, GeometryStatus::Clamped);
    assert_eq!(observed.effective.width(), 500);
}

/// A clamp whose write is still landing is pending at the request; the inventory later
/// shows the clamped frame.
#[test]
fn a_size_clamp_still_landing_is_pending_then_clamped_by_the_inventory() {
    let client = Arc::new(MockAxClient::new());
    let win = WindowId::new(415);
    client.add_window(make_test_window(
        win,
        Rect::new(100, 100, 800, 600).expect("rect"),
        true,
        true,
    ));
    client.set_window_size_constraints(win, Some((500, 100)), None);
    client.set_apply_lag(win, 1);

    let target = Rect::new(0, 0, 300, 200).expect("target");
    assert!(matches!(
        request_outcome(&client, win, target),
        OperationResult::PendingConfirmation { .. }
    ));
    assert_eq!(inventory_frame(&client, win).width(), 500);
}

/// A write that fails keeps the pending record of the one before it: the app late-settled at its
/// floor in between, so the earlier write is still answered as a clamp, not pending forever.
#[test]
fn an_early_failed_write_keeps_the_pending_record_for_the_next_clamp() {
    use tessera_backend_macos::error::AxError;

    let client = Arc::new(MockAxClient::new());
    let win = WindowId::new(422);
    client.add_window(make_test_window(
        win,
        Rect::new(100, 100, 800, 600).expect("rect"),
        true,
        true,
    ));
    client.set_window_size_constraints(win, Some((500, 100)), None);
    client.set_apply_lag(win, 1);
    let clock = Arc::new(FakeClock::new());
    let session = MacOsAxSession::with_clock(client.clone(), clock.clone());
    let target = Rect::new(0, 0, 300, 200).expect("target");
    assert!(matches!(
        session.request(win, target).expect("request ok"),
        OperationResult::PendingConfirmation { .. }
    ));

    // The app settles at its floor; the next write fails before its reread.
    client.set_apply_lag(win, 0);
    let _ = inventory_frame(&client, win);
    client.set_position_error(Some(AxError::Failure));
    let other = Rect::new(10, 10, 300, 200).expect("other target");
    assert!(session.request(win, other).is_err());
    client.set_position_error(None);

    let observed = settled_at_deadline(&session, &clock);
    assert_eq!(observed.requested, target);
    assert_eq!(observed.status, GeometryStatus::Clamped);
}

/// A slow app that late-settles at its size floor after a pending write: a repeat of the same
/// target is not written again, and the deadline answers the write with the floor as a clamp.
#[test]
fn a_late_settled_size_floor_is_clamped_at_the_deadline() {
    let client = Arc::new(MockAxClient::new());
    let win = WindowId::new(416);
    client.add_window(make_test_window(
        win,
        Rect::new(100, 100, 800, 600).expect("rect"),
        true,
        true,
    ));
    client.set_window_size_constraints(win, Some((500, 100)), None);
    client.set_apply_lag(win, 1);

    let clock = Arc::new(FakeClock::new());
    let session = MacOsAxSession::with_clock(client.clone(), clock.clone());
    let target = Rect::new(0, 0, 300, 200).expect("target");
    assert!(matches!(
        session.request(win, target).expect("request ok"),
        OperationResult::PendingConfirmation { .. }
    ));
    assert_eq!(inventory_frame(&client, win).width(), 500);

    client.set_apply_lag(win, 0);
    let writes = client.write_count();
    assert!(matches!(
        session.request(win, target).expect("request ok"),
        OperationResult::PendingConfirmation { .. }
    ));
    assert_eq!(
        client.write_count(),
        writes,
        "an identical repeat is not resent"
    );
    let observed = settled_at_deadline(&session, &clock);
    assert_eq!(observed.status, GeometryStatus::Clamped);
    assert_eq!(observed.effective.width(), 500);
}

/// A window that never moved stays pending on every write: nothing has settled.
#[test]
fn a_window_that_never_moves_stays_pending_on_repeat_writes() {
    let client = Arc::new(MockAxClient::new());
    let win = WindowId::new(417);
    client.add_window(make_test_window(
        win,
        Rect::new(100, 100, 500, 400).expect("rect"),
        true,
        true,
    ));
    client.set_apply_lag(win, usize::MAX);

    let session = MacOsAxSession::with_clock(client.clone(), Arc::new(FakeClock::new()));
    let target = Rect::new(0, 0, 300, 200).expect("target");
    for _ in 0..2 {
        assert!(matches!(
            session.request(win, target).expect("request ok"),
            OperationResult::PendingConfirmation { .. }
        ));
    }
}

/// A poll tick reports a retitle as metadata change, with one inventory read.
#[test]
fn a_poll_tick_reports_a_retitled_window_with_one_inventory_read() {
    let client = Arc::new(MockAxClient::new());
    let (one, two) = (WindowId::new(420), WindowId::new(421));
    let frame = Rect::new(100, 100, 500, 400).expect("rect");
    client.add_window(make_test_window(one, frame, true, true));
    client.add_window(make_test_window(two, frame, true, true));
    let session = MacOsAxSession::with_clock(client.clone(), Arc::new(FakeClock::new()));
    session.tick().expect("first tick");

    let mut retitled = make_test_window(one, frame, true, true);
    retitled.title = "Renamed".to_owned();
    client.add_window(retitled);
    let reads = client.windows_calls();
    let tick = session.tick().expect("second tick");

    assert_eq!(tick.events, vec![BackendEvent::WindowMetadataChanged(one)]);
    assert_eq!(client.windows_calls(), reads + 1, "one read per tick");
    assert!(session.tick().expect("third tick").events.is_empty());
}

/// A pending write that lands on its own settles: a user drag afterwards makes the next
/// write of the same target pending again, never a clamp of the old one.
#[test]
fn a_pending_write_that_landed_is_not_a_clamp_after_a_user_drag() {
    use tessera_backend_macos::client::AxNotification;

    let client = Arc::new(MockAxClient::observable());
    let win = WindowId::new(418);
    let before = Rect::new(100, 100, 500, 400).expect("rect");
    client.add_window(make_test_window(win, before, true, true));
    client.set_apply_lag(win, usize::MAX);
    let session = MacOsAxSession::with_clock(client.clone(), Arc::new(FakeClock::new()));
    session.events().expect("initial drain");
    let target = Rect::new(0, 0, 300, 200).expect("target");
    assert!(matches!(
        session.request(win, target).expect("request ok"),
        OperationResult::PendingConfirmation { .. }
    ));

    client.add_window(make_test_window(win, target, true, true));
    client.emit(AxNotification::WindowMoved(win, target));
    let dragged = Rect::new(400, 300, 300, 200).expect("dragged");
    client.add_window(make_test_window(win, dragged, true, true));
    client.emit(AxNotification::WindowMoved(win, dragged));
    session.events().expect("drain");

    assert!(
        matches!(
            session.request(win, target).expect("request ok"),
            OperationResult::PendingConfirmation { .. }
        ),
        "the first write settled, so this one is merely pending"
    );
}

/// A pending write of a window that closes is forgotten with it.
#[test]
fn a_pending_write_is_forgotten_when_its_window_closes() {
    use tessera_backend_macos::client::AxNotification;

    let client = Arc::new(MockAxClient::observable());
    let win = WindowId::new(419);
    let before = Rect::new(100, 100, 500, 400).expect("rect");
    client.add_window(make_test_window(win, before, true, true));
    client.set_apply_lag(win, usize::MAX);
    let session = MacOsAxSession::with_clock(client.clone(), Arc::new(FakeClock::new()));
    session.events().expect("initial drain");
    let target = Rect::new(0, 0, 300, 200).expect("target");
    assert!(matches!(
        session.request(win, target).expect("request ok"),
        OperationResult::PendingConfirmation { .. }
    ));

    client.remove_window(win);
    client.emit(AxNotification::WindowDestroyed(win));
    session.events().expect("drain");
    let moved = Rect::new(400, 300, 500, 400).expect("moved");
    client.add_window(make_test_window(win, moved, true, true));
    client.set_apply_lag(win, usize::MAX);

    assert!(matches!(
        session.request(win, target).expect("request ok"),
        OperationResult::PendingConfirmation { .. }
    ));
}

/// The request reads the window once before the write and once after, whatever the lag:
/// it never waits for the app.
#[test]
fn a_geometry_request_reads_the_window_exactly_twice() {
    for lag in [0, 1, 5] {
        let client = Arc::new(MockAxClient::new());
        let win = WindowId::new(414);
        client.add_window(make_test_window(
            win,
            Rect::new(100, 100, 500, 400).expect("rect"),
            true,
            true,
        ));
        client.set_apply_lag(win, lag);

        let result = request_outcome(&client, win, Rect::new(0, 0, 300, 200).expect("target"));
        if lag == 0 {
            assert!(
                matches!(result, OperationResult::Applied { .. }),
                "{result:?}"
            );
        } else {
            assert!(
                matches!(result, OperationResult::PendingConfirmation { .. }),
                "lag {lag}: {result:?}"
            );
        }
        assert_eq!(client.window_reads(win), 2, "lag {lag}");
    }
}

/// A fixed-size window moves to another monitor: only the position is
/// written; a request that needs a new size is the unsupported one.
#[test]
fn a_fixed_size_window_moves_without_a_size_write() {
    let client = Arc::new(MockAxClient::new());
    let win = WindowId::new(413);
    let before = Rect::new(100, 100, 400, 300).expect("rect");
    client.add_window(make_test_window(win, before, true, false));

    let target = Rect::new(2000, 50, 400, 300).expect("target");
    assert_eq!(
        status_of(request_outcome(&client, win, target)),
        GeometryStatus::Applied
    );
    assert!(
        client
            .write_history()
            .iter()
            .all(|write| !matches!(write, AxWriteAction::SetSize { .. })),
        "{:?}",
        client.write_history()
    );

    let writes_before_resize = client.write_count();
    let resize = Rect::new(2000, 50, 500, 300).expect("resize target");
    assert_eq!(
        request_outcome(&client, win, resize),
        OperationResult::Unsupported {
            reason: DiagnosticCode::OperationAbsent
        }
    );
    assert_eq!(
        client.write_count(),
        writes_before_resize,
        "a refused resize on a fixed-size window must not write"
    );
}

/// AX declares no size limit, so a width-fixed window shows its limit only as a clamp: the
/// write succeeds, the read-back is narrower, and the same width comes back for two requests.
/// That repeat is what the core learns the ceiling from, without a float.
#[test]
fn a_width_fixed_window_answers_two_requests_with_one_width_and_teaches_a_ceiling() {
    use tessera_core::conciliation::{CeilingWitness, SettleOutcome, SettleStatus};

    let client = Arc::new(MockAxClient::new());
    let win = WindowId::new(420);
    client.add_window(make_test_window(
        win,
        Rect::new(0, 0, 525, 800).expect("rect"),
        true,
        true,
    ));
    client.set_window_size_constraints(win, None, Some((525, u32::MAX)));

    let mut witness = CeilingWitness::default();
    let mut taught = None;
    // Two layouts in a row place the window at different origins, so each answer is a clamp.
    for (x, width) in [(640, 640), (700, 582)] {
        let target = Rect::new(x, 0, width, 800).expect("target");
        let clock = Arc::new(FakeClock::new());
        let session = MacOsAxSession::with_clock(client.clone(), clock.clone());
        let result = session.request(win, target).expect("request ok");
        let OperationResult::Partial {
            observed: Some(observed),
            ..
        } = result
        else {
            panic!("a clamp seen by the first reread is answered at once, got {result:?}");
        };
        assert_eq!(observed.status, GeometryStatus::Clamped);
        assert_eq!(observed.effective.width(), 525);
        assert_eq!(
            observed.effective.x(),
            x,
            "the origin is where it was asked"
        );
        let learned = witness.observe(SettleOutcome {
            window: win,
            requested: observed.requested,
            effective: observed.effective,
            status: SettleStatus::Clamped,
        });
        taught = (!learned.is_unknown()).then_some(learned.width);
    }
    assert_eq!(taught, Some(525));
}
