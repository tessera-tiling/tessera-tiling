// SPDX-License-Identifier: GPL-3.0-or-later
//! The frame-request ledger against the behavior the x11 `GeometryController` is pinned to.
//!
//! Every engine assertion of x11's `settle_tests.rs` and `drain_tests.rs` is ported here over the
//! contract's own pieces: a fake clock, a scripted frame reader and transport, the `DragTracker`
//! and the lifecycle events. A name marks the x11 test a case ports (`settle_*`, `drain_*`,
//! `controller_*`); the `replacement_*` cases pin the controller behavior no x11 test asserts.

use std::cell::RefCell;
use std::collections::HashMap;
use std::time::{Duration, Instant};

use tessera_backend::confirm::{
    FrameReader, FrameRequestLedger, FrameTransport, ObservedFrame, OnReplace, Reread, Submission,
    request_frame, settle_pending,
};
use tessera_backend::operation::Clock;
use tessera_backend::timing::BackendTimings;
use tessera_backend::{
    BackendError, BackendEvent, BackendOperation, DragTracker, FrameExtents, GeometryOutcome,
    GeometryStatus,
};
use tessera_backend_test_support::FakeClock;
use tessera_core::geometry::Rect;
use tessera_core::layout::WindowId;

const TIMINGS: BackendTimings = BackendTimings::DEFAULT;

fn rect(x: i32, y: i32, width: u32, height: u32) -> Rect {
    Rect::new(x, y, width, height).expect("fixture rect")
}

fn win(n: u64) -> WindowId {
    WindowId::new(n)
}

/// The tile every x11 case asks for.
fn tile() -> Rect {
    rect(10, 10, 500, 400)
}

/// A client of 400x300 at the origin, the frame the scripted x11 server reports.
fn client() -> Rect {
    rect(0, 0, 400, 300)
}

/// What the scripted platform does when a window is read.
#[derive(Clone, Copy)]
enum Fault {
    Gone,
    Malformed,
    Refused,
}

#[derive(Default)]
struct Platform {
    frames: RefCell<HashMap<WindowId, Rect>>,
    extents: RefCell<HashMap<WindowId, FrameExtents>>,
    faults: RefCell<HashMap<WindowId, Fault>>,
    sent: RefCell<Vec<(WindowId, Rect)>>,
    refuse_sends: RefCell<bool>,
}

impl Platform {
    fn seen(&self, window: WindowId) -> Result<Option<ObservedFrame>, BackendError> {
        match self.faults.borrow().get(&window) {
            Some(Fault::Gone) => return Ok(None),
            Some(Fault::Malformed) => {
                return Err(BackendError::malformed(
                    "frame extents",
                    "two items instead of four",
                ));
            }
            Some(Fault::Refused) => {
                return Err(BackendError::protocol(
                    BackendOperation::WindowMove,
                    "the property read was refused",
                ));
            }
            None => {}
        }
        Ok(Some(ObservedFrame {
            frame: self
                .frames
                .borrow()
                .get(&window)
                .copied()
                .unwrap_or_else(client),
            extents: self.extents.borrow().get(&window).copied(),
        }))
    }

    fn sent_to(&self, window: WindowId) -> Vec<Rect> {
        self.sent
            .borrow()
            .iter()
            .filter(|(sent, _)| *sent == window)
            .map(|&(_, target)| target)
            .collect()
    }
}

impl FrameTransport for Platform {
    fn send(
        &self,
        window: WindowId,
        target: Rect,
    ) -> Result<tessera_backend::confirm::FrameReply, BackendError> {
        if *self.refuse_sends.borrow() {
            return Err(BackendError::protocol(
                BackendOperation::WindowMove,
                "the request was refused",
            ));
        }
        self.sent.borrow_mut().push((window, target));
        Ok(tessera_backend::confirm::FrameReply::Sent)
    }
}

impl FrameReader for Platform {
    fn read(&self, window: WindowId) -> Result<Option<ObservedFrame>, BackendError> {
        self.seen(window)
    }
}

/// A backend loop: the ledger, the platform it drives and the clock it never sleeps on.
struct Rig {
    clock: FakeClock,
    ledger: FrameRequestLedger,
    platform: Platform,
}

impl Rig {
    fn new() -> Self {
        Self {
            clock: FakeClock::new(),
            ledger: FrameRequestLedger::new(TIMINGS, TIMINGS.settle),
            platform: Platform::default(),
        }
    }

    fn now(&self) -> Instant {
        self.clock.now()
    }

    fn advance(&self, by: Duration) {
        self.clock.advance(by);
    }

    /// A frame request, judged against what the platform shows of the window now.
    fn ask(&mut self, window: WindowId, target: Rect, on_replace: OnReplace) -> Submission {
        let seen = self
            .platform
            .seen(window)
            .expect("the window is readable when it is asked for")
            .expect("the window exists when it is asked for");
        request_frame(
            &mut self.ledger,
            &self.platform,
            window,
            target,
            seen,
            on_replace,
            self.clock.now(),
        )
        .expect("the platform accepts the request")
    }

    fn submit(&mut self, window: WindowId, target: Rect) -> Submission {
        self.ask(window, target, OnReplace::Coalesce)
    }

    /// One round that reads every window at every call, as the x11 drain does.
    fn settle(&mut self) -> Result<Vec<GeometryOutcome>, BackendError> {
        settle_pending(
            &mut self.ledger,
            &self.platform,
            &self.platform,
            &Reread {
                interval: Duration::ZERO,
            },
            &[],
            self.clock.now(),
        )
    }

    fn settled(&mut self) -> Vec<GeometryOutcome> {
        self.settle().expect("the round succeeds")
    }

    /// A window that just left fullscreen and whose client has not published its extents yet.
    fn left_fullscreen_with_zero_extents(&mut self, window: WindowId) {
        self.platform
            .extents
            .borrow_mut()
            .insert(window, FrameExtents::new(0, 0, 0, 0));
        self.ledger.left_fullscreen(window, self.clock.now());
    }

