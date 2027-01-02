// SPDX-License-Identifier: GPL-3.0-or-later
use std::time::{Duration, Instant};

use crate::backoff::BackoffPolicy;
use crate::geometry::Rect;
use crate::layout::WindowId;
use crate::observed::WindowMove;

use super::frame_ledger::FrameLedger;
use super::order::{ObservedWindow, Order, StateOrder};
use super::report::{Correction, DivergenceKind};
use super::settle::SettleOutcome;

/// The kind of an order: a window holds at most one order of each kind.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(super) enum Slot {
    Frame,
    Iconify,
    Workspace,
}

impl Slot {
    pub(super) fn of(order: Order) -> Self {
        match order {
            Order::Frame(_) => Self::Frame,
            Order::Iconify => Self::Iconify,
            Order::Workspace(_) => Self::Workspace,
        }
    }
}

/// What every order shares: its budget, its deadline and its give-up.
#[derive(Debug)]
pub(super) struct Core {
    /// Requests sent since the order was set, or since the budget last
    /// refilled (see [`Ledger::refill_if_stable`]).
    pub(super) attempts: u8,
    /// What [`LayoutConciliator::generation`](super::LayoutConciliator::generation) reports: taken from the
    /// conciliator's counter when the order is issued, and again each time a
    /// stable stretch gives the spent budget back.
    pub(super) generation: u64,
    pub(super) movement: Option<WindowMove>,
    pub(super) wait: Wait,
    /// Since when the order has been satisfied or explained without a
    /// divergence in between; the next divergence takes it.
    pub(super) stable_since: Option<Instant>,
    /// The generation whose give-up was reported (`Reconciliation::give_up`).
    pub(super) reported: Option<u64>,
}

impl Core {
    pub(super) fn new(generation: u64) -> Self {
        Self {
            attempts: 0,
            generation,
            movement: None,
            wait: Wait::Unsent,
            stable_since: None,
            reported: None,
        }
    }

    pub(super) fn unless_waiting(&self, now: Instant, kind: DivergenceKind) -> Standing {
        let due = match self.wait {
            Wait::Unsent | Wait::Over => true,
            Wait::Running { since, left } => now.saturating_duration_since(since) >= left,
            // `reconcile` resumes the wait before asking; a paused request
            // keeps waiting.
            Wait::Paused { .. } => false,
        };
        if due {
            Standing::Diverged(kind)
        } else {
            Standing::Waiting
        }
    }

    /// Whether a stable stretch of at least `settle_timeout` ended with this
    /// call and the spent budget was given back.
    pub(super) fn refill_if_stable(&mut self, now: Instant, settle_timeout: Duration) -> bool {
        let stable = self
            .stable_since
            .take()
            .is_some_and(|since| now.saturating_duration_since(since) >= settle_timeout);
        let refill = stable && self.attempts > 0;
        if refill {
            self.attempts = 0;
        }
        refill
    }

    pub(super) fn send(&mut self, now: Instant, timeout: Duration) {
        self.attempts = self.attempts.saturating_add(1);
        self.wait = Wait::Running {
            since: now,
            left: timeout,
        };
    }

    pub(super) fn pause(&mut self, now: Instant) {
        self.wait = match self.wait {
            Wait::Running { since, left } => Wait::Paused {
                left: left.saturating_sub(now.saturating_duration_since(since)),
            },
            other => other,
        };
    }

    pub(super) fn resume(&mut self, now: Instant) {
        if let Wait::Paused { left } = self.wait {
            self.wait = Wait::Running { since: now, left };
        }
    }
}

/// Where a request stands in time.
#[derive(Clone, Copy, Debug)]
pub(super) enum Wait {
    /// No request was sent since the order was set or last satisfied.
    Unsent,
    /// A request was sent; its answer is due `left` after `since`.
    Running { since: Instant, left: Duration },
    /// A drag holds the window; `left` resumes when it is released.
    Paused { left: Duration },
    /// A request was sent and the order was judged for it: its answer explains
    /// the observation, or its budget is spent. Nothing is awaited and no
    /// deadline stands, but a late answer still counts.
    Over,
}

