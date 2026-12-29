// SPDX-License-Identifier: GPL-3.0-or-later
use std::time::Instant;

use tessera_core::conciliation::*;

use super::common::*;
use crate::conciliation::rects::rect;

/// A client is learned late only once it has landed. A window whose request is
/// still unapplied well after it was sent is already known to apply late: the
/// space it still holds is not handed to a neighbour before it has landed.
#[test]
fn a_window_still_unapplied_long_after_its_request_holds_its_space_before_it_ever_landed() {
    let t0 = Instant::now();
    let mut c = conciliator();
    c.plan_frames(&[place(wid(1), rect(300, 0, 100, 100))]);
    c.reconcile(&[seen(wid(1), rect(100, 0, 100, 100))], &none(), t0);

    // 300 ms later it has not moved yet, and the plan now gives its space away.
    c.plan_frames(&[
        place(wid(1), rect(300, 0, 100, 100)),
        place(wid(2), rect(100, 0, 100, 100)),
    ]);
    let r = c.reconcile(
        &[
            seen(wid(1), rect(100, 0, 100, 100)),
            seen(wid(2), rect(500, 0, 100, 100)),
        ],
        &none(),
        at(t0, 300),
    );

    assert_eq!(r.corrections, Vec::new());
    assert_eq!(r.pending, vec![wid(1), wid(2)]);
}
#[test]
fn a_gated_measurement_is_cancelled_before_a_provisional_layout() {
    let t0 = Instant::now();
    let mut c = conciliator();
    let original = rect(100, 0, 200, 100);
    let before = rect(100, 0, 100, 100);
    let midpoint = rect(100, 0, 150, 100);
    let first = outcome(wid(2), original, before, SettleStatus::Clamped);
    c.plan_frames(&[
        place(wid(1), rect(400, 0, 100, 100)),
        place(wid(2), original),
    ]);
    let observed = [seen(wid(1), rect(150, 0, 100, 100)), seen(wid(2), before)];
    c.reconcile(&observed, &none(), t0);
    c.settle(first);
    assert!(c.measure_frame(
        wid(2),
        original,
        midpoint,
        MeasurementPurpose::ConfirmLimit(first)
    ));
    let gated = c.reconcile(&observed, &none(), at(t0, 300));
    assert!(!gated.corrections.contains(&request(wid(2), midpoint)));
    assert!(gated.pending.contains(&wid(2)));
    c.cancel_limit_measurement(wid(2));
    let opened = [seen(wid(1), rect(400, 0, 100, 100)), seen(wid(2), before)];
    for millis in [301, 600, 3000] {
        assert!(
            !c.reconcile(&opened, &none(), at(t0, millis))
                .corrections
                .contains(&request(wid(2), midpoint))
        );
    }
    assert!(!c.accepts_outcome(outcome(wid(2), midpoint, midpoint, SettleStatus::Applied)));
}

/// The settle answer of a refused drag arrives long before the late landing:
/// the refusal explains the old frame, yet the window still holds its space
/// once the request is old enough, so a neighbour is not sent into it.
#[test]
fn a_refused_request_unapplied_long_after_it_was_sent_still_holds_its_space() {
    for status in [SettleStatus::Rejected, SettleStatus::Suppressed] {
        let t0 = Instant::now();
        let mut c = conciliator();
        c.plan_frames(&[place(wid(1), rect(300, 0, 100, 100))]);
        c.reconcile(&[seen(wid(1), rect(100, 0, 100, 100))], &none(), t0);
        c.settle(outcome(
            wid(1),
            rect(300, 0, 100, 100),
            rect(100, 0, 100, 100),
            status,
        ));

        c.plan_frames(&[
            place(wid(1), rect(300, 0, 100, 100)),
            place(wid(2), rect(100, 0, 100, 100)),
        ]);
        let observed = [
            seen(wid(1), rect(100, 0, 100, 100)),
            seen(wid(2), rect(500, 0, 100, 100)),
        ];
        let r = c.reconcile(&observed, &none(), at(t0, 300));
        assert_eq!(r.corrections, Vec::new());
        assert_eq!(r.pending, vec![wid(2)]);
        assert!(c.next_deadline().is_some());

        // A window that never leaves must not block its neighbour forever.
        let r = c.reconcile(&observed, &none(), at(t0, 2000));
        assert_eq!(r.corrections, vec![request(wid(2), rect(100, 0, 100, 100))]);
    }
}

