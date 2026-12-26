// SPDX-License-Identifier: GPL-3.0-or-later
//! The frame request ledger: what is in flight or held per window, what was last sent, the
//! refusals remembered and the outcomes not yet returned.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use tessera_core::geometry::Rect;
use tessera_core::layout::WindowId;

use super::{FirstRead, FrameReply, FrameRequest, FrameTransport, Observation, ObservedFrame};
use crate::events::BackendEvent;
use crate::facets::{FrameExtents, GeometryOutcome, GeometryStatus, RefusalMemory};
use crate::operation::TraceInstant;
use crate::registry::BackendError;
use crate::timing::BackendTimings;

/// Whether a frame request is sent now or waits for the client's frame extents to settle: a
/// client-decorated window that just left fullscreen republishes its extents while its shadow
/// animates back in, so a request encoded for one step lands off the tile at the next.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum HoldState {
    /// The request can be sent.
    Idle,
    /// The request waits: the window left fullscreen while decorated by the client and its
    /// extents still read zero or are still being republished.
    Held,
}

impl HoldState {
    /// The state of a request for a window whose client-side extents are `client_side`.
    /// `extents_since` is when that value first appeared.
    pub(super) fn step(
        timings: &BackendTimings,
        client_side: Option<FrameExtents>,
        left_fullscreen_at: Option<Instant>,
        extents_since: Option<Instant>,
        now: Instant,
    ) -> Self {
        let left_recently = left_fullscreen_at
            .is_some_and(|at| now.saturating_duration_since(at) < timings.csd_hold);
        let extents_zero = client_side.is_some_and(FrameExtents::is_zero);
        let extents_moving = extents_since
            .is_some_and(|since| now.saturating_duration_since(since) < timings.csd_quiet);
        if client_side.is_some() && left_recently && (extents_zero || extents_moving) {
            Self::Held
        } else {
            Self::Idle
        }
    }

    /// When a request held at `held_at` is due: once the extents have been quiet for
    /// `timings.csd_quiet`, or at the grace limit, whichever comes first.
    pub(super) fn due(
        timings: &BackendTimings,
        held_at: Instant,
        extents_since: Option<Instant>,
        now: Instant,
    ) -> Instant {
        let grace = held_at + timings.csd_hold;
        extents_since
            .map(|since| since + timings.csd_quiet)
            .filter(|&quiet| quiet > now)
            .map_or(grace, |quiet| quiet.min(grace))
    }
}

/// What becomes of a request that a newer one replaces before the platform answered.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum OnReplace {
    /// Its caller was told the request is pending: it is still answered once, against the frame
    /// read when it was replaced.
    Confirm,
    /// The newer request carries the completion: the replaced one is not answered.
    Coalesce,
}

/// What became of a submitted request.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Submission {
    /// Sent; the ledger tracks it.
    Send,
    /// Waits for the client's extents to settle; a later [`settle_pending`] releases it.
    Held,
    /// The peer did not accept the write, so the ledger did not track it.
    Unanswered(crate::Unanswered),
    /// An identical request is already in flight or held: nothing was sent and nothing replaced.
    Pending,
    /// Answered without a send: `Suppressed` (an identical request was refused and nothing
    /// changed, or the user drags the window) or `Applied` (the window is already there).
    Answered(GeometryOutcome),
}

