// SPDX-License-Identifier: GPL-3.0-or-later
use std::time::{Duration, Instant};
use tessera_backend::operation::Clock;
use tessera_backend::timing::BackendTimings;
use tessera_backend::{BackendError, FrameExtents, GeometryOutcome, confirm::*};
use tessera_core::{geometry::Rect, layout::WindowId};

use std::cell::{Cell, RefCell};

use tessera_backend::facets::GeometryStatus;
use tessera_backend_test_support::FakeClock as TestClock;

fn rect(x: i32, width: u32) -> Rect {
    Rect::new(x, 0, width, 100).expect("fixture rect")
}

fn plain(frame: Rect) -> ObservedFrame {
    ObservedFrame {
        frame,
        extents: None,
    }
}

fn ledger() -> FrameRequestLedger {
    FrameRequestLedger::new(BackendTimings::DEFAULT, BackendTimings::DEFAULT.settle)
}

struct Reader {
    frame: Cell<Rect>,
    extents: Cell<Option<FrameExtents>>,
}

impl Reader {
    fn at(frame: Rect) -> Self {
        Self {
            frame: Cell::new(frame),
            extents: Cell::new(None),
        }
    }
}

impl FrameReader for Reader {
    fn read(&self, _: WindowId) -> Result<Option<ObservedFrame>, BackendError> {
        Ok(Some(ObservedFrame {
            frame: self.frame.get(),
            extents: self.extents.get(),
        }))
    }
}

#[derive(Default)]
struct Transport(RefCell<Vec<Rect>>);

impl FrameTransport for Transport {
    fn send(&self, _: WindowId, target: Rect) -> Result<FrameReply, BackendError> {
        self.0.borrow_mut().push(target);
        Ok(FrameReply::Sent)
    }
}

fn send(
    ledger: &mut FrameRequestLedger,
    transport: &Transport,
    target: Rect,
    before: Rect,
    now: Instant,
) -> Submission {
    request_frame(
        ledger,
        transport,
        WINDOW,
        target,
        plain(before),
        OnReplace::Coalesce,
        now,
    )
    .unwrap()
}

fn settle(
    ledger: &mut FrameRequestLedger,
    transport: &Transport,
    reader: &Reader,
    observation: &dyn Observation,
    signalled: &[WindowId],
    now: Instant,
) -> Vec<GeometryOutcome> {
    settle_pending(ledger, transport, reader, observation, signalled, now).unwrap()
}

fn poll() -> Reread {
    Reread {
        interval: BackendTimings::DEFAULT.reread_interval,
    }
}

#[test]
fn a_request_confirmed_by_the_reread_is_applied_and_leaves_the_ledger() {
    let clock = TestClock::new();
    let (mut ledger, transport) = (ledger(), Transport::default());
    let reader = Reader::at(rect(0, 100));
    send(
        &mut ledger,
        &transport,
        rect(10, 100),
        rect(0, 100),
        clock.now(),
    );
    assert_eq!(transport.0.borrow().as_slice(), [rect(10, 100)]);
    reader.frame.set(rect(10, 100));
    clock.advance(BackendTimings::DEFAULT.reread_interval);
    let settled = settle(&mut ledger, &transport, &reader, &poll(), &[], clock.now());
    assert_eq!(settled.len(), 1);
    assert_eq!(settled[0].status, GeometryStatus::Applied);
    assert!(!ledger.is_pending(WINDOW));
}