/// A request the gate holds back whose earlier wait already ran out leaves no
/// stale instant behind: the next tick is due a quarter of the settle time
/// from now, not at a moment already past.
#[test]
fn a_held_correction_with_an_expired_wait_wakes_a_quarter_of_the_settle_time_from_now() {
    let t0 = Instant::now();
    let mut c = conciliator();
    // Window 1 shows it applies a request late.
    c.plan_frames(&[place(wid(1), rect(300, 0, 100, 100))]);
    c.reconcile(&[seen(wid(1), rect(100, 0, 100, 100))], &none(), t0);
    c.reconcile(
        &[seen(wid(1), rect(300, 0, 100, 100))],
        &none(),
        at(t0, 400),
    );

    // Window 2 is sent into the space window 1 holds, which is not asked to
    // leave it yet, and does not move before its wait runs out.
    c.plan_frames(&[
        place(wid(1), rect(300, 0, 100, 100)),
        place(wid(2), rect(300, 0, 100, 100)),
    ]);
    let observed = [
        seen(wid(1), rect(300, 0, 100, 100)),
        seen(wid(2), rect(700, 0, 100, 100)),
    ];
    let r = c.reconcile(&observed, &none(), at(t0, 400));
    assert_eq!(r.corrections, vec![request(wid(2), rect(300, 0, 100, 100))]);

    // Window 1 is now asked to leave: window 2 waits for it.
    c.plan_frames(&[
        place(wid(1), rect(500, 0, 100, 100)),
        place(wid(2), rect(300, 0, 100, 100)),
    ]);
    let now = at(t0, 1000);
    let r = c.reconcile(&observed, &none(), now);
    assert_eq!(r.corrections, vec![request(wid(1), rect(500, 0, 100, 100))]);
    assert_eq!(r.pending, vec![wid(2)]);

    assert_eq!(c.next_deadline(), Some(at(now, 125)));
}

/// A window never seen applying its request is already late once the request
/// is old enough, and a neighbour is held off its space at the very tick that
/// judges the request again, with no other tick in between.
#[test]
fn a_request_unapplied_at_its_deadline_holds_its_space_without_an_intermediate_tick() {
    let t0 = Instant::now();
    let mut c = conciliator();
    c.plan_frames(&[place(wid(1), rect(300, 0, 100, 100))]);
    c.reconcile(&[seen(wid(1), rect(100, 0, 100, 100))], &none(), t0);

    c.plan_frames(&[
        place(wid(1), rect(300, 0, 100, 100)),
        place(wid(2), rect(100, 0, 100, 100)),
    ]);
    let observed = [
        seen(wid(1), rect(100, 0, 100, 100)),
        seen(wid(2), rect(500, 0, 100, 100)),
    ];
    let r = c.reconcile(&observed, &none(), at(t0, 500));

    assert_eq!(r.corrections, vec![request(wid(1), rect(300, 0, 100, 100))]);
    assert_eq!(r.pending, vec![wid(2)]);
}

