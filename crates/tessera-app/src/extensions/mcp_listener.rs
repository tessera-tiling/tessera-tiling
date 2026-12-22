// SPDX-License-Identifier: GPL-3.0-or-later
//! The MCP listener port of one session, and the Null Object of a build without one.

use std::cell::RefCell;

use tessera_i18n::Localizer;
use tessera_ui::hud::HudNotice;
use tessera_ui::preferences::McpListenerState;

use crate::control::PendingOps;
use crate::wiring::App;

/// The MCP listener of one session, followed by the loop on every tick: it
/// starts, stops or re-policies as the configuration and the access ask, runs
/// its queued jobs on the session and publishes the session's changes.
///
/// Pattern: Strategy, with a Null Object ([`NoMcpListener`]) for a build without one.
pub trait McpListenerPort {
    /// Follows the configuration and the access, tells the session the listener
    /// state it observes and adds what the user is owed to `feedback`.
    fn follow(
        &mut self,
        session: &RefCell<App>,
        pending: &RefCell<PendingOps>,
        localizer: &Localizer,
        feedback: &mut Vec<HudNotice>,
    );
    /// Runs the queued jobs on the session, on the loop's thread. A read answers
    /// now; a mutation answers when a later reconcile confirms it.
    fn run_jobs(&self, session: &RefCell<App>, pending: &RefCell<PendingOps>);
    /// Publishes what changed in the session since the previous tick.
    fn notify_changes(&mut self, session: &RefCell<App>);
}

/// Why a build has no MCP listener: the status and the notice name this reason.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum McpUnavailable {
    /// The build has no MCP server: the core build, on every operating system.
    NotInBuild,
    /// The build has an MCP server, but this operating system cannot host it.
    Platform,
}

impl McpUnavailable {
    /// The listener state an asked-for listener shows for this reason.
    const fn state(self) -> McpListenerState {
        match self {
            Self::NotInBuild => McpListenerState::NotInBuild,
            Self::Platform => McpListenerState::Unsupported,
        }
    }
}

/// No listener: the preferences show the switch as unavailable, for the reason
/// the builder gave, while the configuration asks for one, and no socket is made.
#[derive(Debug)]
pub struct NoMcpListener {
    /// Why there is no listener.
    reason: McpUnavailable,
    /// Whether the last tick observed the listener as unavailable.
    unsupported: bool,
}

impl NoMcpListener {
    /// No listener, for `reason`.
    pub fn new(reason: McpUnavailable) -> Self {
        Self {
            reason,
            unsupported: false,
        }
    }
}

impl McpListenerPort for NoMcpListener {
    /// The unavailable status is announced once, on the tick it appears.
    fn follow(
        &mut self,
        session: &RefCell<App>,
        _pending: &RefCell<PendingOps>,
        localizer: &Localizer,
        feedback: &mut Vec<HudNotice>,
    ) {
        let unsupported = session.borrow().config().mcp_enabled();
        let state = if unsupported {
            self.reason.state()
        } else {
            McpListenerState::Stopped
        };
        let presentation_mode = session.borrow().state().presentation_mode;
        session.borrow_mut().set_mcp_listener(state, None);
        if !presentation_mode {
            feedback.extend(
                unsupported_feedback(self.unsupported, state, localizer).map(HudNotice::from),
            );
        }
        self.unsupported = unsupported;
    }

    /// Without a listener there is no queue.
    fn run_jobs(&self, _session: &RefCell<App>, _pending: &RefCell<PendingOps>) {}

    /// Without a listener there are no change notifications to emit.
    fn notify_changes(&mut self, _session: &RefCell<App>) {}
}

/// The feedback one observation owes: the status line of `state`, shown when the
/// listener becomes unavailable and not again while it stays so.
fn unsupported_feedback(
    was_unsupported: bool,
    state: McpListenerState,
    localizer: &Localizer,
) -> Option<String> {
    (!was_unsupported)
        .then(|| state.status_message_id())
        .flatten()
        .map(|id| id.text(localizer))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The announcement fires on entering the unavailable state, once, and says
    /// the preferences status text of the reason.
    #[test]
    fn the_unsupported_listener_is_announced_once_on_the_transition() {
        let localizer = Localizer::with_locale("en");
        for reason in [McpUnavailable::NotInBuild, McpUnavailable::Platform] {
            let state = reason.state();
            let status = state.status_message_id().map(|id| id.text(&localizer));
            assert!(status.is_some(), "{reason:?} has a status line");
            for (was, is, expected) in [
                (false, state, status.clone()),
                (true, state, None),
                (true, McpListenerState::Stopped, None),
                (false, McpListenerState::Stopped, None),
            ] {
                assert_eq!(
                    unsupported_feedback(was, is, &localizer),
                    expected,
                    "was {was}, is {is:?}"
                );
            }
        }
    }

    /// Only the build that has a server but not on this system blames the system.
    #[test]
    fn each_reason_names_its_own_status() {
        assert_eq!(
            McpUnavailable::NotInBuild.state().status_message_id(),
            Some(tessera_i18n::ids::UI_PREFERENCES_MCP_STATUS_NOT_IN_BUILD)
        );
        assert_eq!(
            McpUnavailable::Platform.state().status_message_id(),
            Some(tessera_i18n::ids::UI_PREFERENCES_MCP_STATUS_UNSUPPORTED)
        );
    }
}
