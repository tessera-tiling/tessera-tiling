// SPDX-License-Identifier: GPL-3.0-or-later
//! One conciliation tick: the comparison of every order with what the window system
//! reports, and the corrections, give-ups and verdicts it yields.

use std::collections::{HashMap, HashSet};
use std::time::Instant;

use crate::geometry::Rect;
use crate::layout::WindowId;
use crate::observed::WindowIntentKind;

use super::super::gate::Due;
use super::super::ledger::{Ledger, Slot, Standing};
use super::super::order::ObservedWindow;
use super::super::report::{Divergence, DivergenceKind, GiveUp, GiveUpAction, Reconciliation};
use super::super::settle::{RetryPolicy, SettleOutcome, SettleStatus};
use super::super::verdict::Verdict;

/// One `reconcile` pass: the accumulators the per-order judgments fill.
pub(super) struct Tick<'a> {
    pub(super) policy: RetryPolicy,
    pub(super) now: Instant,
    pub(super) issued: &'a mut u64,
    pub(super) slow: &'a mut HashSet<WindowId>,
    pub(super) result: Reconciliation,
    /// Frame orders that diverged and may be sent.
    pub(super) due: Vec<Due>,
    /// Windows whose frame request is still in flight.
    pub(super) moving: HashSet<WindowId>,
    pub(super) targets: HashMap<WindowId, Rect>,
}