/// A window that answered its request at once, and was then displaced by the
/// window manager keeping its size, applied promptly: it is not a slow client,
/// so a neighbour is not held off the space it happens to sit over. The
/// correction sent for the displacement starts its own measuring window, so
/// the ticks that follow, while that correction is awaited, do not mark it
/// late from the first request.
#[test]
fn a_window_displaced_after_a_prompt_answer_does_not_hold_its_space() {
    let t0 = Instant::now();
    let mut c = conciliator();
    c.plan_frames(&[place(wid(1), rect(300, 0, 100, 100))]);
    c.reconcile(&[seen(wid(1), rect(100, 0, 100, 100))], &none(), t0);
    c.settle(outcome(
        wid(1),
        rect(300, 0, 100, 100),
        rect(300, 0, 100, 100),
        SettleStatus::Applied,
    ));

    // The window sits displaced over the space window 2 is asked to take.
    c.plan_frames(&[
        place(wid(1), rect(300, 0, 100, 100)),
        place(wid(2), rect(400, 0, 100, 100)),
    ]);
    let observed = [
        seen(wid(1), rect(350, 0, 100, 100)),
        seen(wid(2), rect(800, 0, 100, 100)),
    ];
    let r = c.reconcile(&observed, &none(), at(t0, 300));

    assert_eq!(
        r.corrections,
        vec![
            request(wid(1), rect(300, 0, 100, 100)),
            request(wid(2), rect(400, 0, 100, 100))
        ]
    );
    assert_eq!(r.pending, vec![]);

    // Ticks inside the hold, before either correction is old enough to be
    // late: the displaced window is still not a slow client, so window 2 is
    // not gated by it (its own correction is merely awaited).
    for millis in [350, 500] {
        let r = c.reconcile(&observed, &none(), at(t0, millis));
        assert_eq!(r.corrections, vec![], "tick at {millis} ms");
        assert_eq!(r.pending, vec![wid(1), wid(2)], "tick at {millis} ms");
    }

    // A window 3 sent into the space window 1 sits over is not held back.
    c.plan_frames(&[
        place(wid(1), rect(300, 0, 100, 100)),
        place(wid(2), rect(400, 0, 100, 100)),
        place(wid(3), rect(410, 0, 100, 100)),
    ]);
    let observed = [
        seen(wid(1), rect(350, 0, 100, 100)),
        seen(wid(2), rect(800, 0, 100, 100)),
        seen(wid(3), rect(900, 0, 100, 100)),
    ];
    let r = c.reconcile(&observed, &none(), at(t0, 520));
    assert_eq!(r.corrections, vec![request(wid(3), rect(410, 0, 100, 100))]);

    // A window manager keeping the window displaced (a strut) refuses the
    // correction. The refusal explains the observation, but the window is
    // still not a slow client, however long the refusal stands.
    c.settle(outcome(
        wid(1),
        rect(300, 0, 100, 100),
        rect(350, 0, 100, 100),
        SettleStatus::Rejected,
    ));
    c.plan_frames(&[
        place(wid(1), rect(300, 0, 100, 100)),
        place(wid(2), rect(400, 0, 100, 100)),
        place(wid(3), rect(410, 0, 100, 100)),
        place(wid(4), rect(420, 0, 100, 100)),
    ]);
    let observed = [
        seen(wid(1), rect(350, 0, 100, 100)),
        seen(wid(2), rect(800, 0, 100, 100)),
        seen(wid(3), rect(900, 0, 100, 100)),
        seen(wid(4), rect(1000, 0, 100, 100)),
    ];
    let r = c.reconcile(&observed, &none(), at(t0, 550));
    assert_eq!(r.corrections, vec![request(wid(4), rect(420, 0, 100, 100))]);
}

/// The same when the answer was a clamp that explained the window: the window
/// manager then moves it, keeping its size, and the correction for that
/// displacement is judged on its own, not against the first request.
#[test]
fn a_window_displaced_after_a_clamp_does_not_hold_its_space() {
    let t0 = Instant::now();
    let (wanted, clamped) = (rect(300, 0, 100, 100), rect(300, 0, 80, 100));
    let mut c = conciliator();
    c.plan_frames(&[place(wid(1), wanted)]);
    c.reconcile(&[seen(wid(1), rect(100, 0, 100, 100))], &none(), t0);
    c.settle(outcome(wid(1), wanted, clamped, SettleStatus::Clamped));
    let r = c.reconcile(&[seen(wid(1), clamped)], &none(), at(t0, 10));
    assert_eq!(r.explained.len(), 1);

    c.plan_frames(&[place(wid(1), wanted), place(wid(2), rect(400, 0, 100, 100))]);
    let observed = [
        seen(wid(1), rect(350, 0, 80, 100)),
        seen(wid(2), rect(800, 0, 100, 100)),
    ];
    let r = c.reconcile(&observed, &none(), at(t0, 300));
    assert_eq!(
        r.corrections,
        vec![
            request(wid(1), wanted),
            request(wid(2), rect(400, 0, 100, 100))
        ]
    );

    for millis in [350, 500] {
        let r = c.reconcile(&observed, &none(), at(t0, millis));
        assert_eq!(r.corrections, vec![], "tick at {millis} ms");
        assert_eq!(r.pending, vec![wid(1), wid(2)], "tick at {millis} ms");
    }

    c.plan_frames(&[
        place(wid(1), wanted),
        place(wid(2), rect(400, 0, 100, 100)),
        place(wid(3), rect(410, 0, 100, 100)),
    ]);
    let observed = [
        seen(wid(1), rect(350, 0, 80, 100)),
        seen(wid(2), rect(800, 0, 100, 100)),
        seen(wid(3), rect(900, 0, 100, 100)),
    ];
    let r = c.reconcile(&observed, &none(), at(t0, 520));
    assert_eq!(r.corrections, vec![request(wid(3), rect(410, 0, 100, 100))]);
}