    /// The client republishes its extents (and the frame that goes with them).
    fn publish_extents(&mut self, window: WindowId, side: u32, frame: Rect) {
        let extents = FrameExtents::new(side, side, side, side);
        self.platform.extents.borrow_mut().insert(window, extents);
        self.platform.frames.borrow_mut().insert(window, frame);
        self.ledger
            .extents_changed(window, Some(extents), self.clock.now());
    }

    fn past_deadline(&self) {
        self.advance(TIMINGS.settle + Duration::from_millis(20));
    }

    fn past_quiet(&self) {
        self.advance(TIMINGS.csd_quiet + Duration::from_millis(20));
    }
}

fn windows(outcomes: &[GeometryOutcome]) -> Vec<WindowId> {
    outcomes.iter().map(|outcome| outcome.window).collect()
}

/// A window the user holds with the pointer, as the contract drag tracker decides it.
fn drag_holding(window: WindowId, frame: Rect) -> DragTracker {
    let frames = HashMap::from([(window, frame)]);
    let mut drag = DragTracker::default();
    drag.press(Some((100, 100)), &frames);
    drag.external_change(window, Some(frame), frame);
    drag.poll(true, || Some((100, 100)), &frames, Instant::now());
    assert_eq!(drag.held_window(), Some(window), "the fixture drag holds");
    drag
}

// ---------------------------------------------------------------------------------------------
// settle_tests.rs
// ---------------------------------------------------------------------------------------------

#[test]
fn settle_a_window_gone_while_its_frame_settles_does_not_cost_the_others_their_outcome() {
    let (gone, kept) = (win(0x0060_0005), win(0x0060_0006));
    let mut rig = Rig::new();
    for window in [gone, kept] {
        assert_eq!(
            rig.submit(window, tile()),
            Submission::Send,
            "the request awaits the window manager"
        );
    }
    // One client is destroyed before the window manager answered; the other never moves, so
    // its settle deadline reports it.
    rig.platform.faults.borrow_mut().insert(gone, Fault::Gone);
    rig.past_deadline();

    let settled = rig.settled();

    assert_eq!(windows(&settled), vec![kept]);
    assert!(
        !rig.ledger.is_pending(gone),
        "the vanished window's request is forgotten"
    );
}

#[test]
fn settle_a_malformed_frame_read_does_not_cost_the_others_their_outcome() {
    let (malformed, kept) = (win(0x0060_0007), win(0x0060_0008));
    let mut rig = Rig::new();
    for window in [malformed, kept] {
        rig.submit(window, tile());
    }
    // The client rewrites its extents with two items instead of four.
    rig.platform
        .faults
        .borrow_mut()
        .insert(malformed, Fault::Malformed);
    rig.past_deadline();

    let settled = rig.settled();

    assert_eq!(windows(&settled), vec![kept]);
    assert!(
        !rig.ledger.is_pending(malformed),
        "the unreadable window's request is forgotten"
    );
}

/// A frame read the platform refuses with a refusal other than a vanished window is not a gone
/// window: the settle reports it instead of losing the request in flight.
#[test]
fn settle_a_refused_frame_read_is_reported() {
    let window = win(0x0060_000f);
    let mut rig = Rig::new();
    rig.submit(window, tile());
    rig.platform
        .faults
        .borrow_mut()
        .insert(window, Fault::Refused);
    rig.past_deadline();

    let settled = rig.settle();

    assert!(
        matches!(settled, Err(BackendError::Protocol { .. })),
        "{settled:?}"
    );
    assert!(
        rig.ledger.is_pending(window),
        "the request stays in flight after a refused read"
    );
    rig.platform.faults.borrow_mut().clear();
    assert_eq!(
        windows(&rig.settled()),
        vec![window],
        "the next round answers it"
    );
}

/// A client's property change reaches the ledger as `forget_refusal` between the submit and the
/// settle. It invalidates the remembered refusal only: the request in flight is still answered.
#[test]
fn settle_a_property_change_while_a_request_is_in_flight_does_not_cost_its_outcome() {
    let window = win(0x0060_000a);
    let mut rig = Rig::new();
    assert_eq!(
        rig.submit(window, tile()),
        Submission::Send,
        "the request awaits the window manager"
    );
    // The window never moves, so the settle deadline reports it.
    rig.past_deadline();
    rig.ledger.forget_refusal(window);

    let answers = rig.settled();

    assert_eq!(
        answers.len(),
        1,
        "the request is answered once: {answers:?}"
    );
    assert_eq!(answers[0].window, window);
    assert_eq!(answers[0].requested, tile());
    assert_eq!(answers[0].status, GeometryStatus::Rejected);
    assert!(
        !rig.ledger.is_pending(window),
        "the answered request is no longer in flight"
    );
}

/// When a request is rejected, an identical follow-up is suppressed to avoid redundant round
/// trips. A property change of the client (for example an unmaximize) invalidates that memory,
/// so the identical request can be submitted again.
#[test]
fn settle_a_property_change_clears_the_remembered_rejection_for_resubmission() {
    let window = win(0x0060_000d);
    let mut rig = Rig::new();
    assert_eq!(rig.submit(window, tile()), Submission::Send);

    // Let the request reach its settle deadline and settle to Rejected.
    rig.past_deadline();
    let settled = rig.settled();
    assert_eq!(settled.len(), 1);
    assert_eq!(settled[0].status, GeometryStatus::Rejected);

    // Immediate identical resubmit is suppressed.
    let suppressed = rig.submit(window, tile());
    assert!(
        matches!(suppressed, Submission::Answered(outcome) if outcome.status == GeometryStatus::Suppressed),
        "identical resubmit must be suppressed while rejection is remembered: {suppressed:?}"
    );

    // A property change arrives (the client handles an unmaximize).
    rig.ledger.forget_refusal(window);

    // The rejection is forgotten: the identical request is in flight again, not suppressed.
    let resubmit = rig.submit(window, tile());
    assert_eq!(
        resubmit,
        Submission::Send,
        "after the property change the request must be in flight again: {resubmit:?}"
    );
    assert!(
        rig.ledger.is_pending(window),
        "the request is pending again"
    );
}

