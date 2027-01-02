// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

#[test]
fn a_pending_frame_that_lands_before_the_backend_deadline_is_not_sent_again() {
    // 700 ms is later than the settle timeout of the core, but the backend asked for longer.
    for lands_after in [200, 700] {
        let mut run = PendingRun::new(Some(Duration::from_millis(lands_after)));
        run.appear();
        run.run_for(DEFAULT_CONFIRMATION_TIMEOUT * 3);
        assert_eq!(run.requests(), 1, "lands after {lands_after} ms");
        assert_eq!(run.session.divergences(), Vec::new());
        assert_eq!(run.warnings, 0);
    }
}

#[test]
fn a_pending_frame_that_lands_late_is_sent_again_once_at_the_deadline() {
    let mut run = PendingRun::new(Some(
        DEFAULT_CONFIRMATION_TIMEOUT + Duration::from_millis(200),
    ));
    let sent = run.appear();
    assert_eq!(
        run.session.next_deadline(),
        Some(sent + DEFAULT_CONFIRMATION_TIMEOUT)
    );

    run.run_for(DEFAULT_CONFIRMATION_TIMEOUT - Duration::from_millis(100));
    assert_eq!(run.requests(), 1, "nothing is resent before the deadline");
    run.run_for(Duration::from_millis(100));
    assert_eq!(run.requests(), 2);
    assert_eq!(
        run.window.lock().unwrap().requests[1].0,
        sent + DEFAULT_CONFIRMATION_TIMEOUT
    );

    run.run_for(DEFAULT_CONFIRMATION_TIMEOUT * 3);
    assert_eq!(run.requests(), 2, "the window landed: no third request");
    assert_eq!(run.session.divergences(), Vec::new());
    assert_eq!(run.warnings, 0);
}

#[test]
fn a_pending_frame_that_never_lands_is_retried_then_given_up_with_one_warning() {
    let mut run = PendingRun::new(None);
    run.appear();
    let policy = RetryPolicy::default();
    // Past the last deadline, and before an order given up on is armed again.
    run.run_for(
        DEFAULT_CONFIRMATION_TIMEOUT * u32::from(policy.max_attempts) + policy.settle_timeout * 3,
    );
    assert_eq!(run.requests(), usize::from(policy.max_attempts));
    assert_eq!(run.warnings, 1);
    assert!(
        run.session
            .divergences()
            .iter()
            .any(|divergence| divergence.exhausted)
    );
}

/// The HUD move rides the event-driven submit when the backend offers one:
/// the synchronous request (xfwm4 blocks the loop inside it) is the fallback.
#[test]
fn the_hud_move_goes_through_submit_not_the_synchronous_request() {
    let fx = fixture_with("layouts:\n  - tall\n", Some(snapshot()));
    let hud = tessera_ui::hud::NativeWindow {
        id: 900,
        width: 400,
        height: 100,
    };
    // The fake answers `submit` only for a held window.
    fx.shared.held.lock().unwrap().insert(WindowId::new(900));
    fx.shared.take();

    assert!(fx.session.place_hud(hud));

    let log = fx.shared.take();
    assert!(
        log.iter().any(|line| line == "swallowed:900"),
        "submit not used: {log:?}"
    );
    assert!(
        !log.iter().any(|line| line.starts_with("geometry:900:")),
        "request reached: {log:?}"
    );
}