/// An answer that the observation contradicts does not make the window a prompt
/// client: the window said `Applied` at once but still shows the old frame, and
/// the resend that follows is the same displacement, so the lateness is
/// measured from the first request. A window that lands after the threshold
/// from the first request, though before it from the resend, is a slow client
/// and holds its space.
#[test]
fn a_window_that_answers_applied_but_lands_late_is_marked_slow() {
    let t0 = Instant::now();
    let wanted = rect(300, 0, 100, 100);
    let mut c = conciliator();
    c.plan_frames(&[place(wid(1), wanted)]);
    c.reconcile(&[seen(wid(1), rect(100, 0, 100, 100))], &none(), t0);
    c.settle(outcome(wid(1), wanted, wanted, SettleStatus::Applied));

    // The old frame is still there: the answer is contradicted, and the
    // request goes out again.
    let r = c.reconcile(&[seen(wid(1), rect(100, 0, 100, 100))], &none(), at(t0, 10));
    assert_eq!(r.corrections, vec![request(wid(1), wanted)]);

    // It lands 255 ms after the first request, 245 ms after the resend.
    c.reconcile(&[seen(wid(1), wanted)], &none(), at(t0, 255));

    // Window 1 is asked to leave the space window 2 is sent to: window 2 waits.
    c.plan_frames(&[place(wid(1), rect(500, 0, 100, 100)), place(wid(2), wanted)]);
    let observed = [seen(wid(1), wanted), seen(wid(2), rect(700, 0, 100, 100))];
    let r = c.reconcile(&observed, &none(), at(t0, 260));
    assert_eq!(r.corrections, vec![request(wid(1), rect(500, 0, 100, 100))]);
    assert_eq!(r.pending, vec![wid(2)]);
}

/// A resend that is answered at once does not end the measure either: the
/// contradiction is still the first request landing, however long it takes
/// and whatever else ticks in between.
#[test]
fn a_resent_request_answered_at_once_that_lands_late_is_marked_slow() {
    let t0 = Instant::now();
    let wanted = rect(300, 0, 100, 100);
    let mut c = conciliator();
    c.plan_frames(&[place(wid(1), wanted)]);
    c.reconcile(&[seen(wid(1), rect(100, 0, 100, 100))], &none(), t0);
    c.settle(outcome(wid(1), wanted, wanted, SettleStatus::Applied));
    let r = c.reconcile(&[seen(wid(1), rect(100, 0, 100, 100))], &none(), at(t0, 10));
    assert_eq!(r.corrections, vec![request(wid(1), wanted)]);
    c.settle(outcome(wid(1), wanted, wanted, SettleStatus::Applied));

    // An unrelated tick once the first request is old enough.
    c.reconcile(
        &[seen(wid(1), rect(100, 0, 100, 100))],
        &none(),
        at(t0, 250),
    );
    c.reconcile(&[seen(wid(1), wanted)], &none(), at(t0, 255));

    c.plan_frames(&[place(wid(1), rect(500, 0, 100, 100)), place(wid(2), wanted)]);
    let observed = [seen(wid(1), wanted), seen(wid(2), rect(700, 0, 100, 100))];
    let r = c.reconcile(&observed, &none(), at(t0, 260));
    assert_eq!(r.corrections, vec![request(wid(1), rect(500, 0, 100, 100))]);
    assert_eq!(r.pending, vec![wid(2)]);
}

/// A clamp that explains the window only after the threshold from its first
/// request is a late client as well, as when the requested size lands late.
#[test]
fn a_clamp_that_lands_late_after_a_resend_is_marked_slow() {
    let t0 = Instant::now();
    let (wanted, clamped) = (rect(300, 0, 100, 100), rect(300, 0, 80, 100));
    let mut c = conciliator();
    c.plan_frames(&[place(wid(1), wanted)]);
    c.reconcile(&[seen(wid(1), rect(100, 0, 100, 100))], &none(), t0);
    c.settle(outcome(wid(1), wanted, clamped, SettleStatus::Clamped));
    let r = c.reconcile(&[seen(wid(1), rect(100, 0, 100, 100))], &none(), at(t0, 10));
    assert_eq!(r.corrections, vec![request(wid(1), wanted)]);
    c.settle(outcome(wid(1), wanted, clamped, SettleStatus::Clamped));

    let r = c.reconcile(&[seen(wid(1), clamped)], &none(), at(t0, 300));
    assert_eq!(r.explained.len(), 1);

    c.plan_frames(&[
        place(wid(1), rect(500, 0, 100, 100)),
        place(wid(2), clamped),
    ]);
    let observed = [seen(wid(1), clamped), seen(wid(2), rect(700, 0, 100, 100))];
    let r = c.reconcile(&observed, &none(), at(t0, 310));
    assert_eq!(r.corrections, vec![request(wid(1), rect(500, 0, 100, 100))]);
    assert_eq!(r.pending, vec![wid(2)]);
}