/// A request for a client-decorated window that just left fullscreen is held because its extents
/// read as zero. When the client republishes them and the restored geometry already matches the
/// tile, the settle emits exactly one `Applied` answer and clears the pending state.
#[test]
fn settle_a_held_csd_request_that_becomes_satisfied_on_extents_change_emits_applied_completion() {
    let window = win(0x0060_000e);
    // The target that the republished extents satisfy.
    let target = rect(20, 20, 360, 260);
    let mut rig = Rig::new();
    rig.left_fullscreen_with_zero_extents(window);

    assert_eq!(
        rig.submit(window, target),
        Submission::Held,
        "request must be held, awaiting extents"
    );
    assert!(
        rig.ledger.is_pending(window),
        "window must report is_pending while held"
    );
    assert!(
        rig.ledger.is_held(window),
        "window must report is_held while held"
    );
    assert!(
        rig.platform.sent.borrow().is_empty(),
        "the held request must not be sent prematurely before extents republish"
    );

    // A `_NET_FRAME_EXTENTS` notify can arrive before the client's own extents: the ledger is
    // told the (still zero) value and keeps holding.
    rig.ledger
        .extents_changed(window, Some(FrameExtents::new(0, 0, 0, 0)), rig.now());
    let events_net = rig.settled();
    assert!(
        events_net.is_empty(),
        "must not release a held request while extents are still zero: {events_net:?}"
    );
    assert!(
        rig.ledger.is_pending(window),
        "request must remain held after the notify"
    );
    assert!(
        rig.platform.sent.borrow().is_empty(),
        "must not send the frame request while extents are zero"
    );

    // The client republishes its extents (20 on each side) and the window is on the tile.
    rig.publish_extents(window, 20, target);

    // The extents just changed, so the request is still held until they have been quiet.
    let early = rig.settled();
    assert!(
        early.is_empty(),
        "a request must not complete while the extents are still changing: {early:?}"
    );
    rig.past_quiet();
    let events = rig.settled();

    let answers: Vec<_> = events.iter().filter(|o| o.window == window).collect();
    assert_eq!(
        answers.len(),
        1,
        "must emit exactly one completion for the held request: {events:?}"
    );
    assert_eq!(answers[0].requested, target);
    assert_eq!(answers[0].effective, target);
    assert_eq!(answers[0].status, GeometryStatus::Applied);
    assert!(
        !rig.ledger.is_pending(window),
        "the satisfied request must no longer be pending"
    );
    assert!(
        rig.platform.sent.borrow().is_empty(),
        "a window already on the tile is not written"
    );
}

/// A held request that is due while the user drags its window is answered `Suppressed` rather
/// than repositioning the window out from under the cursor.
#[test]
fn settle_a_held_csd_request_is_suppressed_if_window_is_dragged_when_extents_arrive() {
    let window = win(0x0060_000f);
    let target = rect(20, 20, 360, 260);
    let mut rig = Rig::new();
    rig.left_fullscreen_with_zero_extents(window);
    assert_eq!(rig.submit(window, target), Submission::Held);
    assert!(rig.ledger.is_held(window));

    // While the request is held, the user starts dragging the window.
    let drag = drag_holding(window, client());
    rig.ledger.set_dragged(drag.held_window());
    rig.platform.sent.borrow_mut().clear();

    // The client republishes its extents; the next round reads them fresh.
    let extents = FrameExtents::new(20, 20, 20, 20);
    rig.platform.extents.borrow_mut().insert(window, extents);
    rig.platform.frames.borrow_mut().insert(window, target);

    let events = rig.settled();

    assert!(
        rig.platform.sent.borrow().is_empty(),
        "the held request must not be sent to reposition a dragged window"
    );
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].window, window);
    assert_eq!(events[0].requested, target);
    assert_eq!(events[0].status, GeometryStatus::Suppressed);
    assert!(!rig.ledger.is_pending(window));
}

/// If reading the frame fails transitively (a malformed read), the held request is preserved
/// rather than forgotten.
#[test]
fn settle_a_held_csd_request_is_preserved_when_outer_frame_read_fails_transitively() {
    let window = win(0x0060_0010);
    let target = rect(20, 20, 360, 260);
    let mut rig = Rig::new();
    rig.left_fullscreen_with_zero_extents(window);
    assert_eq!(rig.submit(window, target), Submission::Held);
    assert!(rig.ledger.is_held(window));

    // The client republishes its extents, but the platform answers a malformed frame read.
    rig.platform
        .extents
        .borrow_mut()
        .insert(window, FrameExtents::new(20, 20, 20, 20));
    rig.platform.frames.borrow_mut().insert(window, target);
    rig.platform
        .faults
        .borrow_mut()
        .insert(window, Fault::Malformed);

    let events = rig.settled();

    // No completion is emitted because the read failed transitively.
    assert!(
        events.is_empty(),
        "must not emit completion when the frame read fails transitively"
    );
    // The held request is preserved: still pending and held.
    assert!(
        rig.ledger.is_held(window),
        "held request must be preserved after a transient failure"
    );
    assert!(
        rig.ledger.is_pending(window),
        "request must remain pending after a transient failure"
    );

    // A valid read returns: the next round succeeds.
    rig.platform.faults.borrow_mut().clear();
    let events2 = rig.settled();
    assert_eq!(events2.len(), 1);
    assert_eq!(events2[0].status, GeometryStatus::Applied);
    assert!(!rig.ledger.is_pending(window));
}

