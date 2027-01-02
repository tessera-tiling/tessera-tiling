// SPDX-License-Identifier: GPL-3.0-or-later
use std::collections::{BTreeMap, HashMap, HashSet};
use std::time::Instant;

use crate::geometry::Rect;
use crate::layout::{Placement, WindowId};

use super::frame_ledger::{FrameLedger, FrameMeasurement};
use super::gate::Gate;
use super::ledger::{Ledger, Slot, Wait};
use super::order::{ObservedWindow, Order, StateOrder};
use super::report::{Correction, Divergence, DivergenceKind, OrderView, OrderWait, Reconciliation};
use super::settle::{RetryPolicy, SettleOutcome};
use super::verdict::Verdict;

mod moves;
mod tick;
use tick::Tick;

/// Decides which requests reach the backend, and when to stop asking.
///
/// Owns the ledger of orders, attempts, deadlines and outcomes.
#[derive(Debug)]
pub struct LayoutConciliator {
    policy: RetryPolicy,
    /// One entry per window and kind of order.
    orders: BTreeMap<(WindowId, Slot), Ledger>,
    last_sent: HashMap<WindowId, Option<Rect>>,
    /// The last generation handed out; never reused (see
    /// [`Self::generation`]).
    issued: u64,
    /// Windows seen applying a frame request long after it was sent. Only
    /// they hold the space they occupy while a neighbour asks for it (see
    /// [`Gate`]): a window that applies at once is never in the way.
    slow: HashSet<WindowId>,
    /// When to judge again a correction the gate held back: it has no
    /// request in flight, so no deadline of its own would wake the tick.
    retry_at: Option<Instant>,
}

impl LayoutConciliator {
    /// A conciliator with no orders, which spends `policy` on each one it is
    /// given.
    pub fn new(policy: RetryPolicy) -> Self {
        Self {
            policy,
            orders: BTreeMap::new(),
            last_sent: HashMap::new(),
            issued: 0,
            slow: HashSet::new(),
            retry_at: None,
        }
    }

    /// Sets the complete layout answer for the active workspace, all outputs
    /// together. A window absent from `placements` loses its planned frame
    /// order, so it is never corrected again (it floats, overflows, or left
    /// the workspace). A one-off order ([`Self::order_frame`]) is not the
    /// plan's: it stays until satisfied or given up. Planning the same frame
    /// again keeps its budget.
    pub fn plan_frames(&mut self, placements: &[Placement]) {
        let planned: HashSet<WindowId> = placements
            .iter()
            .map(|placement| placement.window)
            .collect();
        self.orders.retain(|&(window, _), ledger| match ledger {
            Ledger::Frame(frame) => frame.one_off || planned.contains(&window),
            Ledger::State(_) => true,
        });
        for placement in placements {
            self.issue(placement.window, Order::Frame(placement.frame));
            // The plan wants this frame now: it is the layout, not a one-off.
            if let Some(frame) = self.frame_ledger(placement.window) {
                frame.one_off = false;
            }
        }
    }

    /// Orders an iconify or a workspace move. Repeating the current order
    /// keeps its budget; a different one starts a new budget.
    pub fn order(&mut self, window: WindowId, order: StateOrder) {
        self.issue(window, order.into());
    }

    /// Orders a one-off frame outside the plan, like a floating window's move
    /// to another output. The conciliator sends it and keeps it, across
    /// [`Self::plan_frames`], until the window shows it or the budget is
    /// spent, so a later move by the user is adopted. Budget as in
    /// [`Self::order`]. Ordering the window's current frame order again
    /// changes nothing.
    pub fn order_frame(&mut self, window: WindowId, frame: Rect) {
        let order = Order::Frame(frame);
        if self.current(window, &order).is_none() {
            self.insert(window, order);
            if let Some(frame) = self.frame_ledger(window) {
                frame.one_off = true;
            }
        }
    }

    fn frame_ledger(&mut self, window: WindowId) -> Option<&mut FrameLedger> {
        self.orders
            .get_mut(&(window, Slot::Frame))
            .and_then(Ledger::as_frame_mut)
    }

    fn issue(&mut self, window: WindowId, order: Order) {
        if self.current(window, &order).is_none() {
            self.insert(window, order);
        }
    }

