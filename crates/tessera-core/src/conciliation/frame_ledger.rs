// SPDX-License-Identifier: GPL-3.0-or-later
//! The frame ledger of one window: the frame order in flight, the measurement that
//! settles it and the corrections it is allowed.

use std::time::{Duration, Instant};

use crate::backoff::{Backoff, BackoffPolicy};
use crate::geometry::Rect;
use crate::layout::WindowId;

use super::ledger::{Core, Standing, Wait};
use super::order::ObservedWindow;
use super::report::{Correction, DivergenceKind};
use super::settle::{SettleOutcome, SettleStatus, explains};

/// How late a window applies the requests for one frame order: when the first
/// request since the order was last satisfied went out, and where the window
/// stood then.
#[derive(Debug, Default)]
pub(super) struct LateMeasure {
    /// When the first request since the order was last satisfied went out.
    first_sent: Option<Instant>,
    /// The frame the window showed when `first_sent` went out: a window still
    /// there later has not moved since, which a displaced one has.
    first_seen: Option<Rect>,
    /// Whether an answered order was contradicted late and its measure
    /// restarted: the window was displaced after applying the request, so it
    /// is not judged late for the rest of the order.
    displaced: bool,
}

impl LateMeasure {
    fn start(&mut self, now: Instant, seen: Option<Rect>) {
        if self.first_sent.is_none() {
            self.first_sent = Some(now);
            self.first_seen = seen;
        }
    }

    fn aged(&self, now: Instant, threshold: Duration) -> bool {
        self.first_sent
            .is_some_and(|sent| now.saturating_duration_since(sent) >= threshold)
    }

    /// Whether the order was satisfied long after its first request went
    /// out: the window applies requests late. Starts the next stretch afresh.
    pub(super) fn landed_late(&mut self, now: Instant, threshold: Duration) -> bool {
        self.displaced = false;
        self.first_seen = None;
        self.first_sent
            .take()
            .is_some_and(|sent| now.saturating_duration_since(sent) >= threshold)
    }

    /// Whether the first request, sent at least `threshold` ago, is still not
    /// applied: the window is already late, whether or not it ever lands. A
    /// displaced window never is.
    pub(super) fn unapplied_for(&self, now: Instant, threshold: Duration) -> bool {
        !self.displaced && self.aged(now, threshold)
    }

    fn displace(&mut self) {
        self.first_sent = None;
        self.first_seen = None;
        self.displaced = true;
    }
}

/// Where an order given up on stands with the observation it gave up at: a
/// window still showing that frame after one re-arm is left alone.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum GaveUp {
    /// Given up at this observed frame; the cooldown before the re-arm runs.
    Resting(Rect),
    /// Re-armed once at this observed frame.
    Rearmed(Rect),
    /// Given up again at this observed frame: no request until the window
    /// shows another frame or the target changes.
    Quiet(Rect),
}

/// What an accepted temporary frame means for the planned frame.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MeasurementPurpose {
    /// A limit confirmation returns to the planned frame when accepted.
    ConfirmLimit(SettleOutcome),
    /// A height recheck keeps the accepted frame to disprove an old limit.
    RecheckHeight,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct FrameMeasurement {
    pub(super) target: Rect,
    pub(super) purpose: MeasurementPurpose,
}

/// A frame order and what the conciliator knows about it.
#[derive(Debug)]
pub(super) struct FrameLedger {
    pub(super) target: Rect,
    pub(super) measurement: Option<FrameMeasurement>,
    pub(super) core: Core,
    /// Set for an order outside the plan (`LayoutConciliator::order_frame`):
    /// it ends when satisfied or given up instead of when a plan omits it.
    pub(super) one_off: bool,
    /// Answer to the latest request for this order.
    pub(super) outcome: Option<SettleOutcome>,
    /// The frame a replaced order had asked for and not yet seen applied: the
    /// window may still land there.
    pub(super) replaced: Option<Rect>,
    /// When the latest request for this order was sent: how long ago decides
    /// whether the window may still be about to apply it.
    pub(super) last_sent: Option<Instant>,
    pub(super) measure: LateMeasure,
    /// Cooldown before an order given up on is sent again; it doubles per
    /// give-up and resets when a stable stretch refills the budget.
    pub(super) rearm: Backoff,
    /// Whether the current give-up was counted in `rearm` and its cooldown runs.
    pub(super) rearm_running: bool,
    /// The observed frame of the latest give-up and how far it was re-armed.
    pub(super) gave_up: Option<GaveUp>,
}

