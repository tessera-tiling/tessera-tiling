// SPDX-License-Identifier: GPL-3.0-or-later
//! The signals a command settles on: the script answers at once with what it read and pushes
//! every later change as a signal, which the bridge judges under its deadline. The watch is armed
//! before the command goes out, so a signal pushed between the answer and the wait is kept.

use tessera_backend_bridge::BridgeSignal;
#[cfg(feature = "test-doubles")]
use tessera_core::layout::WindowId;

use super::KWinIpcClient;
use crate::protocol::observation_from_wire;
use crate::service::{Heard, Watch, Watched};

impl KWinIpcClient {
    /// Arms the watch of a command about to settle, before it goes out: a signal the script
    /// pushes between its answer and the wait is kept, not lost.
    pub(super) fn watch(&self, on: Watched) {
        self.shared.state().watch = Some(Watch::new(on));
    }

    pub(super) fn unwatch(&self) {
        self.shared.state().watch = None;
    }

    /// The next signal the armed watch heard, waiting at most until `until` on the injected
    /// clock; `None` when none came by then or the session is gone. Never blocks the service: the
    /// script pushes on its own thread.
    pub(super) fn next_heard(&self, until: std::time::Instant) -> Option<Heard> {
        let mut state = self.shared.state();
        loop {
            if let Some(heard) = state
                .watch
                .as_mut()
                .and_then(|watch| watch.heard.pop_front())
            {
                return Some(heard);
            }
            let now = self.shared.clock.now();
            if state.session.is_none() || now >= until {
                return None;
            }
            let (guard, waited) = self
                .shared
                .heard
                .wait_timeout(state, until - now)
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            state = guard;
            if waited.timed_out()
                && state
                    .watch
                    .as_ref()
                    .is_none_or(|watch| watch.heard.is_empty())
            {
                return None;
            }
        }
    }

    /// The next state signal of the watched command. Direct IPC tests also watch frames.
    pub(super) fn next_signal(&self, until: std::time::Instant) -> Option<BridgeSignal> {
        Some(match self.next_heard(until)? {
            Heard::State(observed) => BridgeSignal::State(observation_from_wire(observed)),
            #[cfg(feature = "test-doubles")]
            Heard::Frame(frame) => {
                let watched = self.shared.state().watch.as_ref().map(|watch| watch.on);
                let Some(Watched::Frame { window_id }) = watched else {
                    return None;
                };
                BridgeSignal::Frame {
                    window: WindowId::new(window_id),
                    frame,
                }
            }
        })
    }
}

#[cfg(test)]
mod tests;