/// A toolkit animates its shadow back in after a fullscreen leave and republishes its extents at
/// every frame. A request held until the extents are merely non-zero is encoded for one step and
/// lands off the tile at the next, which reads as a refusal. The request must wait until the
/// extents stop changing, and then go out.
#[test]
fn settle_a_held_csd_request_waits_until_the_extents_stop_changing() {
    let window = win(0x0060_0011);
    let target = rect(20, 20, 360, 260);
    let mut rig = Rig::new();
    rig.left_fullscreen_with_zero_extents(window);
    assert_eq!(rig.submit(window, target), Submission::Held);
    assert!(rig.ledger.is_held(window));

    // The animation: each step is non-zero, none is final.
    for step in [10_u32, 14, 19] {
        rig.publish_extents(window, step, client());
        rig.settled();
        assert!(
            rig.ledger.is_held(window),
            "extents still moving ({step}): the request must stay held"
        );
        assert!(
            rig.platform.sent.borrow().is_empty(),
            "a request encoded for the animation step {step} must not be sent"
        );
    }
    // The animation ends: a quiet period later the request goes out.
    rig.past_quiet();
    rig.settled();
    assert_eq!(
        rig.platform.sent_to(window),
        vec![target],
        "the request is sent once the extents are steady"
    );
    assert!(!rig.ledger.is_held(window));
}

/// The button is already down when our own request reaches the window manager (the user grabbed
/// one window while a layout action tiled the others). The change that applies the request is
/// not the user's drag: the drag belongs to the window the pointer really moves.
#[test]
fn settle_a_configure_applying_our_own_request_is_not_the_users_drag() {
    let (tiled, grabbed) = (win(0x0060_0011), win(0x0060_0012));
    let mut rig = Rig::new();
    assert_eq!(rig.submit(tiled, tile()), Submission::Send);

    // Both windows lie under the press.
    let frames = HashMap::from([(tiled, client()), (grabbed, client())]);
    let mut drag = DragTracker::default();
    drag.press(Some((399, 100)), &frames);
    let heard = |drag: &mut DragTracker, window: WindowId, previous: Rect, frame: Rect| {
        // What an adapter does with a frame change it hears of: only a frame nobody asked for
        // is a candidate for what the pointer drags.
        if !rig.ledger.is_own_frame(window, frame) {
            drag.external_change(window, Some(previous), frame);
        }
    };

    // The window manager applies our request: the button is down, but the frame is the one we
    // asked for.
    heard(&mut drag, tiled, client(), tile());
    drag.poll(true, || Some((100, 100)), &frames, Instant::now());
    assert_eq!(drag.held_window(), None, "our own request started a drag");

    // The pointer moves the other window.
    let moved = rect(40, 28, 400, 300);
    heard(&mut drag, grabbed, client(), moved);
    drag.poll(true, || Some((100, 100)), &frames, Instant::now());
    assert_eq!(drag.held_window(), Some(grabbed));

    // The same change heard without the attribution is what the ledger prevents.
    let mut unfiltered = DragTracker::default();
    unfiltered.press(Some((399, 100)), &frames);
    unfiltered.external_change(tiled, Some(client()), tile());
    unfiltered.poll(true, || Some((100, 100)), &frames, Instant::now());
    assert_eq!(unfiltered.held_window(), Some(tiled));

    // The frame is ours after the request settled, a frame never asked for is not.
    assert!(rig.ledger.is_own_frame(tiled, tile()));
    assert!(!rig.ledger.is_own_frame(grabbed, moved));
    let client_area = rect(15, 39, 490, 366);
    assert!(
        !rig.ledger.is_own_frame(tiled, client_area),
        "the client area is never the frame asked for"
    );
}

// ---------------------------------------------------------------------------------------------
// drain_tests.rs
// ---------------------------------------------------------------------------------------------

#[test]
fn drain_submit_of_the_dragged_window_is_answered_suppressed_without_repositioning_it() {
    let window = win(0x0060_0009);
    let mut rig = Rig::new();
    // The scripted server reports a 400x300 client at the origin; the user drags it.
    let drag = drag_holding(window, client());
    rig.ledger.set_dragged(drag.held_window());

    let answer = rig.submit(window, tile());

    assert!(
        rig.platform.sent.borrow().is_empty(),
        "the held window is not repositioned"
    );
    let Submission::Answered(outcome) = answer else {
        panic!("the answer is a suppressed geometry outcome, got {answer:?}");
    };
    assert_eq!(outcome.window, window);
    assert_eq!(outcome.requested, tile());
    assert_eq!(outcome.status, GeometryStatus::Suppressed);
    assert_eq!(
        outcome.effective,
        client(),
        "the answer reports the frame the platform has"
    );
    assert!(
        rig.settled().is_empty(),
        "the request is answered exactly once"
    );
    assert!(!rig.ledger.is_pending(window));
}

// ---------------------------------------------------------------------------------------------
// controller unit tests
// ---------------------------------------------------------------------------------------------

/// The loop sleeps until a request reaches its settle deadline.
#[test]
fn controller_requests_in_flight_report_when_they_are_due() {
    let mut rig = Rig::new();
    let start = rig.now();
    assert_eq!(rig.ledger.next_deadline(start), None);
    rig.submit(win(7), rect(0, 0, 800, 600));
    assert_eq!(
        rig.ledger.next_deadline(start),
        Some(start + TIMINGS.settle)
    );
}

#[test]
fn controller_identical_pending_request_is_detected_without_redispatch() {
    let id = win(7);
    let target = rect(0, 0, 800, 600);
    let other = rect(0, 0, 900, 600);
    let mut rig = Rig::new();
    assert_eq!(rig.submit(id, target), Submission::Send);
    assert_eq!(
        rig.submit(id, target),
        Submission::Pending,
        "an identical request is already awaiting the window manager"
    );
    assert_eq!(rig.platform.sent_to(id), vec![target], "sent exactly once");
    assert_eq!(
        rig.submit(win(8), target),
        Submission::Send,
        "another window is its own request"
    );
    assert_eq!(rig.submit(id, other), Submission::Send);
}