impl FrameLedger {
    pub(super) fn new(target: Rect, generation: u64, rearm: BackoffPolicy) -> Self {
        Self {
            target,
            measurement: None,
            core: Core::new(generation),
            one_off: false,
            outcome: None,
            replaced: None,
            last_sent: None,
            measure: LateMeasure::default(),
            rearm: Backoff::with_policy(rearm),
            rearm_running: false,
            gave_up: None,
        }
    }

    pub(super) fn requested_frame(&self) -> Rect {
        self.measurement
            .map_or(self.target, |measurement| measurement.target)
    }

    /// The frame the window may still land at once this order is replaced.
    pub(super) fn may_land_at(&self) -> Option<Rect> {
        match self.core.wait {
            Wait::Running { .. } | Wait::Paused { .. } => Some(self.requested_frame()),
            Wait::Unsent => self.replaced,
            Wait::Over => None,
        }
    }

    /// The frame the window showed when the first request of this stretch went out.
    pub(super) fn asked_at(&self) -> Option<Rect> {
        self.measure.first_seen
    }

    pub(super) fn standing(&self, seen: &ObservedWindow, now: Instant) -> Standing {
        if self.measurement.is_some_and(|measurement| {
            measurement.target == seen.frame
                && matches!(measurement.purpose, MeasurementPurpose::ConfirmLimit(_))
        }) && self.outcome.is_none()
        {
            return self.core.unless_waiting(
                now,
                DivergenceKind::FrameMismatch {
                    requested: seen.frame,
                    observed: seen.frame,
                },
            );
        }
        if seen.frame == self.requested_frame() {
            return Standing::Satisfied;
        }
        if self.gave_up == Some(GaveUp::Quiet(seen.frame)) {
            return Standing::Quiet;
        }
        let kind = DivergenceKind::FrameMismatch {
            requested: self.requested_frame(),
            observed: seen.frame,
        };
        match self.outcome {
            // An answer arrived: it explains the observation, or the
            // observation contradicts it and a retry is due now.
            Some(outcome)
                if self.measurement.is_some_and(|measurement| {
                    measurement.target == outcome.requested
                        && matches!(measurement.purpose, MeasurementPurpose::ConfirmLimit(_))
                }) && outcome.status == SettleStatus::Applied =>
            {
                self.core.unless_waiting(now, kind)
            }
            Some(outcome) if explains(outcome, seen.frame) => Standing::Explained(outcome),
            Some(outcome) if self.measurement.is_some() && outcome.effective == seen.frame => {
                Standing::Explained(outcome)
            }
            Some(_) => Standing::Diverged(kind),
            None => self.core.unless_waiting(now, kind),
        }
    }

    /// Records the answer to the latest request, unless it is for another
    /// frame or no request is out.
    pub(super) fn record_outcome(&mut self, outcome: SettleOutcome) {
        if self.requested_frame() == outcome.requested && !matches!(self.core.wait, Wait::Unsent) {
            self.outcome = Some(outcome);
        }
    }