/// An iconify or workspace order and what the conciliator knows about it.
#[derive(Debug)]
pub(super) struct StateLedger {
    order: StateOrder,
    core: Core,
    /// What the order was found to diverge by when its budget ran out, to
    /// tell a later change by the user.
    given_up: Option<DivergenceKind>,
}

impl StateLedger {
    fn standing(&self, seen: &ObservedWindow, now: Instant) -> Standing {
        match self.order {
            StateOrder::Iconify if !seen.mapped => Standing::Satisfied,
            StateOrder::Iconify => self.core.unless_waiting(now, DivergenceKind::StillMapped),
            StateOrder::Workspace(expected) if seen.workspace == expected => Standing::Satisfied,
            StateOrder::Workspace(expected) => self.core.unless_waiting(
                now,
                DivergenceKind::WrongWorkspace {
                    expected,
                    observed: seen.workspace,
                },
            ),
        }
    }

    fn send(&mut self, window: WindowId, now: Instant, timeout: Duration) -> Correction {
        self.core.send(now, timeout);
        match self.order {
            StateOrder::Iconify => Correction::Iconify { window },
            StateOrder::Workspace(workspace) => Correction::MoveToWorkspace {
                window,
                workspace,
                movement: self.core.movement.clone(),
            },
        }
    }
}

/// One order and what the conciliator knows about it: a frame order carries
/// the late-client measure and the rearm cooldown, a state order the
/// give-up it is released by.
#[derive(Debug)]
pub(super) enum Ledger {
    Frame(Box<FrameLedger>),
    State(StateLedger),
}

/// How one order compares with this tick's observation.
pub(super) enum Standing {
    Satisfied,
    Explained(SettleOutcome),
    Waiting,
    Diverged(DivergenceKind),
    /// A frame order given up on twice at the frame the window still shows:
    /// accepted as settled, nothing is requested or reported.
    Quiet,
}

impl Ledger {
    pub(super) fn new(order: Order, generation: u64, rearm: BackoffPolicy) -> Self {
        let state = |order| {
            Self::State(StateLedger {
                order,
                core: Core::new(generation),
                given_up: None,
            })
        };
        match order {
            Order::Frame(frame) => {
                Self::Frame(Box::new(FrameLedger::new(frame, generation, rearm)))
            }
            Order::Iconify => state(StateOrder::Iconify),
            Order::Workspace(workspace) => state(StateOrder::Workspace(workspace)),
        }
    }

    pub(super) fn core(&self) -> &Core {
        match self {
            Self::Frame(ledger) => &ledger.core,
            Self::State(ledger) => &ledger.core,
        }
    }

    pub(super) fn core_mut(&mut self) -> &mut Core {
        match self {
            Self::Frame(ledger) => &mut ledger.core,
            Self::State(ledger) => &mut ledger.core,
        }
    }

    pub(super) fn as_frame(&self) -> Option<&FrameLedger> {
        match self {
            Self::Frame(ledger) => Some(ledger),
            Self::State(_) => None,
        }
    }

    pub(super) fn as_frame_mut(&mut self) -> Option<&mut FrameLedger> {
        match self {
            Self::Frame(ledger) => Some(ledger),
            Self::State(_) => None,
        }
    }

    pub(super) fn order(&self) -> Order {
        match self {
            Self::Frame(ledger) => Order::Frame(ledger.target),
            Self::State(ledger) => ledger.order.into(),
        }
    }

    /// The target of a frame order; `None` for a state order.
    pub(super) fn frame_target(&self) -> Option<Rect> {
        match self {
            Self::Frame(ledger) => Some(ledger.target),
            Self::State(_) => None,
        }
    }