#[test]
fn nothing_is_read_before_the_observation_says_so_and_a_signal_reads_at_once() {
    let clock = TestClock::new();
    let (mut ledger, transport) = (ledger(), Transport::default());
    let reader = Reader::at(rect(10, 100));
    send(
        &mut ledger,
        &transport,
        rect(10, 100),
        rect(0, 100),
        clock.now(),
    );
    assert!(settle(&mut ledger, &transport, &reader, &Signal, &[], clock.now()).is_empty());
    assert!(
        ledger.is_pending(WINDOW),
        "a signal-driven request waits for its signal"
    );
    let settled = settle(
        &mut ledger,
        &transport,
        &reader,
        &Signal,
        &[WINDOW],
        clock.now(),
    );
    assert_eq!(settled[0].status, GeometryStatus::Applied);
    // A polling observation ignores a signal until its interval passes.
    send(
        &mut ledger,
        &transport,
        rect(20, 100),
        rect(10, 100),
        clock.now(),
    );
    reader.frame.set(rect(20, 100));
    assert!(
        settle(
            &mut ledger,
            &transport,
            &reader,
            &poll(),
            &[WINDOW],
            clock.now()
        )
        .is_empty()
    );
    assert_eq!(
        settle(
            &mut ledger,
            &transport,
            &reader,
            &Signal,
            &[WINDOW],
            clock.now()
        )
        .len(),
        1
    );
}

#[test]
fn a_window_that_stays_put_is_rejected_only_at_the_deadline_and_clamped_when_it_moved_elsewhere() {
    let clock = TestClock::new();
    let (mut ledger, transport) = (ledger(), Transport::default());
    let reader = Reader::at(rect(0, 100));
    send(
        &mut ledger,
        &transport,
        rect(10, 100),
        rect(0, 100),
        clock.now(),
    );
    clock.advance(BackendTimings::DEFAULT.settle - Duration::from_millis(1));
    assert!(settle(&mut ledger, &transport, &reader, &poll(), &[], clock.now()).is_empty());
    clock.advance(Duration::from_millis(1));
    let settled = settle(&mut ledger, &transport, &reader, &poll(), &[], clock.now());
    assert_eq!(settled[0].status, GeometryStatus::Rejected);

    let clamped = Reader::at(rect(5, 100));
    send(
        &mut ledger,
        &transport,
        rect(30, 100),
        rect(0, 100),
        clock.now(),
    );
    clock.advance(BackendTimings::DEFAULT.settle);
    let settled = settle(&mut ledger, &transport, &clamped, &poll(), &[], clock.now());
    assert_eq!(settled[0].status, GeometryStatus::Clamped);
    assert_eq!(settled[0].effective, rect(5, 100));
}

#[test]
fn a_clamp_seen_by_the_first_read_settles_at_once_only_where_the_ledger_accepts_it() {
    let clock = TestClock::new();
    let transport = Transport::default();
    let clamped = Reader::at(rect(5, 100));
    let mut accepting = ledger().accepting_first_read_clamp();
    send(
        &mut accepting,
        &transport,
        rect(30, 100),
        rect(0, 100),
        clock.now(),
    );
    let settled = settle(
        &mut accepting,
        &transport,
        &clamped,
        &Signal,
        &[WINDOW],
        clock.now(),
    );
    assert_eq!(settled.len(), 1, "the first read answers the clamp");
    assert_eq!(settled[0].status, GeometryStatus::Clamped);
    assert_eq!(settled[0].effective, rect(5, 100));
    assert!(!accepting.is_pending(WINDOW));

    let mut waiting = ledger();
    send(
        &mut waiting,
        &transport,
        rect(30, 100),
        rect(0, 100),
        clock.now(),
    );
    assert!(
        settle(
            &mut waiting,
            &transport,
            &clamped,
            &Signal,
            &[WINDOW],
            clock.now()
        )
        .is_empty(),
        "without the rule a clamp waits for the deadline"
    );
}