    /// The window's current order of `order`'s kind, if it is `order`.
    fn current(&self, window: WindowId, order: &Order) -> Option<&Ledger> {
        self.orders
            .get(&(window, Slot::of(*order)))
            .filter(|ledger| ledger.order() == *order)
    }

    /// Puts `order` in the ledger with a new generation and a fresh budget,
    /// replacing the window's order of that kind.
    fn insert(&mut self, window: WindowId, order: Order) {
        let generation = self.next_generation();
        let replaced = self.orders.insert(
            (window, Slot::of(order)),
            Ledger::new(order, generation, self.policy.rearm_backoff()),
        );
        if let Some(frame) = self.frame_ledger(window) {
            frame.replaced = replaced
                .as_ref()
                .and_then(Ledger::as_frame)
                .and_then(FrameLedger::may_land_at);
        }
    }

    fn next_generation(&mut self) -> u64 {
        self.issued += 1;
        self.issued
    }

    /// Gives `order` again on an explicit request, the user's own: unlike
    /// [`Self::order`], repeating the current order starts a fresh budget,
    /// even after it was given up. Callers that re-derive the same order on
    /// every pass (the layout plan, the window limit, the overflow policy)
    /// use [`Self::order`], so they cannot loop.
    pub fn reissue(&mut self, window: WindowId, order: StateOrder) {
        self.insert(window, order.into());
    }

    /// Starts a fresh budget for every standing frame order, on an explicit
    /// request of the user ("Reorganize windows now"). Planning the same frame
    /// again keeps the budget in use ([`Self::plan_frames`]), so a window whose
    /// orders were given up would never be sent its frame again; a request
    /// the user makes deliberately must be.
    pub fn renew_frames(&mut self) {
        let windows: Vec<WindowId> = self
            .orders
            .iter()
            .filter(|(_, ledger)| matches!(ledger, Ledger::Frame(_)))
            .map(|(&(window, _), _)| window)
            .collect();
        for window in windows {
            self.renew_frame(window);
        }
    }

    /// Starts a fresh budget for the window's standing frame order, when a
    /// change of Tessera's own (a decoration hide) moved its frame: the
    /// divergence it caused must not spend the attempts meant for the client.
    pub fn renew_frame(&mut self, window: WindowId) {
        let Some(ledger) = self.orders.get(&(window, Slot::Frame)) else {
            return;
        };
        let (order, one_off, movement) = (
            ledger.order(),
            ledger.one_off(),
            ledger.core().movement.clone(),
        );
        self.insert(window, order);
        if let Some(movement) = movement {
            self.orders
                .get_mut(&(window, Slot::Frame))
                .unwrap()
                .core_mut()
                .movement = Some(movement);
        }
        if let Some(frame) = self.frame_ledger(window) {
            frame.one_off = one_off;
        }
    }

    /// Drops the window's order of `order`'s kind, if it is `order`: Tessera
    /// no longer wants it, for example because its request could not be
    /// sent. Nothing is reported for it afterwards.
    pub fn withdraw(&mut self, window: WindowId, order: Order) -> bool {
        let pending = self.current(window, &order).is_some();
        if pending {
            self.orders.remove(&(window, Slot::of(order)));
        }
        pending
    }

    /// A replaced request cannot change the current order or its size evidence.
    pub fn accepts_outcome(&self, outcome: SettleOutcome) -> bool {
        self.orders
            .get(&(outcome.window, Slot::Frame))
            .is_some_and(|ledger| {
                !matches!(ledger.wait(), Wait::Unsent)
                    && ledger.requested_frame() == Some(outcome.requested)
                    && self.last_sent.get(&outcome.window) == Some(&Some(outcome.requested))
            })
    }

    /// Records a matching sent order; the verdict depends on the answer alone.
    pub fn settle(&mut self, outcome: SettleOutcome) -> Verdict {
        if !self.accepts_outcome(outcome) {
            return Verdict::Nothing;
        }
        if let Some(frame) = self.frame_ledger(outcome.window) {
            frame.record_outcome(outcome);
        }
        Verdict::of(outcome)
    }
    /// Extends a sent frame order to the backend's pending-confirmation deadline.
    ///
    /// The deadline applies only to the matching current frame order. A stale
    /// confirmation cannot extend a replacement order's wait.
    pub fn hold_frame_until(&mut self, window: WindowId, requested: Rect, deadline: Instant) {
        if let Some(frame) = self.frame_ledger(window)
            && frame.requested_frame() == requested
        {
            frame.hold_until(deadline);
        }
    }