// ---------------------------------------------------------------------------------------------
// controller behavior no x11 test asserts
// ---------------------------------------------------------------------------------------------

#[test]
fn replacement_a_replaced_request_is_answered_once_against_the_frame_read_at_the_replacement() {
    let window = win(1);
    let mut rig = Rig::new();
    assert_eq!(
        rig.ask(window, rect(10, 0, 100, 100), OnReplace::Confirm),
        Submission::Send
    );
    // The window moved elsewhere before the second request arrived.
    rig.platform
        .frames
        .borrow_mut()
        .insert(window, rect(4, 0, 100, 100));
    assert_eq!(
        rig.ask(window, rect(20, 0, 100, 100), OnReplace::Confirm),
        Submission::Send
    );
    // The first target is reached afterwards: that confirms nothing.
    rig.platform
        .frames
        .borrow_mut()
        .insert(window, rect(10, 0, 100, 100));

    let answered = rig.settled();

    assert_eq!(answered.len(), 1, "only the replaced request: {answered:?}");
    assert_eq!(answered[0].requested, rect(10, 0, 100, 100));
    assert_eq!(answered[0].effective, rect(4, 0, 100, 100));
    assert_eq!(answered[0].status, GeometryStatus::Clamped);
    assert!(
        rig.ledger.is_pending(window),
        "the newer request still waits"
    );
    assert!(
        rig.settled().is_empty(),
        "the replaced request is answered once"
    );
}

#[test]
fn replacement_a_replaced_request_nobody_was_promised_an_answer_for_is_not_answered() {
    let window = win(1);
    let mut rig = Rig::new();
    rig.submit(window, rect(10, 0, 100, 100));
    rig.submit(window, rect(20, 0, 100, 100));
    rig.platform
        .frames
        .borrow_mut()
        .insert(window, rect(20, 0, 100, 100));

    let settled = rig.settled();

    assert_eq!(settled.len(), 1);
    assert_eq!(settled[0].requested, rect(20, 0, 100, 100));
    assert_eq!(settled[0].status, GeometryStatus::Applied);
}

#[test]
fn replacement_an_identical_repeat_makes_an_in_flight_request_owe_its_answer() {
    let window = win(1);
    let mut rig = Rig::new();
    rig.submit(window, rect(10, 0, 100, 100));
    assert_eq!(
        rig.ask(window, rect(10, 0, 100, 100), OnReplace::Confirm),
        Submission::Pending
    );
    rig.submit(window, rect(20, 0, 100, 100));

    let answered = rig.settled();

    assert_eq!(answered.len(), 1);
    assert_eq!(answered[0].requested, rect(10, 0, 100, 100));
}

#[test]
fn replacement_older_answers_come_before_the_ones_that_settle_later() {
    let (replaced, settling) = (win(1), win(2));
    let mut rig = Rig::new();
    rig.ask(replaced, rect(10, 0, 100, 100), OnReplace::Confirm);
    rig.ask(replaced, rect(20, 0, 100, 100), OnReplace::Confirm);
    rig.submit(settling, rect(30, 0, 100, 100));
    rig.past_deadline();

    let answered = rig.settled();

    assert_eq!(
        answered
            .iter()
            .map(|outcome| (outcome.window, outcome.requested.x()))
            .collect::<Vec<_>>(),
        vec![(replaced, 10), (replaced, 20), (settling, 30)],
        "confirmations come in the order asked"
    );
}

#[test]
fn replacement_a_window_already_at_the_target_is_answered_applied_without_a_write() {
    let window = win(1);
    let mut rig = Rig::new();
    rig.platform
        .frames
        .borrow_mut()
        .insert(window, rect(10, 0, 100, 100));

    let answer = rig.submit(window, rect(10, 0, 100, 100));

    assert!(
        matches!(answer, Submission::Answered(outcome) if outcome.status == GeometryStatus::Applied)
    );
    assert!(rig.platform.sent.borrow().is_empty());
    assert!(!rig.ledger.is_pending(window));
}

#[test]
fn replacement_a_suppressed_request_does_not_disturb_the_one_in_flight() {
    let window = win(1);
    let mut rig = Rig::new();
    rig.submit(window, rect(10, 0, 100, 100));
    rig.past_deadline();
    assert_eq!(rig.settled().len(), 1, "the first request was refused");
    rig.submit(window, rect(20, 0, 100, 100));

    let again = rig.submit(window, rect(10, 0, 100, 100));

    assert!(matches!(again, Submission::Answered(_)));
    assert!(
        rig.ledger.is_pending(window),
        "the request in flight is untouched"
    );
}

#[test]
fn replacement_a_held_request_is_dropped_when_its_window_is_gone() {
    let window = win(1);
    let mut rig = Rig::new();
    rig.left_fullscreen_with_zero_extents(window);
    assert_eq!(rig.submit(window, rect(10, 0, 100, 100)), Submission::Held);
    rig.platform.faults.borrow_mut().insert(window, Fault::Gone);

    assert!(rig.settled().is_empty(), "a gone window has nothing to say");

    assert!(!rig.ledger.is_pending(window));
    assert_eq!(rig.ledger.next_deadline(rig.now()), None);
}

#[test]
fn replacement_a_disappeared_window_takes_its_request_refusal_and_answers_with_it() {
    let (gone, kept) = (win(1), win(2));
    let mut rig = Rig::new();
    rig.ask(gone, rect(10, 0, 100, 100), OnReplace::Confirm);
    rig.ask(gone, rect(20, 0, 100, 100), OnReplace::Confirm);
    rig.ask(kept, rect(10, 0, 100, 100), OnReplace::Confirm);
    rig.ask(kept, rect(20, 0, 100, 100), OnReplace::Confirm);

    rig.ledger.on_event(&BackendEvent::WindowDisappeared(gone));
    // Other events carry nothing the ledger keeps.
    rig.ledger.on_event(&BackendEvent::PointerEntered(kept));

    assert!(!rig.ledger.is_pending(gone));
    assert!(!rig.ledger.is_own_frame(gone, rect(20, 0, 100, 100)));
    assert_eq!(windows(&rig.settled()), vec![kept]);
}