#[test]
fn a_write_never_applied_is_rejected_only_at_the_deadline_even_where_a_first_read_clamp_settles() {
    let clock = TestClock::new();
    let transport = Transport::default();
    let unmoved = Reader::at(rect(0, 100));
    let mut ledger = ledger().accepting_first_read_clamp();
    send(
        &mut ledger,
        &transport,
        rect(30, 100),
        rect(0, 100),
        clock.now(),
    );
    assert!(
        settle(
            &mut ledger,
            &transport,
            &unmoved,
            &Signal,
            &[WINDOW],
            clock.now()
        )
        .is_empty()
    );
    clock.advance(BackendTimings::DEFAULT.settle - Duration::from_millis(1));
    assert!(
        settle(
            &mut ledger,
            &transport,
            &unmoved,
            &Signal,
            &[WINDOW],
            clock.now()
        )
        .is_empty()
    );
    clock.advance(Duration::from_millis(1));
    let settled = settle(&mut ledger, &transport, &unmoved, &Signal, &[], clock.now());
    assert_eq!(settled.len(), 1);
    assert_eq!(settled[0].status, GeometryStatus::Rejected);
}

#[test]
fn a_replaced_request_is_answered_once_against_the_frame_read_at_the_replacement() {
    let clock = TestClock::new();
    let (mut ledger, transport) = (ledger(), Transport::default());
    let owed = |ledger: &mut FrameRequestLedger, target, before| {
        request_frame(
            ledger,
            &transport,
            WINDOW,
            target,
            plain(before),
            OnReplace::Confirm,
            clock.now(),
        )
        .unwrap()
    };
    owed(&mut ledger, rect(10, 100), rect(0, 100));
    owed(&mut ledger, rect(20, 100), rect(0, 100));
    let reader = Reader::at(rect(10, 100));
    let settled = settle(&mut ledger, &transport, &reader, &poll(), &[], clock.now());
    assert_eq!(settled.len(), 1, "only the replaced request is answered");
    assert_eq!(settled[0].requested, rect(10, 100));
    assert_eq!(
        settled[0].status,
        GeometryStatus::Rejected,
        "the window had not moved when the request was replaced"
    );
    assert!(ledger.is_pending(WINDOW), "the newer request still waits");
}

#[test]
fn an_identical_refused_request_is_suppressed_until_the_window_changes() {
    let clock = TestClock::new();
    let (mut ledger, transport) = (ledger(), Transport::default());
    let reader = Reader::at(rect(0, 100));
    send(
        &mut ledger,
        &transport,
        rect(10, 100),
        rect(0, 100),
        clock.now(),
    );
    clock.advance(BackendTimings::DEFAULT.settle);
    settle(&mut ledger, &transport, &reader, &poll(), &[], clock.now());
    let again = send(
        &mut ledger,
        &transport,
        rect(10, 100),
        rect(0, 100),
        clock.now(),
    );
    assert!(matches!(again, Submission::Answered(o) if o.status == GeometryStatus::Suppressed));
    assert_eq!(
        transport.0.borrow().len(),
        1,
        "the refused request was not sent again"
    );
    // The window moved meanwhile: the same target goes out again.
    let moved = send(
        &mut ledger,
        &transport,
        rect(10, 100),
        rect(3, 100),
        clock.now(),
    );
    assert_eq!(moved, Submission::Send);
}

