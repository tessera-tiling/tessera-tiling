// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_core::conciliation::{ObservedWindow, Reconciliation, SettleOutcome, Verdict};
use tessera_core::layout::WindowId;
use tessera_core::observed::Window;
use tessera_core::{Session, WorkspaceId};

use super::FrameConciliation;

impl FrameConciliation {
    pub(in crate::wiring) fn accept_drag_outcome(
        &mut self,
        outcome: tessera_backend::GeometryOutcome,
    ) -> bool {
        if !self.drag_forgotten.contains(&outcome.window) {
            return true;
        }
        if !self
            .conciliator
            .accepts_outcome(crate::wiring::effects::geometry::settle_outcome(outcome))
        {
            return false;
        }
        self.drag_forgotten.remove(&outcome.window);
        true
    }

    /// Takes a fresh inventory read.
    ///
    /// The answers to requests sent before this read are learned now: the
    /// read is at least as recent as each of them.
    pub(in crate::wiring) fn capture(&mut self, snapshot: &tessera_backend::Snapshot) {
        for outcome in self.unobserved_outcomes.drain(..) {
            self.conciliator.settle(outcome);
        }
        self.observed = snapshot
            .windows
            .iter()
            .map(|window| ObservedWindow {
                window: window.window,
                frame: window.frame,
                workspace: window.membership.workspace_or(snapshot.workspace),
                // A window on another Space is not on screen, as a minimized one is not.
                mapped: !window.state.iconic.is_known_true()
                    && !window.state.off_space.is_known_true(),
                // A maximized window is owned by the window manager like a fullscreen one.
                fullscreen: window.state.fullscreen.is_known_true()
                    || window.state.maximized.is_known_true(),
            })
            .collect();
    }

    /// An answer that came after the latest inventory read: the conciliator
    /// learns it with the next read (see [`Self::capture`]).
    pub(in crate::wiring) fn record_unobserved(&mut self, outcome: SettleOutcome) {
        self.unobserved_outcomes.push(outcome);
    }

    /// An answer the latest inventory read already covers: a
    /// `GeometryReconciled` event, drained in the same backend tick as that
    /// read.
    pub(in crate::wiring) fn record_settle(&mut self, outcome: SettleOutcome) -> Verdict {
        self.conciliator.settle(outcome)
    }

    /// The windows as the latest inventory read reported them.
    pub(in crate::wiring) fn observed(&self) -> &[ObservedWindow] {
        &self.observed
    }

    /// The conciliator's decision for the latest reconciliation.
    pub(in crate::wiring) fn reconciliation(&self) -> &Reconciliation {
        &self.reconciliation
    }

    /// Records the windows `workspace` tiles in `windows`: the set the plan
    /// being committed covers.
    pub(in crate::wiring) fn record_membership(&mut self, state: &Session) {
        let workspace = state.workspace;
        let ids = state
            .windows
            .values()
            .filter(|window| tiled_on(state, window, workspace))
            .map(Window::id);
        match &mut self.membership {
            Some((recorded, set)) => {
                *recorded = workspace;
                set.clear();
                set.extend(ids);
            }
            None => self.membership = Some((workspace, ids.collect())),
        }
    }

    /// Whether `windows` tile on `workspace` another set than the one the
    /// plan covers: the inventory alone brought or took a window away. False
    /// before any plan, and for another workspace, whose switch owes its own
    /// relayout.
    pub(in crate::wiring) fn membership_differs(
        &self,
        state: &Session,
        workspace: WorkspaceId,
        windows: &[Window],
    ) -> bool {
        let Some((recorded, set)) = &self.membership else {
            return false;
        };
        let mut tiled = windows
            .iter()
            .filter(|window| tiled_on(state, window, workspace));
        *recorded == workspace
            && (tiled.clone().count() != set.len()
                || tiled.any(|window| !set.contains(&window.id())))
    }

    /// Forgets the window-limit iconifies and the placed fullscreens of the windows that are gone.
    pub(in crate::wiring) fn retain_windows(&mut self, mut keep: impl FnMut(WindowId) -> bool) {
        self.window_limit_iconified.retain(|window| keep(*window));
        self.placed_fullscreen.retain(|window| keep(*window));
    }
}

/// Whether `window` takes a tiling slot on `workspace`, consulting pending
/// intents: the core placement projection plus effective membership.
fn tiled_on(state: &Session, window: &Window, workspace: WorkspaceId) -> bool {
    state.window_placement(window).is_tiled()
        && state.effective_membership(window).contains(workspace)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn own_windows_do_not_count_as_tiled_membership() {
        let mut window = Window::new(
            WindowId::new(1),
            tessera_core::OutputId::new(1),
            WorkspaceId::new(1),
        );
        window.observed.own_process = tessera_core::observed::Observed::Known(true);

        assert!(!tiled_on(
            &tessera_core::Session::default(),
            &window,
            WorkspaceId::new(1)
        ));
    }
}
