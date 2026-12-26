// SPDX-License-Identifier: GPL-3.0-or-later
//! The confirmation engine: `request -> observe -> settle -> classify`, once for every backend.
//!
//! A delivered frame request is not an applied change. The engine keeps what is in flight in a
//! [`FrameRequestLedger`], decides when to look again ([`Observation`]), and judges what it saw
//! ([`GeometryOutcome::classify`]). A backend supplies only the mechanism: a [`FrameTransport`]
//! that sends one request, a [`FrameReader`] that reads the effective frame, and the signals it
//! received. Nothing here sleeps or reads a clock: time enters as an [`Instant`] argument, so a
//! test drives the whole cycle with a fake clock.
//!
//! Synchronous backends (one write, one reread) use `drive` + `RereadMutation`; the ledger is for
//! asynchronous in-flight requests.
//!
//! The ledger owns every rule a backend shares about the requests it sends:
//!
//! - a request replaced before the platform answered is still answered once, against the frame
//!   read at the replacement, when its caller was promised an answer ([`OnReplace::Confirm`]);
//! - an identical request in flight is not sent twice, and one that was refused while nothing
//!   about the window changed is not sent again (`RefusalMemory`);
//! - a window the user drags is never repositioned ([`FrameRequestLedger::set_dragged`]);
//! - a change while a request is in flight or held, or within the settle deadline after the last
//!   send, is ours, not the user's; after that only the frame last sent is
//!   ([`FrameRequestLedger::is_own_change`]);
//! - a client-decorated window that just left fullscreen has its request held until its frame
//!   extents stay quiet (`HoldState`); a held request is released, answered or dropped when it
//!   is due, its window is dragged or the window is gone.
//!
//! Every outcome leaves through one ordered outbox that [`settle_pending`] returns, so a failed
//! round loses none.

use std::time::{Duration, Instant};

use tessera_core::geometry::Rect;
use tessera_core::layout::WindowId;

use crate::facets::{FrameExtents, GeometryOutcome};
use crate::operation::{Clock, OperationId, OperationResult};
use crate::registry::BackendError;
use crate::timing::BackendTimings;

impl GeometryOutcome {
    /// A refused write can still have changed the frame. Preserve its detail on a partial result.
    pub fn after_refused_write(
        clock: &dyn crate::operation::Clock,
        window: WindowId,
        target: Rect,
        previous: Rect,
        refusal: Option<crate::DiagnosticCode>,
        reread: impl FnOnce() -> Option<Rect>,
    ) -> Option<OperationResult<Self>> {
        let detail = refusal?;
        let observed = reread().filter(|frame| *frame != previous)?;
        Some(
            match Self::confirm(clock, window, target, observed, Some(previous)) {
                OperationResult::Partial { observed, .. } => {
                    OperationResult::Partial { observed, detail }
                }
                result => result,
            },
        )
    }
}

mod ledger;

use ledger::{Entry, Phase};
pub use ledger::{FrameRequestLedger, OnReplace, Submission};

/// What a reader saw of one window.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ObservedFrame {
    pub frame: Rect,
    /// The client-side decoration extents, when the platform reports them.
    pub extents: Option<FrameExtents>,
}

/// Sends one frame request to the platform.
pub trait FrameTransport {
    /// # Errors
    /// The platform call failed; nothing was sent.
    fn send(&self, window: WindowId, target: Rect) -> Result<FrameReply, BackendError>;
}

/// The transport's immediate answer to a frame write.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FrameReply {
    Sent,
    Accepted { frame: Option<Rect>, at: Instant },
    Unanswered(crate::Unanswered),
}

/// The frames requested and sent after size limits, and any known baseline.
#[derive(Clone, Copy, Debug)]
pub struct FrameRequest {
    pub requested: Rect,
    pub target: Rect,
    pub before: Option<ObservedFrame>,
    pub on_replace: OnReplace,
}

/// Reads the effective frame of a window.
pub trait FrameReader {
    /// `None` when the window is gone.
    ///
    /// # Errors
    /// The platform call failed.
    fn read(&self, window: WindowId) -> Result<Option<ObservedFrame>, BackendError>;
}

/// How a backend learns that a request took effect: by polling, by a signal, or both.
pub trait Observation {
    /// When to read again, given when the request was sent and when it was last read.
    /// `None`: only a signal or the deadline prompts a read.
    fn next_look(&self, sent_at: Instant, last_look: Option<Instant>) -> Option<Instant>;