impl Submission {
    /// Convert the ledger's answer into the operation driver's next action.
    pub fn request_decision(self) -> crate::driver::RequestDecision<(), GeometryOutcome> {
        use crate::driver::{Judgment, RequestDecision};
        match self {
            Self::Answered(outcome) if outcome.status == GeometryStatus::Suppressed => {
                RequestDecision::ShortCircuit(Judgment::Partial {
                    observed: Some(outcome),
                    detail: crate::DiagnosticCode::IncompleteObservation,
                })
            }
            Self::Answered(outcome) => RequestDecision::ShortCircuit(Judgment::Applied(outcome)),
            Self::Unanswered(why) => RequestDecision::ShortCircuit(why.into_result().into()),
            Self::Send | Self::Held | Self::Pending => RequestDecision::Continue(()),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) enum Phase {
    Held {
        held_at: Instant,
    },
    Sent {
        sent_at: Instant,
        last_look: Option<Instant>,
        quiet_until: Option<Instant>,
    },
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Entry {
    pub(super) requested: Rect,
    pub(super) target: Rect,
    /// The frame read when the request was submitted or released.
    pub(super) before: Option<Rect>,
    pub(super) on_replace: OnReplace,
    pub(super) signalled_at: Option<TraceInstant>,
    pub(super) phase: Phase,
}

/// What the client decoration of one window did lately.
#[derive(Clone, Copy, Debug, Default)]
struct ClientNotes {
    left_fullscreen_at: Option<Instant>,
    /// The extents the client last published, and when that value first appeared.
    extents: Option<(Option<FrameExtents>, Instant)>,
}

/// The frame requests of a backend: one per window in flight or held, what was last sent, the
/// refusals remembered, and the outcomes not yet returned.
#[derive(Debug)]
pub struct FrameRequestLedger {
    timings: BackendTimings,
    deadline: Duration,
    entries: HashMap<WindowId, Entry>,
    refusals: RefusalMemory,
    /// The frame last sent per window and when, kept after the request settled so a late change
    /// that applies it is not taken for the user's.
    sent: HashMap<WindowId, (Rect, Instant)>,
    notes: HashMap<WindowId, ClientNotes>,
    pub(super) outbox: Vec<GeometryOutcome>,
    dragged: Option<WindowId>,
    /// Whether a clamp seen by the first read after the write settles the request at once.
    first_read_clamp: bool,
    first_read: FirstRead,
}

impl FrameRequestLedger {
    /// A ledger whose requests settle by `deadline` (the platform's own: the state-settle
    /// budget for a window manager that answers at once, the frame-settle budget for a client
    /// that commits its frame later), holding and suppressing by `timings`.
    #[must_use]
    pub fn new(timings: BackendTimings, deadline: Duration) -> Self {
        Self {
            timings,
            deadline,
            entries: HashMap::new(),
            refusals: RefusalMemory::default(),
            sent: HashMap::new(),
            notes: HashMap::new(),
            outbox: Vec::new(),
            dragged: None,
            first_read_clamp: false,
            first_read: FirstRead::Authoritative,
        }
    }

    /// This ledger settles a request at its first read after the write when that read shows a
    /// frame that is neither the target nor the frame before the write: a client that clamps a
    /// write to its own size limits answers at once, so waiting for the deadline adds nothing.
    /// A first read still at the earlier frame waits as before.
    #[must_use]
    pub fn accepting_first_read_clamp(self) -> Self {
        Self {
            first_read_clamp: true,
            ..self
        }
    }

    /// Keep an initial matching resize provisional until the state-settle period passes.
    #[must_use]
    pub fn with_provisional_first_read(self) -> Self {
        Self {
            first_read: FirstRead::Provisional,
            ..self
        }
    }

    /// Record the peer's first reply separately from subsequent frame signals.
    pub fn observe_first_reply(&mut self, window: WindowId, frame: Rect, now: Instant) {
        if self.first_read != FirstRead::Provisional {
            return;
        }
        let Some(entry) = self.entries.get(&window).copied() else {
            return;
        };
        let resize = entry.before.is_none_or(|before| {
            (before.width(), before.height()) != (entry.target.width(), entry.target.height())
        });
        if frame == entry.target && !resize {
            self.observe(window, entry, frame, now);
        } else if let Some(Entry {
            phase:
                Phase::Sent {
                    last_look,
                    quiet_until,
                    ..
                },
            ..
        }) = self.entries.get_mut(&window)
        {
            *last_look = Some(now);
            *quiet_until = (frame == entry.target).then_some(now + self.timings.settle);
        }
    }

    /// `window` left fullscreen at `now`: a client-decorated one has its requests held while its
    /// extents settle.
    pub fn left_fullscreen(&mut self, window: WindowId, now: Instant) {
        self.notes.entry(window).or_default().left_fullscreen_at = Some(now);
    }

    /// The client of `window` published `client_side` extents (`None`: none). Only a window that
    /// left fullscreen lately remembers them, with the instant a new value appeared; a repeat of
    /// the same value moves nothing.
    pub fn extents_changed(
        &mut self,
        window: WindowId,
        client_side: Option<FrameExtents>,
        now: Instant,
    ) {
        let recent = self
            .notes
            .get(&window)
            .and_then(|notes| notes.left_fullscreen_at)
            .is_some_and(|at| now.saturating_duration_since(at) < self.timings.csd_hold);
        if !recent {
            self.notes.remove(&window);
            return;
        }
        let notes = self.notes.entry(window).or_default();
        if notes.extents.is_none_or(|(seen, _)| seen != client_side) {
            notes.extents = Some((client_side, now));
        }
    }

    /// The window the user drags now (`DragTracker::held_window`), or none. A dragged window is
    /// never repositioned: its requests are answered `Suppressed`.
    pub fn set_dragged(&mut self, held: Option<WindowId>) {
        self.dragged = held;
    }

    /// The client's properties changed: an identical request that was refused may be sent again.
    /// A request in flight is untouched.
    pub fn forget_refusal(&mut self, window: WindowId) {
        self.refusals.forget(window);
    }

    /// The window is gone: its request, refusal, notes and unreturned outcomes go with it.
    pub fn forget(&mut self, window: WindowId) {
        self.entries.remove(&window);
        self.refusals.forget(window);
        self.sent.remove(&window);
        self.notes.remove(&window);
        self.outbox.retain(|outcome| outcome.window != window);
        if self.dragged == Some(window) {
            self.dragged = None;
        }
    }

    /// Invalidate every window and request from the previous session.
    pub fn clear(&mut self) {
        self.entries.clear();
        self.refusals = RefusalMemory::default();
        self.sent.clear();
        self.notes.clear();
        self.outbox.clear();
        self.dragged = None;
    }

    /// Takes the lifecycle facts out of the event stream: a window that disappeared is forgotten.
    pub fn on_event(&mut self, event: &BackendEvent) {
        if let BackendEvent::WindowDisappeared(window) = event {
            self.forget(*window);
        }
    }

    /// Records when the peer signalled the frame of an outstanding request.
    pub fn signal_at(&mut self, window: WindowId, at: TraceInstant) {
        if let Some(entry) = self.entries.get_mut(&window) {
            entry.signalled_at = Some(at);
        }
    }

    /// Whether `frame` is the one last requested for `window`: the change that applies a request
    /// is the engine's own, never the user's drag.
    #[must_use]
    pub fn is_own_frame(&self, window: WindowId, frame: Rect) -> bool {
        self.sent
            .get(&window)
            .is_some_and(|&(sent, _)| sent == frame)
    }

    /// Whether a change of `window` to `frame` at `now` is the engine's own answer, never the
    /// user's drag: a request for it is in flight or held, or the last one was sent within the
    /// settle deadline (a clamped or intermediate answer can be any frame); after that only the
    /// exact frame last sent is.
    #[must_use]
    pub fn is_own_change(&self, window: WindowId, frame: Rect, now: Instant) -> bool {
        self.is_pending(window)
            || self
                .sent
                .get(&window)
                .is_some_and(|&(sent, at)| sent == frame || now < at + self.deadline)
    }

    /// Whether `window` has a request in flight or held.
    #[must_use]
    pub fn is_pending(&self, window: WindowId) -> bool {
        self.entries.contains_key(&window)
    }

    /// Whether the request of `window` waits for the client's extents.
    #[must_use]
    pub fn is_held(&self, window: WindowId) -> bool {
        matches!(
            self.entries.get(&window),
            Some(Entry {
                phase: Phase::Held { .. },
                ..
            })
        )
    }

    /// The soonest instant the ledger needs attention on its own: an in-flight request's
    /// deadline, a held request's quiet instant or grace limit, or `now` while outcomes wait to
    /// be returned.
    #[must_use]
    pub fn next_deadline(&self, now: Instant) -> Option<Instant> {
        let outbox = (!self.outbox.is_empty()).then_some(now);
        let entries = self
            .entries
            .iter()
            .map(|(window, entry)| match entry.phase {
                Phase::Held { held_at } => HoldState::due(
                    &self.timings,
                    held_at,
                    self.notes
                        .get(window)
                        .and_then(|notes| notes.extents)
                        .map(|(_, since)| since),
                    now,
                ),
                Phase::Sent {
                    sent_at,
                    quiet_until,
                    ..
                } => quiet_until
                    .unwrap_or(sent_at + self.deadline)
                    .min(sent_at + self.deadline),
            });
        entries.chain(outbox).min()
    }

    fn holds(&self, window: WindowId, extents: Option<FrameExtents>, now: Instant) -> bool {
        let notes = self.notes.get(&window).copied().unwrap_or_default();
        HoldState::step(
            &self.timings,
            extents,
            notes.left_fullscreen_at,
            notes.extents.map(|(_, since)| since),
            now,
        ) == HoldState::Held
    }

    /// Judges a request submitted for `window`, which was just read at `seen`, without changing
    /// anything but an identical request's promise.
    pub(super) fn admit(
        &mut self,
        window: WindowId,
        request: FrameRequest,
        now: Instant,
    ) -> Submission {
        let FrameRequest {
            requested,
            target,
            before: seen,
            on_replace,
        } = request;
        let answer = |seen: ObservedFrame, status| {
            Submission::Answered(GeometryOutcome::new(window, requested, seen.frame, status))
        };
        if self.dragged == Some(window) {
            return seen.map_or(
                Submission::Unanswered(crate::Unanswered::OtherObservation),
                |seen| answer(seen, GeometryStatus::Suppressed),
            );
        }
        if let Some(entry) = self.entries.get_mut(&window)
            && entry.target == target
            && entry.requested == requested
        {
            if on_replace == OnReplace::Confirm {
                entry.on_replace = OnReplace::Confirm;
            }
            return Submission::Pending;
        }
        if let Some(seen) = seen {
            if self.refusals.repeats(window, requested, seen.frame, now) {
                return answer(seen, GeometryStatus::Suppressed);
            }
            if seen.frame == target && self.first_read == FirstRead::Authoritative {
                let status = if target == requested {
                    GeometryStatus::Applied
                } else {
                    GeometryStatus::Clamped
                };
                return answer(seen, status);
            }
            if self.holds(window, seen.extents, now) {
                return Submission::Held;
            }
        }
        Submission::Send
    }

    /// The deadline of a dispatched request, independent of its quiet period or retries.
    #[must_use]
    pub fn frame_deadline(&self, window: WindowId) -> Option<Instant> {
        match self.entries.get(&window)?.phase {
            Phase::Sent { sent_at, .. } => Some(sent_at + self.deadline),
            Phase::Held { .. } => None,
        }
    }

    /// Tracks an admitted request. The one it replaces is answered when it had a baseline.
    pub(super) fn track(&mut self, window: WindowId, entry: Entry, seen: Option<Rect>) {
        if let Phase::Sent { sent_at, .. } = entry.phase {
            self.sent.insert(window, (entry.target, sent_at));
        }
        if let Some(old) = self.entries.insert(window, entry)
            && old.on_replace == OnReplace::Confirm
            && let Some(before) = old.before
        {
            self.outbox
                .push(old.outcome(window, seen.unwrap_or(before)));
        }
    }

    /// The windows to read this round: every held request, and each request in flight that a
    /// signal, the observation or its deadline says is due.
    pub(super) fn looks(
        &self,
        observation: &dyn Observation,
        signalled: &[WindowId],
        now: Instant,
    ) -> Vec<WindowId> {
        let mut due: Vec<WindowId> = self
            .entries
            .iter()
            .filter(|&(window, entry)| match entry.phase {
                Phase::Held { .. } => true,
                Phase::Sent {
                    sent_at,
                    last_look,
                    quiet_until,
                } => {
                    (observation.accepts_signal() && signalled.contains(window))
                        || observation
                            .next_look(sent_at, last_look)
                            .is_some_and(|look| look <= now)
                        || quiet_until.is_some_and(|quiet| quiet <= now)
                        || now >= sent_at + self.deadline
                }
            })
            .map(|(window, _)| *window)
            .collect();
        due.sort_by_key(|window| window.raw());
        due
    }
    pub(super) fn should_read(&self, window: WindowId, signalled: bool) -> bool {
        self.first_read == FirstRead::Authoritative
            || signalled
            || !matches!(
                self.entries[&window].phase,
                Phase::Sent {
                    last_look: None,
                    ..
                }
            )
    }

    /// Applies what one read said about `window`.
    pub(super) fn apply(
        &mut self,
        window: WindowId,
        read: Result<Option<ObservedFrame>, BackendError>,
        transport: &dyn FrameTransport,
        now: Instant,
    ) -> Result<(), BackendError> {
        let Some(entry) = self.entries.get(&window).copied() else {
            return Ok(());
        };
        match (entry.phase, read) {
            (Phase::Sent { .. }, Ok(None)) => {
                self.entries.remove(&window);
            }
            (Phase::Held { .. }, Ok(None)) => {
                self.entries.remove(&window);
                self.notes.remove(&window);
            }
            (Phase::Sent { .. }, Ok(Some(seen))) => self.observe(window, entry, seen.frame, now),
            (Phase::Held { held_at }, Ok(Some(seen))) => {
                self.release(window, entry, held_at, seen, transport, now)?;
            }
            (Phase::Sent { .. }, Err(BackendError::Malformed { .. })) => {
                tracing::debug!(?window, "frame unreadable; request forgotten");
                self.entries.remove(&window);
            }
            (Phase::Held { .. }, Err(BackendError::Malformed { .. })) => {
                tracing::debug!(?window, "frame unreadable; held request preserved");
            }
            (_, Err(error)) => return Err(error),
        }
        Ok(())
    }

    /// Judges what was read for a request in flight: settled once the window sits at the target
    /// or the deadline passed, or at a first-read clamp where the ledger accepts one. A refusal
    /// is remembered.
    fn observe(&mut self, window: WindowId, entry: Entry, frame: Rect, now: Instant) {
        let Phase::Sent {
            sent_at,
            last_look,
            quiet_until,
        } = entry.phase
        else {
            return;
        };
        let first_read_clamp =
            self.first_read_clamp && last_look.is_none() && Some(frame) != entry.before;
        if frame == entry.target && quiet_until.is_some_and(|quiet| now < quiet) {
            return;
        }
        if frame != entry.target && now < sent_at + self.deadline && !first_read_clamp {
            if let Some(Entry {
                phase:
                    Phase::Sent {
                        last_look,
                        quiet_until,
                        ..
                    },
                ..
            }) = self.entries.get_mut(&window)
            {
                *last_look = Some(now);
                *quiet_until = None;
            }
            return;
        }
        self.entries.remove(&window);
        let outcome = entry.outcome(window, frame);
        self.refusals.record(&outcome, now);
        self.outbox.push(outcome);
    }

    /// A held request, read at `seen`: still held while the client's extents move, else sent,
    /// answered `Suppressed` for a dragged window, or answered `Applied` when already there.
    fn release(
        &mut self,
        window: WindowId,
        entry: Entry,
        held_at: Instant,
        seen: ObservedFrame,
        transport: &dyn FrameTransport,
        now: Instant,
    ) -> Result<(), BackendError> {
        if self.holds(window, seen.extents, now) && now < held_at + self.timings.csd_hold {
            return Ok(());
        }
        let answer = if self.dragged == Some(window) {
            Some(GeometryStatus::Suppressed)
        } else if seen.frame == entry.target {
            Some(GeometryStatus::Applied)
        } else {
            None
        };
        if let Some(status) = answer {
            self.entries.remove(&window);
            self.notes.remove(&window);
            self.outbox.push(GeometryOutcome::new(
                window,
                entry.requested,
                seen.frame,
                status,
            ));
            return Ok(());
        }
        let (sent_at, first) = match transport.send(window, entry.target)? {
            FrameReply::Sent => (now, None),
            FrameReply::Accepted { frame, at } => (at, frame),
            FrameReply::Unanswered(_) => {
                self.entries.remove(&window);
                self.notes.remove(&window);
                self.outbox.push(GeometryOutcome::new(
                    window,
                    entry.requested,
                    seen.frame,
                    GeometryStatus::Rejected,
                ));
                return Ok(());
            }
        };
        self.sent.insert(window, (entry.target, sent_at));
        self.notes.remove(&window);
        self.entries.insert(
            window,
            Entry {
                before: Some(seen.frame),
                phase: Phase::Sent {
                    sent_at,
                    last_look: None,
                    quiet_until: None,
                },
                ..entry
            },
        );
        if let Some(frame) = first {
            self.observe_first_reply(window, frame, sent_at);
        }
        Ok(())
    }
}

impl Entry {
    fn outcome(self, window: WindowId, frame: Rect) -> GeometryOutcome {
        let mut outcome = GeometryOutcome::classify(window, self.target, frame, self.before);
        if outcome.status == GeometryStatus::Applied && self.target != self.requested {
            outcome.status = GeometryStatus::Clamped;
        }
        outcome.requested = self.requested;
        outcome.signalled_at = self.signalled_at;
        outcome
    }
}