#[test]
fn a_client_decorated_window_that_just_left_fullscreen_is_held_until_quiet_or_the_grace_ends() {
    let clock = TestClock::new();
    let t0 = clock.now();
    let timings = BackendTimings::DEFAULT;
    let (mut ledger, transport) = (ledger(), Transport::default());
    let reader = Reader::at(rect(0, 100));
    let zero = Some(FrameExtents::new(0, 0, 0, 0));
    reader.extents.set(zero);
    ledger.left_fullscreen(WINDOW, t0);
    let held = request_frame(
        &mut ledger,
        &transport,
        WINDOW,
        rect(10, 100),
        ObservedFrame {
            frame: rect(0, 100),
            extents: zero,
        },
        OnReplace::Coalesce,
        t0,
    )
    .unwrap();
    assert_eq!(held, Submission::Held);
    assert!(ledger.is_held(WINDOW) && ledger.is_pending(WINDOW));
    assert_eq!(ledger.next_deadline(t0), Some(t0 + timings.csd_hold));
    let early = t0 + Duration::from_millis(100);
    assert!(settle(&mut ledger, &transport, &reader, &poll(), &[], early).is_empty());
    assert!(ledger.is_held(WINDOW), "zero extents keep the request held");
    // Extents appeared and stayed quiet: released.
    let appeared = t0 + Duration::from_millis(110);
    reader.extents.set(Some(FrameExtents::new(8, 8, 8, 8)));
    ledger.extents_changed(WINDOW, reader.extents.get(), appeared);
    assert_eq!(
        ledger.next_deadline(appeared),
        Some(appeared + timings.csd_quiet)
    );
    assert!(settle(&mut ledger, &transport, &reader, &poll(), &[], appeared).is_empty());
    assert!(transport.0.borrow().is_empty(), "still moving: not sent");
    let quiet = appeared + timings.csd_quiet;
    assert!(settle(&mut ledger, &transport, &reader, &poll(), &[], quiet).is_empty());
    assert_eq!(transport.0.borrow().as_slice(), [rect(10, 100)]);
    assert!(!ledger.is_held(WINDOW) && ledger.is_pending(WINDOW));
    // A window the platform reports no extents for is never held.
    reader.extents.set(None);
    let free = send(&mut ledger, &transport, rect(20, 100), rect(0, 100), quiet);
    assert_eq!(free, Submission::Send);
    // A client that never settles is released at the grace limit.
    let again = quiet + Duration::from_secs(1);
    ledger.left_fullscreen(WINDOW, again);
    reader.extents.set(zero);
    let stuck = request_frame(
        &mut ledger,
        &transport,
        WINDOW,
        rect(30, 100),
        ObservedFrame {
            frame: rect(0, 100),
            extents: zero,
        },
        OnReplace::Coalesce,
        again,
    )
    .unwrap();
    assert_eq!(stuck, Submission::Held);
    settle(
        &mut ledger,
        &transport,
        &reader,
        &poll(),
        &[],
        again + timings.csd_hold,
    );
    assert_eq!(transport.0.borrow().last(), Some(&rect(30, 100)));
}

#[test]
fn a_failed_send_is_forgotten_and_never_reported_as_in_flight() {
    struct Failing;
    impl FrameTransport for Failing {
        fn send(&self, _: WindowId, _: Rect) -> Result<FrameReply, BackendError> {
            Err(BackendError::protocol(
                tessera_backend::BackendOperation::WindowMove,
                "refused",
            ))
        }
    }
    let clock = TestClock::new();
    let (mut ledger, transport) = (ledger(), Transport::default());
    let result = request_frame(
        &mut ledger,
        &Failing,
        WINDOW,
        rect(10, 100),
        plain(rect(0, 100)),
        OnReplace::Coalesce,
        clock.now(),
    );
    assert!(result.is_err());
    assert!(!ledger.is_pending(WINDOW));
    assert_eq!(ledger.next_deadline(clock.now()), None);
    // An earlier request survives a later send that failed.
    send(
        &mut ledger,
        &transport,
        rect(10, 100),
        rect(0, 100),
        clock.now(),
    );
    let result = request_frame(
        &mut ledger,
        &Failing,
        WINDOW,
        rect(20, 100),
        plain(rect(0, 100)),
        OnReplace::Confirm,
        clock.now(),
    );
    assert!(result.is_err());
    assert!(ledger.is_pending(WINDOW));
    assert!(!ledger.is_own_frame(WINDOW, rect(20, 100)));
}

#[test]
fn a_window_that_vanished_is_forgotten() {
    struct Gone;
    impl FrameReader for Gone {
        fn read(&self, _: WindowId) -> Result<Option<ObservedFrame>, BackendError> {
            Ok(None)
        }
    }
    let clock = TestClock::new();
    let (mut ledger, transport) = (ledger(), Transport::default());
    send(
        &mut ledger,
        &transport,
        rect(10, 100),
        rect(0, 100),
        clock.now(),
    );
    clock.advance(BackendTimings::DEFAULT.settle);
    assert!(
        settle_pending(&mut ledger, &transport, &Gone, &poll(), &[], clock.now())
            .unwrap()
            .is_empty()
    );
    assert!(!ledger.is_pending(WINDOW));
}