#[test]
fn replacement_a_failed_read_keeps_every_request_and_every_unreturned_outcome() {
    let (broken, good) = (win(1), win(2));
    let mut rig = Rig::new();
    rig.submit(broken, rect(10, 0, 100, 100));
    rig.ask(good, rect(10, 0, 100, 100), OnReplace::Confirm);
    rig.ask(good, rect(20, 0, 100, 100), OnReplace::Confirm);
    rig.platform
        .faults
        .borrow_mut()
        .insert(broken, Fault::Refused);
    rig.past_deadline();

    assert!(rig.settle().is_err());
    assert!(rig.ledger.is_pending(broken));
    assert!(
        rig.ledger
            .next_deadline(rig.now())
            .is_some_and(|due| due <= rig.now()),
        "outcomes wait to be returned: the loop must not sleep"
    );

    rig.platform.faults.borrow_mut().clear();
    let answered = rig.settled();
    assert_eq!(
        answered
            .iter()
            .map(|outcome| (outcome.window, outcome.requested.x()))
            .collect::<Vec<_>>(),
        vec![(good, 10), (good, 20), (broken, 10)],
        "the replaced answer was kept and still leads the round"
    );
}

#[test]
fn replacement_a_failed_send_on_release_keeps_the_request_held() {
    let window = win(1);
    let mut rig = Rig::new();
    rig.left_fullscreen_with_zero_extents(window);
    assert_eq!(rig.submit(window, rect(10, 0, 100, 100)), Submission::Held);
    rig.advance(TIMINGS.csd_hold);
    *rig.platform.refuse_sends.borrow_mut() = true;

    assert!(rig.settle().is_err());
    assert!(rig.ledger.is_held(window));
    assert!(!rig.ledger.is_own_frame(window, rect(10, 0, 100, 100)));

    *rig.platform.refuse_sends.borrow_mut() = false;
    assert!(rig.settled().is_empty());
    assert_eq!(rig.platform.sent_to(window), vec![rect(10, 0, 100, 100)]);
    assert!(!rig.ledger.is_held(window) && rig.ledger.is_pending(window));
    assert!(rig.ledger.is_own_frame(window, rect(10, 0, 100, 100)));
}

#[test]
fn replacement_a_held_request_wakes_the_loop_at_its_quiet_instant_not_only_at_the_grace_limit() {
    let window = win(1);
    let mut rig = Rig::new();
    rig.left_fullscreen_with_zero_extents(window);
    let held_at = rig.now();
    assert_eq!(rig.submit(window, rect(10, 0, 100, 100)), Submission::Held);
    assert_eq!(
        rig.ledger.next_deadline(rig.now()),
        Some(held_at + TIMINGS.csd_hold)
    );
    rig.advance(Duration::from_millis(100));
    rig.publish_extents(window, 8, client());
    assert_eq!(
        rig.ledger.next_deadline(rig.now()),
        Some(rig.now() + TIMINGS.csd_quiet)
    );
}

#[test]
fn replacement_a_released_request_is_not_held_again_within_the_grace() {
    let window = win(1);
    let mut rig = Rig::new();
    rig.left_fullscreen_with_zero_extents(window);
    rig.submit(window, rect(10, 0, 100, 100));
    rig.advance(TIMINGS.csd_hold);
    rig.settled();
    assert_eq!(rig.platform.sent_to(window).len(), 1);

    // The extents still read zero, but this fullscreen leave was already dealt with.
    assert_eq!(rig.submit(window, rect(20, 0, 100, 100)), Submission::Send);
}
// ---------------------------------------------------------------------------------------------
// Reference traces for every confirmation outcome state
// ---------------------------------------------------------------------------------------------

/// A request whose target matches the effective frame on settle is confirmed `Applied` exactly
/// once: the ledger emits one outcome and forgets the entry.
#[test]
fn trace_confirmed_window_emits_exactly_one_applied_outcome() {
    let window = win(100);
    let mut rig = Rig::new();
    let target = tile();
    rig.platform.frames.borrow_mut().insert(window, client());
    assert_eq!(rig.submit(window, target), Submission::Send);
    rig.platform.frames.borrow_mut().insert(window, target);
    let outcomes = rig.settled();
    assert_eq!(outcomes.len(), 1);
    assert_eq!(outcomes[0].status, GeometryStatus::Applied);
    assert_eq!(outcomes[0].requested, target);
    assert_eq!(outcomes[0].effective, target);
    assert!(!rig.ledger.is_pending(window));
}

/// A request whose effective frame differs from both the target and the previous frame is
/// classified `Clamped`: the platform applied something, just not what was asked.
#[test]
fn trace_clamped_window_reports_different_effective_frame() {
    let window = win(101);
    let mut rig = Rig::new();
    let target = tile();
    let clamped = rect(10, 10, 480, 380);
    rig.platform.frames.borrow_mut().insert(window, client());
    assert_eq!(rig.submit(window, target), Submission::Send);
    rig.platform.frames.borrow_mut().insert(window, clamped);
    rig.past_deadline();
    let outcomes = rig.settled();
    assert_eq!(outcomes.len(), 1);
    assert_eq!(outcomes[0].status, GeometryStatus::Clamped);
    assert_eq!(outcomes[0].requested, target);
    assert_eq!(outcomes[0].effective, clamped);
}