    pub(super) fn finish_measurement(&mut self, seen: Rect) {
        let Some(measurement) = self.measurement else {
            return;
        };
        let Some(outcome) = self.outcome else {
            return;
        };
        let MeasurementPurpose::ConfirmLimit(first) = measurement.purpose else {
            return;
        };
        if outcome.effective != seen || outcome.status == SettleStatus::Suppressed {
            return;
        }
        let confirms = crate::model::limit_measurement::confirmed_axes(first, outcome) != (0, 0);
        if !confirms {
            self.measurement = None;
            self.outcome = None;
            self.core.attempts = 0;
            self.core.wait = Wait::Unsent;
        }
    }
    /// Holds an in-flight frame order until the backend's pending confirmation deadline.
    pub(super) fn hold_until(&mut self, deadline: Instant) {
        let Wait::Running { since, left } = self.core.wait else {
            return;
        };
        let requested = deadline.saturating_duration_since(since);
        if requested > left {
            self.core.wait = Wait::Running {
                since,
                left: requested,
            };
        }
    }

    /// Reopens convergence for `requested` once its wait was judged over.
    pub(super) fn reopen(&mut self, requested: Rect) {
        if self.target == requested && matches!(self.core.wait, Wait::Over) {
            self.outcome = None;
            self.core.wait = Wait::Unsent;
        }
    }

    /// Starts the late-client measure afresh when an answer to the order is
    /// recorded and the observation contradicts it only after `threshold`
    /// from the first request, with no resend in between and the window not
    /// where the first request found it, or when the divergence ends a stable
    /// stretch (one that outlasted `hold` since the last request): that is a
    /// displacement after the window applied promptly, not a request still
    /// landing. A contradiction seen sooner, or with the window still where
    /// the first request found it, or after a resend whose refusal has not
    /// stood that long, may be the same request landing late, so its measure
    /// runs on. The displaced window is not judged late until it lands,
    /// whatever answer its correction gets.
    pub(super) fn restart_measure_after_answer(
        &mut self,
        now: Instant,
        threshold: Duration,
        hold: Duration,
        seen: Rect,
    ) {
        let stable = self.core.stable_since.is_some()
            && self
                .last_sent
                .is_some_and(|sent| now.saturating_duration_since(sent) >= hold);
        let contradicted_at_first_look =
            self.measure.first_sent == self.last_sent && Some(seen) != self.measure.first_seen;
        if self.outcome.is_some()
            && (stable || contradicted_at_first_look)
            && self.measure.aged(now, threshold)
        {
            self.measure.displace();
        }
    }

    pub(super) fn send(
        &mut self,
        window: WindowId,
        now: Instant,
        timeout: Duration,
        seen: Option<Rect>,
    ) -> Correction {
        self.core.send(now, timeout);
        self.last_sent = Some(now);
        self.measure.start(now, seen);
        self.outcome = None;
        Correction::RequestFrame {
            window,
            frame: self.requested_frame(),
            movement: self.core.movement.clone(),
        }
    }

    /// Whether the order, given up on while the window shows `seen`, is due
    /// again. It is re-armed once per observed frame: given up again at the
    /// frame it was re-armed at, it goes quiet instead.
    pub(super) fn rearm(&mut self, now: Instant, seen: Rect) -> bool {
        if !self.rearm_running {
            if self.gave_up == Some(GaveUp::Rearmed(seen)) {
                self.gave_up = Some(GaveUp::Quiet(seen));
                return false;
            }
            self.gave_up = Some(GaveUp::Resting(seen));
            self.rearm.record_failure(now);
            self.rearm_running = true;
        }
        let due = self.rearm.admit(now);
        if due {
            self.core.attempts = 0;
            self.rearm_running = false;
            self.gave_up = Some(GaveUp::Rearmed(seen));
        }
        due
    }

    /// Gives a quiet order a fresh budget when the window shows a frame
    /// other than the one it went quiet at.
    pub(super) fn wake(&mut self, seen: Rect) {
        if matches!(self.gave_up, Some(GaveUp::Quiet(at)) if at != seen) {
            self.gave_up = None;
            self.core.attempts = 0;
            self.rearm.record_success();
            self.rearm_running = false;
        }
    }
}