#[test]
fn a_confirmed_first_read_does_not_wait() {
    let clock = TestClock::new();
    let mut waits = Vec::new();
    let observed = reread_until(
        &clock,
        &BackendTimings::DEFAULT,
        |pause| {
            waits.push(pause);
            Ok(())
        },
        || Ok(Some(7_u32)),
    )
    .unwrap();
    assert_eq!(observed, Some(7));
    assert!(waits.is_empty(), "{waits:?}");
}

#[test]
fn a_later_confirmation_ends_the_wait_after_bounded_pauses() {
    let clock = TestClock::new();
    let (mut waits, mut reads) = (Vec::new(), 0_u32);
    let observed = reread_until(
        &clock,
        &BackendTimings::DEFAULT,
        |pause| {
            waits.push(pause);
            clock.advance(pause);
            Ok(())
        },
        || {
            reads += 1;
            Ok((reads == 4).then_some(9_u32))
        },
    )
    .unwrap();
    assert_eq!(observed, Some(9));
    assert_eq!(waits.len(), 3, "{waits:?}");
    assert!(
        waits
            .iter()
            .all(|pause| *pause <= BackendTimings::DEFAULT.reread_interval),
        "{waits:?}"
    );
}

#[test]
fn an_unconfirmed_request_gives_up_when_the_settle_budget_is_spent() {
    let clock = TestClock::new();
    let mut waited = Duration::ZERO;
    let observed = reread_until(
        &clock,
        &BackendTimings::DEFAULT,
        |pause| {
            waited += pause;
            clock.advance(pause);
            Ok(())
        },
        || Ok(None::<u32>),
    )
    .unwrap();
    assert_eq!(observed, None);
    assert_eq!(waited, BackendTimings::DEFAULT.settle);
}

const WINDOW: WindowId = WindowId::new(1);

// ── Signalled settlement: the daemon owns the deadline, the peer only reports ──────────────

fn resize_target() -> Rect {
    rect(10, 800)
}

/// A peer that answers each wait with the next scripted signal, or with nothing once the
/// script is spent; every wait that ends without a signal moves the clock to its `until`.
fn signals<'a, S: Copy>(
    clock: &'a TestClock,
    script: &'a [Option<S>],
) -> impl FnMut(Instant) -> Option<S> + 'a {
    let mut at = 0;
    move |until| {
        let next = script.get(at).copied().flatten();
        at += 1;
        if next.is_none() {
            clock.advance(until.saturating_duration_since(clock.now()));
        }
        next
    }
}

#[test]
fn an_authoritative_first_read_at_the_target_settles_without_waiting() {
    let clock = TestClock::new();
    let settled = settle_signalled_frame(
        &clock,
        &BackendTimings::DEFAULT,
        resize_target(),
        Some(rect(0, 400)),
        resize_target(),
        FirstRead::Authoritative,
        |_| panic!("no wait"),
    );
    assert_eq!(
        settled,
        SettledFrame {
            frame: resize_target(),
            signalled: false
        }
    );
}

/// A Wayland client commits a resize late: the first read is the old frame, the frame signal
/// that follows is the answer.
#[test]
fn a_delayed_commit_settles_on_its_frame_signal() {
    let clock = TestClock::new();
    let script = [Some(resize_target())];
    let settled = settle_signalled_frame(
        &clock,
        &BackendTimings::DEFAULT,
        resize_target(),
        Some(rect(0, 400)),
        rect(0, 400),
        FirstRead::Authoritative,
        signals(&clock, &script),
    );
    assert_eq!(
        settled,
        SettledFrame {
            frame: resize_target(),
            signalled: true
        }
    );
}