impl Tick<'_> {
    /// Judges one order and returns whether to keep it (`false`: it ended).
    pub(super) fn judge(
        &mut self,
        key: (WindowId, Slot),
        ledger: &mut Ledger,
        seen: Option<&ObservedWindow>,
        held: &HashSet<WindowId>,
    ) -> bool {
        let window = key.0;
        let os_managed = matches!(ledger, Ledger::Frame(_)) && seen.is_some_and(|w| w.fullscreen);
        if held.contains(&window) || os_managed {
            if held.contains(&window)
                && let Ledger::Frame(frame) = &mut *ledger
                && frame.measurement.take().is_some()
            {
                frame.outcome = None;
                frame.core.attempts = 0;
                frame.core.wait = super::super::ledger::Wait::Unsent;
            }
            ledger.pause(self.now);
            return true;
        }
        ledger.resume(self.now);
        let Some(seen) = seen else {
            ledger.park_rearm();
            self.decide_missing(window);
            // A window nothing shows cannot confirm a one-off, and no plan
            // would drop it any more: it ends, or it would stay for ever. One
            // stale observation must not end it, so a request sent within the
            // settle deadline keeps it.
            let awaiting = ledger.last_sent().is_some_and(|sent| {
                self.now.saturating_duration_since(sent) < self.policy.settle_timeout
            });
            return !ledger.one_off() || awaiting;
        };
        if let Ledger::Frame(frame) = &mut *ledger {
            frame.finish_measurement(seen.frame);
        }
        match ledger.standing(seen, self.now) {
            Standing::Satisfied => {
                ledger.park_rearm();
                self.decide_satisfied(window, ledger)
            }
            Standing::Explained(outcome) => {
                ledger.park_rearm();
                self.decide_explained(window, ledger, outcome)
            }
            Standing::Waiting => self.decide_waiting(window, ledger),
            Standing::Quiet => {
                ledger.park_rearm();
                true
            }
            Standing::Diverged(kind) => self.decide_diverged(key, ledger, seen, kind),
        }
    }

    /// Whether the last request is recent enough that the window may still be
    /// about to move, so it holds the space it occupies.
    fn within_hold(&self, ledger: &Ledger) -> bool {
        ledger
            .last_sent()
            .is_some_and(|sent| self.now.saturating_duration_since(sent) < self.policy.hold())
    }

    /// A request not applied long after it was first sent: the window is
    /// already a late client, before it ever lands.
    fn note_unapplied(&mut self, window: WindowId, ledger: &Ledger) {
        if ledger.unapplied_for(self.now, self.policy.late_threshold()) {
            self.slow.insert(window);
        }
    }

    fn decide_missing(&mut self, window: WindowId) {
        let already_missing = self.result.divergences.last().is_some_and(|divergence| {
            divergence.window == window && divergence.kind == DivergenceKind::Missing
        });
        if !already_missing {
            self.result.divergences.push(Divergence {
                window,
                kind: DivergenceKind::Missing,
                attempts: 0,
                exhausted: false,
            });
        }
    }

    fn decide_satisfied(&mut self, window: WindowId, ledger: &mut Ledger) -> bool {
        if ledger.landed_late(self.now, self.policy.late_threshold()) {
            self.slow.insert(window);
        }
        ledger.record_satisfied(self.now) && !ledger.one_off()
    }

    fn decide_explained(
        &mut self,
        window: WindowId,
        ledger: &mut Ledger,
        outcome: SettleOutcome,
    ) -> bool {
        // A refusal that leaves the old frame in place may still land late:
        // for a while after its last request the window holds the space it
        // occupies, and once the request is old enough it is known to be late.
        if matches!(
            outcome.status,
            SettleStatus::Rejected | SettleStatus::Suppressed
        ) && self.within_hold(ledger)
        {
            if let Some(target) = ledger.requested_frame() {
                self.targets.insert(window, target);
            }
            self.moving.insert(window);
            self.note_unapplied(window, ledger);
        }
        // An answer that explained the window applied the request: a later
        // displacement is a new one, measured on its own. A request that took
        // long to show is a late client all the same.
        if !matches!(
            outcome.status,
            SettleStatus::Rejected | SettleStatus::Suppressed
        ) && ledger.landed_late(self.now, self.policy.late_threshold())
        {
            self.slow.insert(window);
        }
        ledger.record_explained(self.now);
        self.result.explained.push(outcome);
        !ledger.one_off()
    }

    fn decide_waiting(&mut self, window: WindowId, ledger: &Ledger) -> bool {
        self.note_unapplied(window, ledger);
        // Not applied long after the request: already a late client, before
        // it ever lands.
        if let Some(target) = ledger.requested_frame() {
            self.targets.insert(window, target);
            self.moving.insert(window);
        }
        if self.result.pending.last() != Some(&window) {
            self.result.pending.push(window);
        }
        true
    }

    /// Reports the give-up of the ledger's order once per generation.
    pub(super) fn report_give_up(&mut self, ledger: &mut Ledger, divergence: Divergence) {
        let Some(order) = divergence.kind.order() else {
            return;
        };
        if !ledger.report_give_up() {
            return;
        }
        let action = match divergence.kind {
            DivergenceKind::FrameMismatch {
                requested,
                observed,
            } => {
                let refusal = SettleOutcome {
                    window: divergence.window,
                    requested,
                    effective: observed,
                    status: SettleStatus::Rejected,
                };
                if Verdict::of(refusal).floor().is_some() {
                    GiveUpAction::Teach(refusal)
                } else {
                    GiveUpAction::Announce
                }
            }
            DivergenceKind::StillMapped => GiveUpAction::Release(WindowIntentKind::Minimized),
            DivergenceKind::WrongWorkspace { .. } => {
                GiveUpAction::Release(WindowIntentKind::Workspace)
            }
            DivergenceKind::Missing => return,
        };
        self.result.give_up.push(GiveUp {
            window: divergence.window,
            order,
            generation: ledger.generation(),
            movement: ledger.core().movement.clone(),
            action,
            divergence,
        });
    }

    fn decide_diverged(
        &mut self,
        key: (WindowId, Slot),
        ledger: &mut Ledger,
        seen: &ObservedWindow,
        kind: DivergenceKind,
    ) -> bool {
        let window = key.0;
        let frame_target = ledger.requested_frame();
        ledger.restart_measure_after_answer(
            self.now,
            self.policy.late_threshold(),
            self.policy.hold(),
            seen.frame,
        );
        if let Some(target) = frame_target {
            self.targets.insert(window, target);
        }
        // A frame order that diverges and is not explained by an answer has
        // not been applied yet, whatever was delivered: for a while after its
        // last request the window may still be about to move, so it holds the
        // space it occupies.
        if self.within_hold(ledger) {
            self.moving.insert(window);
            // An answer that does not explain the observation shows the
            // window applied the request promptly; only silence marks it late.
            if ledger.outcome().is_none() {
                self.note_unapplied(window, ledger);
            }
        }
        ledger.wake(seen.frame);
        ledger.refill_if_stable(self.now, self.policy.settle_timeout, self.issued);
        let mut exhausted = ledger.attempts() >= self.policy.max_attempts;
        if exhausted && ledger.adopts_user_change(kind) {
            return false;
        }
        // A frame order is the layout: after a cooldown the budget is given
        // back, so a window that kept the wrong frame is asked again, once
        // per frame it is seen at.
        if exhausted && self.policy.max_attempts > 0 && ledger.rearm(self.now, seen.frame) {
            exhausted = false;
        }
        if exhausted {
            ledger.end_wait();
        } else if let Some(target) = frame_target {
            // Whether and when a frame goes out depends on where the other
            // windows are observed, which is only known once every order was
            // judged.
            self.due.push(Due {
                key,
                target,
                workspace: seen.workspace,
                kind,
            });
            return true;
        } else {
            self.result.corrections.push(ledger.send(
                window,
                self.now,
                self.policy.settle_timeout,
                None,
            ));
        }
        let divergence = Divergence {
            window,
            kind,
            attempts: ledger.attempts(),
            exhausted,
        };
        self.result.divergences.push(divergence);
        if exhausted {
            self.report_give_up(ledger, divergence);
        }
        !(exhausted && ledger.one_off())
    }
}