    pub(super) fn requested_frame(&self) -> Option<Rect> {
        match self {
            Self::Frame(ledger) => Some(ledger.requested_frame()),
            Self::State(_) => None,
        }
    }

    pub(super) fn one_off(&self) -> bool {
        matches!(self, Self::Frame(ledger) if ledger.one_off)
    }

    pub(super) fn outcome(&self) -> Option<SettleOutcome> {
        match self {
            Self::Frame(ledger) => ledger.outcome,
            Self::State(_) => None,
        }
    }

    /// When the latest request for a frame order was sent: how long ago
    /// decides whether the window may still be about to apply it.
    pub(super) fn last_sent(&self) -> Option<Instant> {
        match self {
            Self::Frame(ledger) => ledger.last_sent,
            Self::State(_) => None,
        }
    }

    pub(super) fn attempts(&self) -> u8 {
        self.core().attempts
    }

    pub(super) fn generation(&self) -> u64 {
        self.core().generation
    }

    pub(super) fn wait(&self) -> Wait {
        self.core().wait
    }

    pub(super) fn is_given_up(&self) -> bool {
        let core = self.core();
        core.reported == Some(core.generation)
    }

    /// Marks the give-up of this generation reported; `false` when it
    /// already was.
    pub(super) fn report_give_up(&mut self) -> bool {
        let core = self.core_mut();
        let fresh = core.reported != Some(core.generation);
        core.reported = Some(core.generation);
        fresh
    }

    pub(super) fn standing(&self, seen: &ObservedWindow, now: Instant) -> Standing {
        match self {
            Self::Frame(ledger) => ledger.standing(seen, now),
            Self::State(ledger) => ledger.standing(seen, now),
        }
    }

    /// Records that the observation satisfies the order and returns whether
    /// the order stays in the ledger. A satisfied frame order stays, so a
    /// later displacement is corrected; it keeps its attempts, and only
    /// [`Self::refill_if_stable`] gives them back. A satisfied iconify or
    /// workspace order is dropped, so a later change by the user is adopted.
    pub(super) fn record_satisfied(&mut self, now: Instant) -> bool {
        match self {
            Self::Frame(ledger) => {
                ledger.core.movement = None;
                ledger.core.stable_since.get_or_insert(now);
                ledger.core.wait = Wait::Unsent;
                ledger.outcome = None;
                ledger.replaced = None;
                true
            }
            Self::State(_) => false,
        }
    }

    /// Notes that an answer explained the observation: the order is stable
    /// from now, and its wait is judged over.
    pub(super) fn record_explained(&mut self, now: Instant) {
        self.core_mut().stable_since.get_or_insert(now);
        self.end_wait();
    }

    /// Whether an exhausted order is dropped because the user acted on the
    /// window after it was given up (the user's change is adopted). An
    /// iconify or workspace order is judged by how the observation fails it:
    /// the first exhausted tick records that, and a different failure later
    /// (the user moved the window to yet another workspace) ends the order,
    /// silently. A frame order stays: it is the layout, and it is corrected
    /// whenever the layout and the window disagree.
    pub(super) fn adopts_user_change(&mut self, kind: DivergenceKind) -> bool {
        match self {
            Self::Frame(_) => false,
            Self::State(ledger) => {
                let changed = ledger.given_up.is_some_and(|given_up| given_up != kind);
                ledger.given_up = Some(kind);
                changed
            }
        }
    }

    /// A divergence ends the stable stretch. If the order had been satisfied
    /// or explained for at least `settle_timeout`, the divergence is a new
    /// event (the user moved the window, the layout changed under it) and
    /// gets a fresh budget; otherwise it spends the one in use. A refill of
    /// a budget with nothing spent changes nothing, so it keeps the
    /// generation; a real one takes the next from `issued`.
    pub(super) fn refill_if_stable(
        &mut self,
        now: Instant,
        settle_timeout: Duration,
        issued: &mut u64,
    ) {
        if self.core_mut().refill_if_stable(now, settle_timeout) {
            if let Self::Frame(ledger) = self {
                ledger.rearm.record_success();
                ledger.rearm_running = false;
            }
            *issued += 1;
            self.core_mut().generation = *issued;
        }
    }