/// A clamp that explained the window ends its measure: a displacement soon
/// after is a new request, and landing 260 ms after the first one is only
/// 160 ms after the correction, so the window is not slow.
#[test]
fn a_quick_displacement_after_a_clamp_that_lands_in_time_is_not_slow() {
    let t0 = Instant::now();
    let (wanted, clamped) = (rect(300, 0, 100, 100), rect(300, 0, 80, 100));
    let mut c = conciliator();
    c.plan_frames(&[place(wid(1), wanted)]);
    c.reconcile(&[seen(wid(1), rect(100, 0, 100, 100))], &none(), t0);
    c.settle(outcome(wid(1), wanted, clamped, SettleStatus::Clamped));
    c.reconcile(&[seen(wid(1), clamped)], &none(), at(t0, 10));

    let r = c.reconcile(&[seen(wid(1), rect(350, 0, 80, 100))], &none(), at(t0, 100));
    assert_eq!(r.corrections, vec![request(wid(1), wanted)]);
    c.reconcile(&[seen(wid(1), wanted)], &none(), at(t0, 260));

    c.plan_frames(&[place(wid(1), rect(500, 0, 100, 100)), place(wid(2), wanted)]);
    let observed = [seen(wid(1), wanted), seen(wid(2), rect(700, 0, 100, 100))];
    let r = c.reconcile(&observed, &none(), at(t0, 270));
    assert_eq!(
        r.corrections,
        vec![
            request(wid(1), rect(500, 0, 100, 100)),
            request(wid(2), wanted)
        ]
    );
}

/// A displacement after a prompt answer is measured on its own: once the
/// correction lands, the window is judged again, and a later correction that
/// is still not applied long after it went out makes the window slow.
#[test]
fn a_window_displaced_once_is_judged_again_after_it_lands() {
    let t0 = Instant::now();
    let wanted = rect(300, 0, 100, 100);
    let mut c = conciliator();
    c.plan_frames(&[place(wid(1), wanted)]);
    c.reconcile(&[seen(wid(1), rect(100, 0, 100, 100))], &none(), t0);
    c.settle(outcome(wid(1), wanted, wanted, SettleStatus::Applied));

    // Displaced after the window applied promptly: corrected, and it lands.
    let r = c.reconcile(
        &[seen(wid(1), rect(500, 0, 100, 100))],
        &none(),
        at(t0, 300),
    );
    assert_eq!(r.corrections, vec![request(wid(1), wanted)]);
    c.reconcile(&[seen(wid(1), wanted)], &none(), at(t0, 310));

    // Much later it is displaced again and now freezes.
    let r = c.reconcile(
        &[seen(wid(1), rect(500, 0, 100, 100))],
        &none(),
        at(t0, 60_000),
    );
    assert_eq!(r.corrections, vec![request(wid(1), wanted)]);

    c.plan_frames(&[place(wid(1), wanted), place(wid(2), rect(500, 0, 100, 100))]);
    let observed = [
        seen(wid(1), rect(500, 0, 100, 100)),
        seen(wid(2), rect(900, 0, 100, 100)),
    ];
    let r = c.reconcile(&observed, &none(), at(t0, 60_300));
    assert_eq!(r.pending, vec![wid(1), wid(2)]);
}