    /// Reopens convergence for the frame order `requested` of `window` when its
    /// cause changed (a learned minimum or increment): the answer that
    /// explained it no longer does, so the next divergence is corrected again.
    ///
    /// Only the current order is reopened, and only once its wait has already
    /// been judged as over. A request still in flight keeps its deadline and
    /// its answer, and an order replaced since is left alone.
    pub fn reopen(&mut self, window: WindowId, requested: Rect) {
        if let Some(frame) = self.frame_ledger(window) {
            frame.reopen(requested);
        }
    }

    /// Gives one settled measurement attempt without changing the layout plan.
    pub fn measure_frame(
        &mut self,
        window: WindowId,
        original: Rect,
        target: Rect,
        purpose: super::frame_ledger::MeasurementPurpose,
    ) -> bool {
        let budget = self.policy.max_attempts;
        let last_sent = self.last_sent.get(&window).copied().flatten();
        let Some(frame) = self.frame_ledger(window) else {
            return false;
        };
        let active = frame.measurement.is_some_and(|measurement| {
            !matches!(
                measurement.purpose,
                super::frame_ledger::MeasurementPurpose::RecheckHeight
            ) || last_sent != Some(measurement.target)
                || !matches!(frame.core.wait, Wait::Unsent | Wait::Over)
        });
        if budget == 0 || frame.target != original || frame.one_off || active {
            return false;
        }
        frame.measurement = (target != original).then_some(FrameMeasurement { target, purpose });
        frame.core.attempts = budget - 1;
        frame.outcome = None;
        frame.core.wait = Wait::Unsent;
        true
    }

    /// Cancels a limit probe without changing the planned frame order.
    pub fn cancel_limit_measurement(&mut self, window: WindowId) {
        let Some(frame) = self.frame_ledger(window) else {
            return;
        };
        let Some(FrameMeasurement {
            purpose: super::frame_ledger::MeasurementPurpose::ConfirmLimit(first),
            ..
        }) = frame.measurement
        else {
            return;
        };
        frame.measurement = None;
        frame.outcome = Some(first);
        frame.core.wait = Wait::Over;
    }

    /// The planned frame that owns a current geometry measurement.
    pub fn planned_frame(&self, window: WindowId) -> Option<Rect> {
        self.orders.get(&(window, Slot::Frame))?.frame_target()
    }

    /// Compares every order with the observation and decides this tick's
    /// requests. A window in `held` (a drag in progress) gets no correction
    /// and no divergence, and its deadline stops until it is released.
    pub fn reconcile(
        &mut self,
        observed: &[ObservedWindow],
        held: &HashSet<WindowId>,
        now: Instant,
    ) -> Reconciliation {
        let observed: HashMap<WindowId, &ObservedWindow> = observed
            .iter()
            .map(|window| (window.window, window))
            .collect();
        let policy = self.policy;
        self.retry_at = None;
        let mut tick = Tick {
            policy,
            now,
            issued: &mut self.issued,
            slow: &mut self.slow,
            result: Reconciliation::default(),
            due: Vec::new(),
            moving: HashSet::new(),
            targets: HashMap::new(),
        };
        // First judge every order and fill the result, then drop the orders
        // that ended.
        let mut finished = Vec::new();
        for (&key, ledger) in &mut self.orders {
            let seen = observed.get(&key.0).copied();
            if !tick.judge(key, ledger, seen, held) {
                finished.push(key);
            }
        }
        let Tick {
            slow,
            mut result,
            due,
            moving,
            targets,
            ..
        } = tick;
        let retry = &mut self.retry_at;
        // A request delivered is not a frame applied: a window that asked for
        // space another window still holds, as observed, waits until that
        // window has left it (see [`Gate`]).
        let open = Gate::new(&due, &moving, &*slow, &targets, &observed).open();
        for (due, open) in due.into_iter().zip(open) {
            let window = due.key.0;
            let observed_frame = match due.kind {
                DivergenceKind::FrameMismatch { observed, .. } => Some(observed),
                _ => None,
            };
            let Some(ledger) = self.orders.get_mut(&due.key) else {
                continue;
            };
            if !open {
                ledger.end_expired_wait(now);
                *retry = Some(now + policy.settle_timeout / 4);
                if result.pending.last() != Some(&window) {
                    result.pending.push(window);
                }
                continue;
            }
            let correction = ledger.send(window, now, policy.settle_timeout, observed_frame);
            if let Correction::RequestFrame { window, frame, .. } = &correction {
                self.last_sent.insert(*window, Some(*frame));
            }
            result.corrections.push(correction);
            result.divergences.push(Divergence {
                window,
                kind: due.kind,
                attempts: ledger.attempts(),
                exhausted: false,
            });
        }
        // Window order, then slot order, whether or not the gate held some.
        result.corrections.sort_by_key(|correction| {
            let slot = match correction {
                Correction::RequestFrame { .. } => Slot::Frame,
                Correction::Iconify { .. } => Slot::Iconify,
                Correction::MoveToWorkspace { .. } => Slot::Workspace,
            };
            (correction.window(), slot)
        });
        // Stable: a window keeps its divergences in slot order.
        result
            .divergences
            .sort_by_key(|divergence| divergence.window);
        for key in finished {
            self.orders.remove(&key);
        }
        result
    }