    /// Whether a frame order whose budget is spent rests long enough to try
    /// again, so its budget is refilled. The first call after a give-up
    /// starts the cooldown. Iconify and workspace orders are released instead.
    pub(super) fn rearm(&mut self, now: Instant, seen: Rect) -> bool {
        match self {
            Self::Frame(ledger) => ledger.rearm(now, seen),
            Self::State(_) => false,
        }
    }

    /// See [`FrameLedger::wake`]; a state order never goes quiet.
    pub(super) fn wake(&mut self, seen: Rect) {
        if let Self::Frame(ledger) = self {
            ledger.wake(seen);
        }
    }

    /// When the cooldown of a given-up frame order ends, if one runs.
    pub(super) fn rearm_at(&self) -> Option<Instant> {
        match self {
            Self::Frame(ledger) => ledger.rearm.next_at().filter(|_| ledger.rearm_running),
            Self::State(_) => None,
        }
    }

    /// Stops the cooldown clock while the window is held or missing; the
    /// next give-up judged starts it again.
    pub(super) fn park_rearm(&mut self) {
        if let Self::Frame(ledger) = self {
            ledger.rearm_running = false;
        }
    }

    pub(super) fn send(
        &mut self,
        window: WindowId,
        now: Instant,
        timeout: Duration,
        seen: Option<Rect>,
    ) -> Correction {
        match self {
            Self::Frame(ledger) => ledger.send(window, now, timeout, seen),
            Self::State(ledger) => ledger.send(window, now, timeout),
        }
    }

    /// Whether a frame order was satisfied long after its first request went
    /// out: the window applies requests late. Starts the next stretch afresh.
    pub(super) fn landed_late(&mut self, now: Instant, threshold: Duration) -> bool {
        match self {
            Self::Frame(ledger) => ledger.measure.landed_late(now, threshold),
            Self::State(_) => false,
        }
    }

    /// See [`FrameLedger::restart_measure_after_answer`]; a state order has
    /// no measure.
    pub(super) fn restart_measure_after_answer(
        &mut self,
        now: Instant,
        threshold: Duration,
        hold: Duration,
        seen: Rect,
    ) {
        if let Self::Frame(ledger) = self {
            ledger.restart_measure_after_answer(now, threshold, hold, seen);
        }
    }

    /// Whether a frame request first sent at least `threshold` ago is still
    /// not applied: the window is already late, whether or not it ever lands.
    pub(super) fn unapplied_for(&self, now: Instant, threshold: Duration) -> bool {
        match self {
            Self::Frame(ledger) => ledger.measure.unapplied_for(now, threshold),
            Self::State(_) => false,
        }
    }

    /// Ends the wait of a request that was judged for the last time, so its
    /// deadline stops. An order never sent has no wait to end, and answers to
    /// it stay ignored.
    pub(super) fn end_wait(&mut self) {
        let core = self.core_mut();
        if let Wait::Running { .. } = core.wait {
            core.wait = Wait::Over;
        }
    }

    /// Ends the wait of a request whose deadline has passed and that is due
    /// again but not sent this tick: an expired wait is judged as an over
    /// one, and its past deadline must not mask a later wake. A wait still
    /// running keeps its deadline.
    pub(super) fn end_expired_wait(&mut self, now: Instant) {
        let core = self.core_mut();
        if let Wait::Running { since, left } = core.wait
            && now.saturating_duration_since(since) >= left
        {
            core.wait = Wait::Over;
        }
    }

    pub(super) fn pause(&mut self, now: Instant) {
        self.park_rearm();
        self.core_mut().pause(now);
    }

    pub(super) fn resume(&mut self, now: Instant) {
        self.core_mut().resume(now);
    }
}