    /// Whether a signal about the window prompts a read at once.
    fn accepts_signal(&self) -> bool;
}

/// Reads again every `interval` (macOS and Windows after a write; X11 workspaces).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Reread {
    pub interval: Duration,
}

impl Observation for Reread {
    fn next_look(&self, sent_at: Instant, last_look: Option<Instant>) -> Option<Instant> {
        Some(last_look.unwrap_or(sent_at) + self.interval)
    }

    fn accepts_signal(&self) -> bool {
        false
    }
}

/// Reads only when the platform signals a change (GNOME, KWin, X11 `ConfigureNotify`).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Signal;

impl Observation for Signal {
    fn next_look(&self, _sent_at: Instant, _last_look: Option<Instant>) -> Option<Instant> {
        None
    }

    fn accepts_signal(&self) -> bool {
        true
    }
}

/// Submits one request for `window`, which was just read at `seen`: judges it against the ledger
/// and sends it when it may go out. The ledger changes only once the transport accepted it, so a
/// failed send leaves an earlier request in flight as it was.
///
/// # Errors
/// The transport failed; nothing was tracked and nothing was sent.
pub fn request_frame(
    ledger: &mut FrameRequestLedger,
    transport: &dyn FrameTransport,
    window: WindowId,
    target: Rect,
    seen: ObservedFrame,
    on_replace: OnReplace,
    now: Instant,
) -> Result<Submission, BackendError> {
    submit_frame(
        ledger,
        transport,
        window,
        FrameRequest {
            requested: target,
            target,
            before: Some(seen),
            on_replace,
        },
        now,
    )
}

/// Tracks a frame request only after the transport accepts it.
///
/// # Errors
/// The platform call failed. An earlier request remains in flight.
pub fn submit_frame(
    ledger: &mut FrameRequestLedger,
    transport: &dyn FrameTransport,
    window: WindowId,
    request: FrameRequest,
    now: Instant,
) -> Result<Submission, BackendError> {
    let submission = ledger.admit(window, request, now);
    let mut first = None;
    let phase = match submission {
        Submission::Send => {
            let sent_at = match transport.send(window, request.target)? {
                FrameReply::Sent => now,
                FrameReply::Accepted { frame, at } => {
                    first = frame.map(|frame| (frame, at));
                    at
                }
                FrameReply::Unanswered(why) => return Ok(Submission::Unanswered(why)),
            };
            Phase::Sent {
                sent_at,
                last_look: None,
                quiet_until: None,
            }
        }
        Submission::Held => Phase::Held { held_at: now },
        _ => return Ok(submission),
    };
    let before = request.before.map(|seen| seen.frame);
    ledger.track(
        window,
        Entry {
            requested: request.requested,
            target: request.target,
            before,
            on_replace: request.on_replace,
            signalled_at: None,
            phase,
        },
        before,
    );
    if let Some((frame, at)) = first {
        ledger.observe_first_reply(window, frame, at);
    }
    Ok(submission)
}

/// One confirmation round: reads every held request and every request that is due to be read (a
/// signal arrived, the observation says it is time, or the deadline passed), releases the held
/// ones that may go out, and returns the outcomes that settled, oldest first.
///
/// Windows are handled independently: one that vanished or whose frame is unreadable
/// (`Malformed`) costs nobody else their outcome.
///
/// # Errors
/// A read or a send failed. The request stays where it was, the outcomes of the round are kept
/// for the next call, and the first error is returned after every window was handled.
pub fn settle_pending(
    ledger: &mut FrameRequestLedger,
    transport: &dyn FrameTransport,
    reader: &dyn FrameReader,
    observation: &dyn Observation,
    signalled: &[WindowId],
    now: Instant,
) -> Result<Vec<GeometryOutcome>, BackendError> {
    let mut failure = None;
    for window in ledger.looks(observation, signalled, now) {
        let signalled = observation.accepts_signal() && signalled.contains(&window);
        let read = if ledger.should_read(window, signalled) {
            reader.read(window)
        } else {
            Ok(None)
        };
        if let Err(error) = ledger.apply(window, read, transport, now) {
            failure.get_or_insert(error);
        }
    }
    match failure {
        Some(error) => Err(error),
        None => Ok(std::mem::take(&mut ledger.outbox)),
    }
}