    /// When the earliest outstanding request is due: the tick at that
    /// instant decides whether to send it again. A request paused by a drag
    /// has no deadline until the drag ends; one already judged (answered, or
    /// given up on) has none. `None` when nothing is awaited.
    pub fn next_deadline(&self) -> Option<Instant> {
        self.orders
            .values()
            .filter_map(|ledger| match ledger.wait() {
                Wait::Running { since, left } => Some(since + left),
                Wait::Unsent | Wait::Paused { .. } | Wait::Over => None,
            })
            .chain(self.orders.values().filter_map(Ledger::rearm_at))
            .chain(self.retry_at)
            .min()
    }

    /// Every order held, by window and kind, as of `now`. Reads only: it
    /// changes nothing the conciliator decides.
    #[must_use]
    pub fn orders_view(&self, now: Instant) -> Vec<OrderView> {
        self.orders
            .iter()
            .map(|(&(window, _), ledger)| OrderView {
                window,
                order: ledger.order(),
                generation: ledger.generation(),
                attempts: ledger.attempts(),
                wait: match ledger.wait() {
                    Wait::Unsent => OrderWait::Unsent,
                    Wait::Running { since, left } => OrderWait::Running {
                        due_in: (since + left).saturating_duration_since(now),
                    },
                    Wait::Paused { left } => OrderWait::Paused { left },
                    Wait::Over => OrderWait::Over,
                },
                outcome: ledger.outcome(),
                asked_at: ledger.as_frame().and_then(FrameLedger::asked_at),
                replaced: ledger.as_frame().and_then(|frame| frame.replaced),
                given_up: ledger.is_given_up(),
                slow: self.slow.contains(&window),
            })
            .collect()
    }

    /// Drops every order and outcome of a window, for example when the app
    /// observes its destruction. A later window with the same id starts clean.
    pub fn forget(&mut self, window: WindowId) {
        self.orders.retain(|&(owner, _), _| owner != window);
        self.last_sent.remove(&window);
        self.slow.remove(&window);
    }

    /// Invalidates sent-order identity when the backend session is replaced.
    pub fn reset_sent(&mut self) {
        self.last_sent.values_mut().for_each(|sent| *sent = None);
    }
    /// Invalidates a held window's old frame answers until a new request is sent.
    pub fn forget_drag(&mut self, window: WindowId) {
        self.forget(window);
        self.last_sent.insert(window, None);
    }

    /// The generation of the window's current order, if it is `order`: a
    /// number taken from one counter when the order is issued (first given,
    /// changed, dropped and given again, or [`Self::reissue`]d with the very
    /// same value) and again when its budget is given back after the order
    /// stayed steady (see [`Self::reconcile`]). Nothing else changes it, so
    /// planning the same frame again keeps it, and a caller that remembers
    /// something about an order can tell the same budget from a new one. A
    /// budget never spent is not refilled. Numbers are never reused, but
    /// they carry no order: compare for equality only, and only for the same
    /// window and order.
    pub fn generation(&self, window: WindowId, order: &Order) -> Option<u64> {
        self.current(window, order).map(Ledger::generation)
    }
}