/// A refusal that stood unchanged for a long stretch does not age the next
/// request: a divergence that ends the stretch is measured from its own first
/// request.
#[test]
fn a_divergence_after_a_stable_refusal_is_measured_from_its_own_request() {
    let t0 = Instant::now();
    let (wanted, held) = (rect(300, 0, 100, 100), rect(100, 0, 100, 100));
    let mut c = conciliator();
    c.plan_frames(&[place(wid(1), wanted)]);
    c.reconcile(&[seen(wid(1), held)], &none(), t0);
    c.settle(outcome(wid(1), wanted, wanted, SettleStatus::Applied));
    let r = c.reconcile(&[seen(wid(1), held)], &none(), at(t0, 10));
    assert_eq!(r.corrections, vec![request(wid(1), wanted)]);
    c.settle(outcome(wid(1), wanted, held, SettleStatus::Rejected));
    let r = c.reconcile(&[seen(wid(1), held)], &none(), at(t0, 20));
    assert_eq!(r.explained.len(), 1);

    // The user moves the window long after: a fresh correction goes out.
    let r = c.reconcile(
        &[seen(wid(1), rect(700, 0, 100, 100))],
        &none(),
        at(t0, 60_000),
    );
    assert_eq!(r.corrections, vec![request(wid(1), wanted)]);

    // 5 ms later the request is far too young to call the window slow.
    c.plan_frames(&[place(wid(1), wanted), place(wid(2), rect(700, 0, 100, 100))]);
    let observed = [
        seen(wid(1), rect(700, 0, 100, 100)),
        seen(wid(2), rect(1200, 0, 100, 100)),
    ];
    let r = c.reconcile(&observed, &none(), at(t0, 60_005));
    assert_eq!(r.corrections, vec![request(wid(2), rect(700, 0, 100, 100))]);
}

/// A resend does not restart the late-client measure while the first request
/// may still land, even when an explained refusal in between made the order
/// look stable for a moment.
#[test]
fn a_refusal_that_followed_a_resend_does_not_restart_the_measure() {
    let t0 = Instant::now();
    let (wanted, old) = (rect(300, 0, 100, 100), rect(100, 0, 100, 100));
    let mut c = conciliator();
    c.plan_frames(&[place(wid(1), wanted)]);
    c.reconcile(&[seen(wid(1), old)], &none(), t0);
    c.settle(outcome(wid(1), wanted, wanted, SettleStatus::Applied));

    // Still at the old frame: the request is sent again, and refused.
    let r = c.reconcile(&[seen(wid(1), old)], &none(), at(t0, 10));
    assert_eq!(r.corrections, vec![request(wid(1), wanted)]);
    c.settle(outcome(wid(1), wanted, old, SettleStatus::Rejected));
    let r = c.reconcile(&[seen(wid(1), old)], &none(), at(t0, 20));
    assert_eq!(r.explained.len(), 1);

    // An intermediate frame appears: the first request is still landing.
    c.reconcile(
        &[seen(wid(1), rect(200, 0, 100, 100))],
        &none(),
        at(t0, 260),
    );
    // It lands 265 ms after the first request: the window is slow.
    c.reconcile(&[seen(wid(1), wanted)], &none(), at(t0, 265));

    // Displaced again, it still holds its space against a neighbour.
    c.plan_frames(&[place(wid(1), wanted), place(wid(2), rect(700, 0, 100, 100))]);
    let observed = [
        seen(wid(1), rect(700, 0, 100, 100)),
        seen(wid(2), rect(1200, 0, 100, 100)),
    ];
    let r = c.reconcile(&observed, &none(), at(t0, 270));
    assert_eq!(r.pending, vec![wid(2)]);
}

/// A window that stays at the frame it showed when the request went out, and
/// lands only later, is a late client: the answer it got does not make its
/// wait a displacement.
#[test]
fn an_answered_request_that_lands_after_the_threshold_without_a_move_marks_the_window_slow() {
    let t0 = Instant::now();
    let (wanted, old) = (rect(300, 0, 100, 100), rect(100, 0, 100, 100));
    let mut c = conciliator();
    c.plan_frames(&[place(wid(1), wanted)]);
    c.reconcile(&[seen(wid(1), old)], &none(), t0);
    c.settle(outcome(wid(1), wanted, wanted, SettleStatus::Applied));

    // Still at the old frame past the threshold: no move, so not a displacement.
    c.reconcile(&[seen(wid(1), old)], &none(), at(t0, 300));
    c.reconcile(&[seen(wid(1), wanted)], &none(), at(t0, 310));

    // Displaced again, it holds its space against a neighbour.
    c.plan_frames(&[place(wid(1), wanted), place(wid(2), rect(700, 0, 100, 100))]);
    let observed = [
        seen(wid(1), rect(700, 0, 100, 100)),
        seen(wid(2), rect(1200, 0, 100, 100)),
    ];
    let r = c.reconcile(&observed, &none(), at(t0, 320));
    assert_eq!(r.pending, vec![wid(2)]);
}