/// A compositor that reports the requested frame before the client reacted: the client's
/// correction during the quiet window is the effective frame, never the provisional match.
#[test]
fn a_correction_after_a_provisional_match_is_the_effective_frame() {
    let clock = TestClock::new();
    let corrected = rect(10, 900);
    // The synchronous signal of the write itself matches; then the client corrects it.
    let script = [Some(resize_target()), Some(corrected), None];
    let settled = settle_signalled_frame(
        &clock,
        &BackendTimings::DEFAULT,
        resize_target(),
        Some(rect(0, 400)),
        resize_target(),
        FirstRead::Provisional,
        signals(&clock, &script),
    );
    assert_eq!(
        settled,
        SettledFrame {
            frame: corrected,
            signalled: true
        }
    );
}

/// A provisional match nobody corrects is confirmed once the quiet window passes, well before
/// the frame deadline.
#[test]
fn a_provisional_match_left_alone_settles_after_the_quiet_window() {
    let clock = TestClock::new();
    let start = clock.now();
    let script = [None];
    let settled = settle_signalled_frame(
        &clock,
        &BackendTimings::DEFAULT,
        resize_target(),
        Some(rect(0, 400)),
        resize_target(),
        FirstRead::Provisional,
        signals(&clock, &script),
    );
    assert_eq!(settled.frame, resize_target());
    assert_eq!(clock.now() - start, BackendTimings::DEFAULT.settle);
}

/// A move alone is applied at once even where a resize read is provisional.
#[test]
fn a_provisional_move_settles_without_waiting() {
    let clock = TestClock::new();
    let moved = rect(10, 400);
    let settled = settle_signalled_frame(
        &clock,
        &BackendTimings::DEFAULT,
        moved,
        Some(rect(0, 400)),
        moved,
        FirstRead::Provisional,
        |_| panic!("no wait"),
    );
    assert_eq!(settled.frame, moved);
}

/// No signal ever comes: the last frame read is judged at the frame deadline.
#[test]
fn an_unanswered_frame_is_judged_as_it_stands_at_the_deadline() {
    let clock = TestClock::new();
    let start = clock.now();
    let script = [None];
    let settled = settle_signalled_frame(
        &clock,
        &BackendTimings::DEFAULT,
        resize_target(),
        Some(rect(0, 400)),
        rect(0, 400),
        FirstRead::Authoritative,
        signals(&clock, &script),
    );
    assert_eq!(
        settled,
        SettledFrame {
            frame: rect(0, 400),
            signalled: false
        }
    );
    assert_eq!(clock.now() - start, BackendTimings::DEFAULT.frame_settle);
}

#[test]
fn a_state_confirmed_by_the_first_read_does_not_wait() {
    let clock = TestClock::new();
    let settled = settle_signalled(
        &clock,
        BackendTimings::DEFAULT.settle,
        Some(3_u32),
        |_| -> Option<u32> { panic!("no wait") },
        Some,
    );
    assert_eq!(settled, Some(3));
}

/// Signals that do not confirm are skipped; the confirming one ends the wait.
#[test]
fn a_state_settles_on_the_first_confirming_signal() {
    let clock = TestClock::new();
    let script = [Some(1_u32), Some(2), Some(5)];
    let settled = settle_signalled(
        &clock,
        BackendTimings::DEFAULT.settle,
        None,
        signals(&clock, &script),
        |seen| (seen == 2).then_some(seen),
    );
    assert_eq!(settled, Some(2));
}

#[test]
fn a_state_without_a_confirming_signal_is_unconfirmed_at_the_deadline() {
    let clock = TestClock::new();
    let start = clock.now();
    let script = [Some(1_u32), None];
    let settled = settle_signalled(
        &clock,
        BackendTimings::DEFAULT.settle,
        None,
        signals(&clock, &script),
        |seen| (seen == 2).then_some(seen),
    );
    assert_eq!(settled, None);
    assert_eq!(clock.now() - start, BackendTimings::DEFAULT.settle);
}