/// Reads again after a request was sent until `read` confirms it or the settle budget
/// (`timings.settle`) runs out, for a backend whose peer applies a request in its own turn so
/// the first read can still show the old state: the state of a workspace or a sticky flag, not
/// a frame (those go through [`request_frame`]). `wait` is handed each pause, at most
/// `timings.reread_interval`, so a caller blocks on its own connection and a test on a fake
/// clock. `Ok(None)` is the budget spent without confirmation.
///
/// # Errors
/// `wait` or `read` failed.
pub fn reread_until<T>(
    clock: &dyn Clock,
    timings: &BackendTimings,
    mut wait: impl FnMut(Duration) -> Result<(), BackendError>,
    mut read: impl FnMut() -> Result<Option<T>, BackendError>,
) -> Result<Option<T>, BackendError> {
    let deadline = clock.now() + timings.settle;
    loop {
        if let Some(observed) = read()? {
            return Ok(Some(observed));
        }
        let now = clock.now();
        if now >= deadline {
            return Ok(None);
        }
        wait((deadline - now).min(timings.reread_interval))?;
    }
}

/// Whether the frame a peer reads right after it wrote a request is the client's answer.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FirstRead {
    /// The read is what the client took: a match settles the request.
    Authoritative,
    /// The compositor reports the requested frame before the client reacted (an X11 client
    /// under a Wayland compositor): a resize that matches at once is confirmed only once no
    /// correction arrives within the state-settle budget.
    Provisional,
}

/// The frame a signalled request settled at.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SettledFrame {
    pub frame: Rect,
    /// Whether a frame signal arrived after the first read.
    pub signalled: bool,
}

/// Settles a frame request whose peer answers with one read and then reports every frame change
/// as a signal (GNOME Shell, KWin). `first` is the frame the peer read right after the write and
/// `next(until)` waits for the window's next frame signal, `None` once `until` passed without one
/// or the peer is gone. The deadline (`timings.frame_settle`) and the classification stay here:
/// the peer never decides that a request settled. A frame that matches ends the wait unless it is
/// provisional; a correction after a provisional match is waited on like any other frame.
pub fn settle_signalled_frame(
    clock: &dyn Clock,
    timings: &BackendTimings,
    target: Rect,
    previous: Option<Rect>,
    first: Rect,
    first_read: FirstRead,
    mut next: impl FnMut(Instant) -> Option<Rect>,
) -> SettledFrame {
    let start = clock.now();
    let deadline = start + timings.frame_settle;
    let resize = previous.is_none_or(|previous| {
        (previous.width(), previous.height()) != (target.width(), target.height())
    });
    let mut settled = SettledFrame {
        frame: first,
        signalled: false,
    };
    let mut quiet_until = None;
    if first == target {
        if first_read == FirstRead::Authoritative || !resize {
            return settled;
        }
        quiet_until = Some(start + timings.settle);
    }
    loop {
        let until = quiet_until.map_or(deadline, |quiet: Instant| quiet.min(deadline));
        if clock.now() >= until {
            return settled;
        }
        let Some(frame) = next(until) else {
            return settled;
        };
        settled = SettledFrame {
            frame,
            signalled: true,
        };
        if frame != target {
            // A correction: the provisional match is void, the request waits for the target.
            quiet_until = None;
        } else if quiet_until.is_none() {
            return settled;
        }
    }
}

/// Judges the reply to a frame request. A reply with no frame in it, or with one that is no
/// rectangle (`first` is `None`), leaves the request pending until `confirmation_timeout`. A
/// frame is a provisional first read: the peer's signals settle it ([`settle_signalled_frame`]).
/// Also returns the frame the window settled at, for the caller to record.
#[allow(
    clippy::too_many_arguments,
    reason = "each value is one fact of the request the peer alone knows"
)]
pub fn confirm_replied_frame(
    clock: &dyn Clock,
    timings: &BackendTimings,
    confirmation_timeout: Duration,
    operation_id: OperationId,
    window: WindowId,
    target: Rect,
    previous: Option<Rect>,
    first: Option<Rect>,
    mut next: impl FnMut(Instant) -> Option<Rect>,
) -> (OperationResult<GeometryOutcome>, Option<Rect>) {
    let Some(first) = first else {
        let pending = OperationResult::PendingConfirmation {
            operation_id,
            deadline: clock.now() + confirmation_timeout,
        };
        return (pending, None);
    };
    // The signal is dated on receipt, so it reads as earlier than the re-read.
    let mut signalled_at = None;
    let settled = settle_signalled_frame(
        clock,
        timings,
        target,
        previous,
        first,
        FirstRead::Provisional,
        |until| {
            let frame = next(until)?;
            signalled_at = Some(clock.trace_now());
            Some(frame)
        },
    );
    let outcome = GeometryOutcome::classify(window, target, settled.frame, previous)
        .with_times(signalled_at, Some(clock.trace_now()));
    (
        GeometryOutcome::confirm_with(clock, outcome),
        Some(settled.frame),
    )
}

