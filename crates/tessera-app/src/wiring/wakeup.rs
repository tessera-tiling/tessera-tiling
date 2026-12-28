// SPDX-License-Identifier: GPL-3.0-or-later
//! What the controller loop sleeps on.

use tessera_backend::WakeDescriptor;

use super::*;

impl App {
    /// The backend's readiness descriptor, when its adapter has one; once stopped, only the
    /// one that still has something to say ([`tessera_backend::BackendSession::surface_wake_fd`]).
    pub fn wake_fd(&self) -> Option<WakeDescriptor<'_>> {
        if self.stopped() {
            return self.backend.surface_wake_fd();
        }
        self.backend.wake_fd()
    }

    /// What a stopped session still does with its connection.
    pub(crate) fn deliver_surface_presses(&self) -> bool {
        self.backend.deliver_surface_presses()
    }

    /// Whether the backend was re-opened since the last call. A re-opened
    /// backend has a new readiness descriptor, so the loop that sleeps on
    /// [`Self::wake_fd`] must watch the new one.
    pub fn take_backend_reopened(&mut self) -> bool {
        std::mem::take(&mut self.backend_reopened)
    }

    /// The nearest instant at which this session has work that no backend
    /// event announces: the backend's own deadline (a debounce, events
    /// already buffered), the conciliator's (an outstanding request's settle
    /// timeout), the scheduled return to a workspace and the decoration
    /// policy's waits and retries, the scheduled save of the remembered
    /// layouts, the end of the wait for the system's tiler after a drop, and the timeout
    /// of a window session restore. A pending
    /// custom layout, or a script being loaded, is polled at the fixed interval only when its
    /// evaluator has no waker.
    pub fn next_deadline(&self) -> Option<Instant> {
        if self.stopped() {
            return [self.store.save_due(), self.backend.surface_deadline()]
                .into_iter()
                .flatten()
                .min();
        }
        let running = self.layouts.pending_jobs() > 0 || self.layouts.checking_scripts();
        let layouts = (running && !self.layouts.has_waker())
            .then(|| self.clock.now() + tessera_core::timing::POLL_INTERVAL);
        [
            self.backend.next_deadline(),
            self.monitors.wait_deadline(),
            crate::platform::integration_deadline(),
            if self.monitors.held() {
                None
            } else {
                self.frames.conciliator.next_deadline()
            },
            self.pending_workspace_return
                .map(|pending| pending.deadline()),
            self.decorations_deadline(),
            self.store.save_due(),
            self.recovery.due,
            self.problems
                .deadline(self.state.presentation_mode || self.first_page_shows()),
            self.sync_deadline(),
            self.drop_hold.deadline(),
            self.profiles.next_check(),
            self.restore_deadline(),
            self.seat_deadline(),
            self.swap_confirmation_deadline(),
            layouts,
        ]
        .into_iter()
        .flatten()
        .min()
    }
}

#[cfg(test)]
mod tests {
    use super::super::session_helpers::session_with_config;
    use super::*;
    /// The wait for the system's tiler ends at an instant nothing announces: the loop wakes
    /// for it.
    #[test]
    fn a_held_drop_asks_for_its_deadline() {
        let (_dir, mut session) = session_with_config("");
        assert_eq!(session.next_deadline(), None);
        let until = session.clock.now() + Duration::from_millis(400);
        session
            .drop_hold
            .hold(tessera_backend::events::drop_hold::HeldDrop {
                window: WindowId::new(7),
                target: tessera_backend::DropTarget::Unknown,
                until,
            });
        assert_eq!(session.next_deadline(), Some(until));
    }
}