/// A request that settles before the deadline with a frame matching neither the target nor the
/// previous is `Partial` only through the driver's judgment; the ledger itself classifies it
/// `Clamped`. This case pins the boundary: the ledger never invents `Partial`.
#[test]
fn trace_partial_is_a_driver_judgment_not_a_ledger_status() {
    let window = win(102);
    let mut rig = Rig::new();
    let target = tile();
    let partial = rect(10, 10, 490, 390);
    rig.platform.frames.borrow_mut().insert(window, client());
    assert_eq!(rig.submit(window, target), Submission::Send);
    rig.platform.frames.borrow_mut().insert(window, partial);
    rig.past_deadline();
    let outcomes = rig.settled();
    assert_eq!(outcomes.len(), 1);
    // The ledger classifies as Clamped; Partial is the driver's projection.
    assert_eq!(outcomes[0].status, GeometryStatus::Clamped);
    assert_eq!(outcomes[0].effective, partial);
}

/// A request whose effective frame equals the previous frame at the deadline is `Rejected`: the
/// platform ignored it entirely.
#[test]
fn trace_rejected_window_keeps_its_previous_frame_at_deadline() {
    let window = win(103);
    let mut rig = Rig::new();
    let target = tile();
    let before = client();
    rig.platform.frames.borrow_mut().insert(window, before);
    assert_eq!(rig.submit(window, target), Submission::Send);
    rig.past_deadline();
    let outcomes = rig.settled();
    assert_eq!(outcomes.len(), 1);
    assert_eq!(outcomes[0].status, GeometryStatus::Rejected);
    assert_eq!(outcomes[0].effective, before);
}

/// A request still in flight when the settle budget expires without any confirming read produces
/// no outcome yet: the entry remains pending until the next round or the window vanishes.
#[test]
fn trace_unconfirmed_request_stays_pending_without_outcome() {
    let window = win(104);
    let mut rig = Rig::new();
    let target = tile();
    rig.platform.frames.borrow_mut().insert(window, client());
    assert_eq!(rig.submit(window, target), Submission::Send);
    // No frame change, no deadline passage: the request is still in flight.
    let outcomes = rig.settled();
    assert!(outcomes.is_empty());
    assert!(rig.ledger.is_pending(window));
}

/// A held request whose window is dragged when extents arrive is answered `Suppressed` (the
/// contract name for cancelled-by-user-action): exactly one outcome, no send.
#[test]
fn trace_cancelled_by_drag_emits_suppressed_without_send() {
    let window = win(105);
    let mut rig = Rig::new();
    rig.left_fullscreen_with_zero_extents(window);
    assert_eq!(rig.submit(window, tile()), Submission::Held);
    rig.ledger.set_dragged(Some(window));
    rig.publish_extents(window, 4, client());
    rig.past_quiet();
    let outcomes = rig.settled();
    assert_eq!(outcomes.len(), 1);
    assert_eq!(outcomes[0].status, GeometryStatus::Suppressed);
    assert!(rig.platform.sent_to(window).is_empty());
}

/// A request replaced by a newer one before settlement: the old request is answered against the
/// frame read at replacement time, and the new request continues independently. Exactly two
/// outcomes total, each correlated to its own request.
#[test]
fn trace_superseded_request_is_answered_once_at_replacement_frame() {
    let window = win(106);
    let mut rig = Rig::new();
    let first = rect(10, 10, 400, 300);
    let second = rect(50, 50, 500, 400);
    rig.platform.frames.borrow_mut().insert(window, client());
    assert_eq!(rig.ask(window, first, OnReplace::Confirm), Submission::Send);
    // Replace before settle: the old request owes an answer.
    assert_eq!(
        rig.ask(window, second, OnReplace::Confirm),
        Submission::Send
    );
    // The replacement triggered an immediate outcome for the superseded request.
    let after_replace = rig.settled();
    assert_eq!(after_replace.len(), 1);
    assert_eq!(after_replace[0].requested, first);
    // Now settle the second request.
    rig.platform.frames.borrow_mut().insert(window, second);
    let after_settle = rig.settled();
    assert_eq!(after_settle.len(), 1);
    assert_eq!(after_settle[0].requested, second);
    assert_eq!(after_settle[0].status, GeometryStatus::Applied);
}

/// A window whose frame read returns `Malformed` during settle: the request is forgotten silently
/// (no outcome, no error propagation to other windows).
#[test]
fn trace_unreadable_window_is_forgotten_without_outcome_or_error() {
    let window = win(107);
    let other = win(108);
    let mut rig = Rig::new();
    let target = tile();
    rig.platform.frames.borrow_mut().insert(window, client());
    rig.platform.frames.borrow_mut().insert(other, client());
    assert_eq!(rig.submit(window, target), Submission::Send);
    assert_eq!(rig.submit(other, target), Submission::Send);
    rig.platform
        .faults
        .borrow_mut()
        .insert(window, Fault::Malformed);
    rig.platform.frames.borrow_mut().insert(other, target);
    let outcomes = rig.settled();
    // Only `other` produces an outcome; the malformed window is gone.
    assert_eq!(outcomes.len(), 1);
    assert_eq!(outcomes[0].window, other);
    assert!(!rig.ledger.is_pending(window));
}

/// A window that vanishes mid-request: its entry, refusal memory and unreturned outcomes are
/// cleared, and no other window loses its outcome.
#[test]
fn trace_vanished_window_clears_entry_and_refusal_without_affecting_others() {
    let window = win(109);
    let other = win(110);
    let mut rig = Rig::new();
    let target = tile();
    rig.platform.frames.borrow_mut().insert(window, client());
    rig.platform.frames.borrow_mut().insert(other, client());
    assert_eq!(rig.submit(window, target), Submission::Send);
    assert_eq!(rig.submit(other, target), Submission::Send);
    rig.ledger
        .on_event(&BackendEvent::WindowDisappeared(window));
    rig.platform.frames.borrow_mut().insert(other, target);
    let outcomes = rig.settled();
    assert_eq!(outcomes.len(), 1);
    assert_eq!(outcomes[0].window, other);
    assert!(!rig.ledger.is_pending(window));
}