/// Judges a state command its peer answered with the state it read back: `first` confirms it, or
/// a later signal does within `budget` (a signalled state changed after the request, so it is
/// never "unchanged"). Applied only on a matching observation; otherwise unconfirmed.
pub fn confirm_replied_state<O, T>(
    clock: &dyn Clock,
    budget: Duration,
    first: &O,
    unchanged: bool,
    next: impl FnMut(Instant) -> Option<O>,
    mut confirm: impl FnMut(&O, bool) -> Option<T>,
) -> OperationResult<T> {
    let seen = confirm(first, unchanged);
    settle_signalled(clock, budget, seen, next, |observed| {
        confirm(&observed, false)
    })
    .map_or_else(OperationResult::unconfirmed, |outcome| {
        OperationResult::applied(outcome, clock)
    })
}

/// Settles a state request (focus, workspace, window state) whose peer answers with one read
/// and then reports changes as signals: `first` is what that read confirmed, `next(until)` waits
/// for the next signal and `confirm` judges one. `None` is the `budget` spent unconfirmed.
pub fn settle_signalled<S, T>(
    clock: &dyn Clock,
    budget: Duration,
    first: Option<T>,
    mut next: impl FnMut(Instant) -> Option<S>,
    mut confirm: impl FnMut(S) -> Option<T>,
) -> Option<T> {
    if first.is_some() {
        return first;
    }
    let deadline = clock.now() + budget;
    while clock.now() < deadline {
        if let Some(confirmed) = confirm(next(deadline)?) {
            return Some(confirmed);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::ledger::HoldState;
    use super::*;
    use crate::operation::TestClock;

    fn extents(value: u32) -> Option<FrameExtents> {
        Some(FrameExtents::new(value, value, value, value))
    }

    #[test]
    fn zero_extents_hold_until_the_grace_ends() {
        let timings = BackendTimings::DEFAULT;
        let clock = TestClock::new();
        let left = clock.now();
        assert_eq!(
            HoldState::step(&timings, extents(0), Some(left), None, clock.now()),
            HoldState::Held
        );
        clock.advance(timings.csd_hold);
        assert_eq!(
            HoldState::step(&timings, extents(0), Some(left), None, clock.now()),
            HoldState::Idle
        );
    }

    #[test]
    fn republished_extents_hold_until_quiet() {
        let timings = BackendTimings::DEFAULT;
        let clock = TestClock::new();
        let left = clock.now();
        let since = clock.now();
        assert_eq!(
            HoldState::step(&timings, extents(8), Some(left), Some(since), clock.now()),
            HoldState::Held
        );
        clock.advance(timings.csd_quiet);
        assert_eq!(
            HoldState::step(&timings, extents(8), Some(left), Some(since), clock.now()),
            HoldState::Idle
        );
    }

    #[test]
    fn a_window_that_did_not_leave_fullscreen_or_has_no_client_extents_is_idle() {
        let timings = BackendTimings::DEFAULT;
        let clock = TestClock::new();
        assert_eq!(
            HoldState::step(&timings, extents(0), None, None, clock.now()),
            HoldState::Idle
        );
        assert_eq!(
            HoldState::step(&timings, None, Some(clock.now()), None, clock.now()),
            HoldState::Idle
        );
    }

    #[test]
    fn due_is_the_quiet_instant_or_the_grace_limit() {
        let timings = BackendTimings::DEFAULT;
        let clock = TestClock::new();
        let held = clock.now();
        assert_eq!(
            HoldState::due(&timings, held, None, held),
            held + timings.csd_hold
        );
        assert_eq!(
            HoldState::due(&timings, held, Some(held), held),
            held + timings.csd_quiet
        );
        let late = held + timings.csd_hold;
        assert_eq!(
            HoldState::due(&timings, held, Some(late), held),
            held + timings.csd_hold
        );
    }
}