#[test]
fn provisional_resize_waits_for_quiet_before_confirming_a_match() {
    let clock = TestClock::new();
    let timings = BackendTimings::DEFAULT;
    let mut ledger =
        FrameRequestLedger::new(timings, timings.frame_settle).with_provisional_first_read();
    let transport = Transport::default();
    let target = rect(0, 200);
    let reader = Reader::at(target);
    send(&mut ledger, &transport, target, rect(0, 100), clock.now());
    ledger.observe_first_reply(WINDOW, target, clock.now());
    assert!(
        settle(
            &mut ledger,
            &transport,
            &reader,
            &Signal,
            &[WINDOW],
            clock.now()
        )
        .is_empty()
    );
    assert_eq!(
        ledger.next_deadline(clock.now()),
        Some(clock.now() + timings.settle)
    );
    clock.advance(timings.settle);
    let outcomes = settle(&mut ledger, &transport, &reader, &Signal, &[], clock.now());
    assert_eq!(outcomes.len(), 1);
    assert_eq!(outcomes[0].status, GeometryStatus::Applied);
}

#[test]
fn provisional_match_followed_by_correction_waits_for_frame_deadline() {
    let clock = TestClock::new();
    let timings = BackendTimings::DEFAULT;
    let mut ledger =
        FrameRequestLedger::new(timings, timings.frame_settle).with_provisional_first_read();
    let transport = Transport::default();
    let target = rect(0, 200);
    let corrected = rect(0, 180);
    let reader = Reader::at(target);
    send(&mut ledger, &transport, target, rect(0, 100), clock.now());
    ledger.observe_first_reply(WINDOW, target, clock.now());
    assert!(
        settle(
            &mut ledger,
            &transport,
            &reader,
            &Signal,
            &[WINDOW],
            clock.now()
        )
        .is_empty()
    );
    reader.frame.set(corrected);
    assert!(
        settle(
            &mut ledger,
            &transport,
            &reader,
            &Signal,
            &[WINDOW],
            clock.now()
        )
        .is_empty()
    );
    assert_eq!(
        ledger.next_deadline(clock.now()),
        Some(clock.now() + timings.frame_settle)
    );
    clock.advance(timings.frame_settle);
    let outcomes = settle(&mut ledger, &transport, &reader, &Signal, &[], clock.now());
    assert_eq!(outcomes.len(), 1);
    assert_eq!(
        (outcomes[0].effective, outcomes[0].status),
        (corrected, GeometryStatus::Clamped)
    );
}

#[test]
fn a_matching_signal_without_a_first_reply_settles_immediately() {
    let clock = TestClock::new();
    let timings = BackendTimings::DEFAULT;
    let mut ledger =
        FrameRequestLedger::new(timings, timings.frame_settle).with_provisional_first_read();
    let transport = Transport::default();
    let target = rect(0, 200);
    let reader = Reader::at(target);
    send(&mut ledger, &transport, target, rect(0, 100), clock.now());
    let outcomes = settle(
        &mut ledger,
        &transport,
        &reader,
        &Signal,
        &[WINDOW],
        clock.now(),
    );
    assert_eq!(outcomes.len(), 1);
    assert_eq!(outcomes[0].status, GeometryStatus::Applied);
}

#[test]
fn a_matching_first_reply_to_a_move_is_available_without_another_signal() {
    let clock = TestClock::new();
    let timings = BackendTimings::DEFAULT;
    let mut ledger =
        FrameRequestLedger::new(timings, timings.frame_settle).with_provisional_first_read();
    let transport = Transport::default();
    let target = rect(10, 100);
    let reader = Reader::at(target);
    send(&mut ledger, &transport, target, rect(0, 100), clock.now());
    ledger.observe_first_reply(WINDOW, target, clock.now());
    let outcomes = settle(&mut ledger, &transport, &reader, &Signal, &[], clock.now());
    assert_eq!(outcomes.len(), 1);
    assert_eq!(outcomes[0].status, GeometryStatus::Applied);
}
