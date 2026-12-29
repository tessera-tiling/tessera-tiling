// SPDX-License-Identifier: GPL-3.0-or-later
//! A mutation that waits for an observation, and what confirms it.

use std::time::Instant;

use tessera_control::{Expectation, Response};
use tessera_core::layout::WindowId;
use tessera_core::model::OutputId;
use tokio::sync::oneshot;

use crate::wiring::App;

/// A mutation that waits for an observation.
pub(super) struct Pending {
    /// Empty: a policy-owned change, confirmed by the absence of divergence on `arranged`.
    pub(super) expectations: Vec<Expectation>,
    /// The outputs the change arranged.
    pub(super) arranged: Vec<OutputId>,
    /// The change is stored on an output whose windows have no room to show it.
    pub(super) crowded: bool,
    pub(super) due: Instant,
    /// Only a snapshot observed after the request can confirm it.
    pub(super) observed_after: u64,
    /// An undo that left what was changed after the agent.
    pub(super) in_part: bool,
    pub(super) reply: oneshot::Sender<Response>,
    pub(super) script_refusal: Option<crate::wiring::ControlSwapResult>,
}

impl Pending {
    pub(super) fn confirmed(&self, session: &App) -> bool {
        self.observed(session)
            && self.expectations.iter().all(|e| e.holds(session))
            && (self.arranged().is_empty() || session.pending_custom_layouts() == 0)
            && self.diverged(session).is_empty()
    }

    pub(super) fn observed(&self, session: &App) -> bool {
        session.observation_count() > self.observed_after
    }

    /// The outputs whose windows confirm the change: none when it has expectations of its own.
    pub(super) fn arranged(&self) -> &[OutputId] {
        if self.expectations.is_empty() {
            &self.arranged
        } else {
            &[]
        }
    }

    /// The windows off the plan on the outputs of a policy-owned change. A window the session
    /// no longer knows has no output to rule it out. Before an observation none is known.
    pub(super) fn diverged(&self, session: &App) -> Vec<WindowId> {
        if !self.expectations.is_empty() || !self.observed(session) {
            return Vec::new();
        }
        let state = session.state();
        let mut windows: Vec<_> = session
            .divergences()
            .iter()
            .map(|divergence| divergence.window)
            .filter(|id| {
                state
                    .window(*id)
                    .is_none_or(|window| self.arranged.contains(&window.output()))
            })
            .collect();
        windows.dedup();
        windows
    }
}
