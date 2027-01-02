// SPDX-License-Identifier: GPL-3.0-or-later
use std::collections::HashSet;
use std::time::Instant;

use tessera_core::conciliation::GiveUpAction;
use tessera_core::layout::WindowId;

use super::{Decision, FrameConciliation};

impl FrameConciliation {
    /// Reconciles the conciliator's current orders with the latest
    /// observation and answers what the session must do.
    ///
    /// The windows a pointer drag holds (`held`) are the backend's to tell:
    /// the conciliator leaves them alone, and their deadlines wait for the
    /// release. An iconify or workspace order the conciliator gave up on
    /// stops overriding the observation, so its window is released, to be
    /// placed where the window manager really keeps it.
    pub(in crate::wiring) fn reconcile(
        &mut self,
        held: &HashSet<WindowId>,
        now: Instant,
    ) -> Decision {
        let reconciliation = self.conciliator.reconcile(&self.observed, held, now);
        let released = reconciliation
            .give_up
            .iter()
            .filter_map(|give_up| match give_up.action {
                GiveUpAction::Release(kind) => {
                    Some((give_up.window, kind, give_up.movement.clone()))
                }
                GiveUpAction::Teach(_) | GiveUpAction::Announce => None,
            })
            .collect();
        let corrections = reconciliation.corrections.clone();
        self.reconciliation = reconciliation;
        Decision {
            released,
            corrections,
        }
    }
}