/// Two requests for different windows in the same epoch each produce exactly one outcome:
/// exactly-once delivery across concurrent entries.
#[test]
fn trace_exactly_once_delivery_across_concurrent_windows_in_one_epoch() {
    let a = win(111);
    let b = win(112);
    let mut rig = Rig::new();
    let target_a = rect(10, 10, 400, 300);
    let target_b = rect(500, 0, 400, 300);
    rig.platform.frames.borrow_mut().insert(a, client());
    rig.platform.frames.borrow_mut().insert(b, client());
    assert_eq!(rig.submit(a, target_a), Submission::Send);
    assert_eq!(rig.submit(b, target_b), Submission::Send);
    rig.platform.frames.borrow_mut().insert(a, target_a);
    rig.platform.frames.borrow_mut().insert(b, target_b);
    let outcomes = rig.settled();
    assert_eq!(outcomes.len(), 2);
    let windows: Vec<WindowId> = outcomes.iter().map(|o| o.window).collect();
    assert!(windows.contains(&a));
    assert!(windows.contains(&b));
    assert!(outcomes.iter().all(|o| o.status == GeometryStatus::Applied));
}

/// A request replaced by a newer one is answered once, when it is replaced. The frame the older
/// request asked for, read afterwards, is a stale observation: it settles neither request. A
/// session restart reported in between keeps the newer request, which is answered once.
#[test]
fn trace_exactly_once_delivery_across_epochs() {
    let window = win(113);
    let mut rig = Rig::new();
    let older = rect(10, 10, 400, 300);
    let newer = rect(50, 50, 500, 400);
    rig.platform.frames.borrow_mut().insert(window, client());
    assert_eq!(rig.ask(window, older, OnReplace::Confirm), Submission::Send);
    assert_eq!(rig.ask(window, newer, OnReplace::Confirm), Submission::Send);

    let replaced = rig.settled();
    assert_eq!(
        replaced.len(),
        1,
        "the older request is answered once: {replaced:?}"
    );
    assert_eq!(replaced[0].requested, older);
    assert_eq!(replaced[0].effective, client());

    // The older target lands after the replacement: a stale observation.
    rig.platform.frames.borrow_mut().insert(window, older);
    assert!(
        rig.settled().is_empty(),
        "a stale observation settles nothing"
    );
    assert!(
        rig.ledger.is_pending(window),
        "the newer request still waits"
    );

    let epoch = tessera_core::handle::SessionEpoch::initial()
        .next_after(0)
        .expect("a next epoch");
    rig.ledger.on_event(&BackendEvent::SessionInvalidated {
        epoch,
        reason: tessera_backend::SessionInvalidation::SessionRestarted,
    });
    assert!(
        rig.settled().is_empty(),
        "the restart answers nothing twice"
    );

    rig.platform.frames.borrow_mut().insert(window, newer);
    let settled = rig.settled();
    assert_eq!(
        settled.len(),
        1,
        "the newer request is answered once: {settled:?}"
    );
    assert_eq!(settled[0].requested, newer);
    assert_eq!(settled[0].status, GeometryStatus::Applied);
    rig.past_deadline();
    assert!(rig.settled().is_empty(), "nothing is answered twice");
    assert!(!rig.ledger.is_pending(window));
}

// ---------------------------------------------------------------------------------------------
// Own changes: what the ledger answers an adapter that feeds the drag tracker
// ---------------------------------------------------------------------------------------------

/// The window manager answers our request with a frame clamped by size hints while the button is
/// down: whatever frame it answered with, the change is ours and starts no drag.
#[test]
fn clamped_answer_to_own_request_with_button_down_is_not_a_drag() {
    let window = win(0x0060_0021);
    let mut rig = Rig::new();
    let frames = HashMap::from([(window, client())]);
    let mut drag = DragTracker::default();
    drag.press(Some((399, 100)), &frames);
    assert_eq!(rig.submit(window, tile()), Submission::Send);

    // The clamped answer arrives while the request is in flight.
    let clamped = rect(10, 10, 480, 380);
    rig.platform.frames.borrow_mut().insert(window, clamped);
    rig.advance(Duration::from_millis(5));
    if !rig.ledger.is_own_change(window, clamped, rig.now()) {
        drag.external_change(window, Some(client()), clamped);
    }
    drag.poll(true, || Some((100, 100)), &frames, rig.now());
    rig.past_deadline();
    assert_eq!(rig.settled()[0].status, GeometryStatus::Clamped);
    assert_eq!(
        drag.held_window(),
        None,
        "the clamped answer started a drag"
    );
}

/// A client that commits the frame asked for only after the settle deadline: the exact frame
/// last sent is still ours.
#[test]
fn exact_late_landing_after_deadline_is_own() {
    let window = win(0x0060_0022);
    let mut rig = Rig::new();
    assert_eq!(rig.submit(window, tile()), Submission::Send);
    rig.past_deadline();
    rig.settled();
    assert!(!rig.ledger.is_pending(window));

    rig.advance(Duration::from_secs(5));
    assert!(rig.ledger.is_own_change(window, tile(), rig.now()));
}

/// After the settle deadline, a frame never asked for is the user's.
#[test]
fn different_frame_after_deadline_is_external() {
    let window = win(0x0060_0023);
    let mut rig = Rig::new();
    assert_eq!(rig.submit(window, tile()), Submission::Send);
    let dragged = rect(60, 40, 500, 400);
    assert!(
        rig.ledger.is_own_change(window, dragged, rig.now()),
        "in flight, every change is ours"
    );
    rig.past_deadline();
    rig.settled();

    assert!(!rig.ledger.is_own_change(window, dragged, rig.now()));
    assert!(
        !rig.ledger
            .is_own_change(win(0x0060_0024), dragged, rig.now())
    );
}
