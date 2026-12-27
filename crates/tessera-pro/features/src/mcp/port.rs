// SPDX-License-Identifier: Elastic-2.0
//! The MCP listener of one session on a local endpoint, behind the core's listener port.

use std::cell::RefCell;
use std::time::Instant;

use super::listener::{McpFollower, McpHost, McpHostError, stop_on_loss, tick_jobs};
use crate::access::{Access, ProFeature};
use tessera_app::control::PendingOps;
use tessera_app::platform::LoopWaker;
use tessera_app::runtime::wakeup::WakeUnavailable;
use tessera_app::wiring::App;
use tessera_app::{McpListenerPort, PageHost};
use tessera_control::{SessionFacts, StateView};
use tessera_i18n::Localizer;
use tessera_mcp::port::SessionChangeTopic;
use tessera_ui::hud::HudNotice;

/// Cached per-app rule summary `(enabled, [(pattern, rule_ids)])` to avoid redundant broadcasts.
type CachedRulesSummary = (
    bool,
    Vec<(String, Vec<String>)>,
    Vec<tessera_control::MonitorAssignmentView>,
);

fn rules_changed(previous: &mut Option<CachedRulesSummary>, session: &App) -> bool {
    let summary = (
        session.floating_is_blacklist(),
        session
            .floating_rules()
            .into_iter()
            .map(|(id, titles)| (id.to_owned(), titles.to_vec()))
            .collect(),
        session.monitor_assignments(),
    );
    let changed = previous.as_ref().is_some_and(|old| old != &summary);
    *previous = Some(summary);
    changed
}

/// The listener the configuration asks for, and what it is observed to do.
pub(super) struct McpPort {
    /// What the listener needs to wake the loop; without one it cannot start
    /// and the wake channel's error is what gets reported.
    waker: Result<LoopWaker, WakeUnavailable>,
    log: tessera_mcp::agent_log::AgentLog,
    follower: McpFollower,
    /// The session's access to MCP on the previous tick.
    last_access: Option<Access>,
    last_state: Option<StateView>,
    last_rules: Option<CachedRulesSummary>,
    last_config: Option<Option<serde_json::Value>>,
}

impl McpPort {
    pub(super) fn new(waker: Result<LoopWaker, WakeUnavailable>) -> Self {
        Self {
            log: {
                let wake = waker.clone();
                tessera_mcp::agent_log::AgentLog::new(move || {
                    if let Ok(w) = &wake {
                        w.wake();
                    }
                })
            },
            waker,
            follower: McpFollower::default(),
            last_access: None,
            last_state: None,
            last_rules: None,
            last_config: None,
        }
    }
}

impl McpListenerPort for McpPort {
    /// Starts, stops or re-policies the listener when the configuration
    /// changed since the last tick (a reload, or the preferences), tells the
    /// preferences what it observes and announces agents coming and going.
    /// A missing waker (the wake channel failed) is a listener failure: the
    /// session's backend already served it.
    fn follow(
        &mut self,
        session: &RefCell<App>,
        pending: &RefCell<PendingOps>,
        localizer: &Localizer,
        feedback: &mut Vec<HudNotice>,
    ) {
        let access: Access = session
            .borrow()
            .feature_gate(ProFeature::Mcp.feature())
            .into();
        if self.last_access == Some(Access::Available)
            && access != Access::Available
            && let session = session.borrow()
            && let Err(error) = PageHost::require(&*session, ProFeature::Mcp.feature())
            && let Some(host) = self.follower.take_host()
        {
            stop_on_loss(host, &mut pending.borrow_mut(), &session, &error);
        }
        self.last_access = Some(access);
        if session.borrow_mut().take_mcp_retry_request() {
            self.follower.retry();
        }
        let had_host = self.follower.host().is_some();
        let waker = self.waker.clone();
        let error = self
            .follower
            .follow(session.borrow().config(), access, localizer, |policy| {
                let waker = require_waker(waker)?;
                McpHost::start_logged(
                    &tessera_mcp::ipc::endpoint()?,
                    policy,
                    waker,
                    std::sync::Arc::new(tessera_mcp::ipc::verify_peer),
                    Default::default(),
                    self.log.clone(),
                )
            });
        let presentation_mode = session.borrow().state().presentation_mode;
        if !presentation_mode {
            feedback.extend(error.map(|error| HudNotice::listener_failed(error.render(localizer))));
        }
        if had_host && self.follower.host().is_none() {
            pending.borrow_mut().fail_all(
                &session.borrow(),
                tessera_core::mcp::UnconfirmedReason::ConnectionClosed,
            );
        }
        session.borrow_mut().set_agent_activity(self.log.snapshot());
        let failure = self.follower.failure().map(|error| error.render(localizer));
        session
            .borrow_mut()
            .set_mcp_listener(self.follower.state(), failure);
        if !presentation_mode && let Some(count) = self.follower.agent_notice(Instant::now()) {
            feedback.push(HudNotice::new(
                tessera_ui::HudMessage::McpAgentsChanged(count),
                localizer,
            ));
        }
    }

    /// Runs the queued MCP jobs on the session, on this thread. A read
    /// answers now; a mutation answers when a later reconcile confirms it.
    fn run_jobs(&self, session: &RefCell<App>, pending: &RefCell<PendingOps>) {
        if let Some(host) = self.follower.host() {
            let mut pending = pending.borrow_mut();
            let mut session = session.borrow_mut();
            // The listener's own per-tick bound: what it refused as `busy`
            // never reaches here, and a queue that refills while the session
            // works is left for the next tick instead of holding this one.
            let policy = host.policy();
            let permits = |name: &str| policy.permits_name(name);
            for job in tick_jobs(host.requests()) {
                pending.submit(&mut session, &permits, job, Instant::now());
            }
        }
    }

    /// Publishes `SessionChangeTopic` notifications when session state,
    /// rules, or config changed since the previous tick.
    fn notify_changes(&mut self, session: &RefCell<App>) {
        let Some(host) = self.follower.host() else {
            self.last_state = None;
            self.last_rules = None;
            self.last_config = None;
            return;
        };
        let session = session.borrow();
        let state = StateView::new(session.state());
        if let Some(prev) = &self.last_state
            && *prev != state
        {
            host.notify_change(SessionChangeTopic::State);
        }
        self.last_state = Some(state);

        if rules_changed(&mut self.last_rules, &session) {
            host.notify_change(SessionChangeTopic::Rules);
        }

        let config = session.preferences_json();
        if let Some(prev) = &self.last_config
            && *prev != config
        {
            host.notify_change(SessionChangeTopic::Config);
        }
        self.last_config = Some(config);
    }
}

fn require_waker(waker: Result<LoopWaker, WakeUnavailable>) -> Result<LoopWaker, McpHostError> {
    Ok(waker?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_wake_channel_stays_a_wake_error() {
        let error = require_waker(Err(WakeUnavailable::Missing)).unwrap_err();
        assert!(matches!(
            error,
            McpHostError::Wake(WakeUnavailable::Missing)
        ));
    }
}

#[cfg(test)]
mod rule_change_tests {
    use super::rules_changed;
    use tessera_app_test_support::harness::{fixture_with, snapshot};

    const CONFIG: &str =
        "workspace-assignments:\n  - id: editor\n    monitor: {key: port-a, name: Studio}\n";

    #[test]
    fn editing_a_monitor_rule_notifies_subscribers_once() {
        let before = fixture_with(CONFIG, Some(snapshot()));
        let after = fixture_with(&CONFIG.replace("id: editor", "id: notes"), Some(snapshot()));
        let mut cached = None;
        assert!(!rules_changed(&mut cached, &before.session));
        assert!(rules_changed(&mut cached, &after.session));
        assert!(!rules_changed(&mut cached, &after.session));
    }

    #[test]
    fn unplugging_the_saved_monitor_changes_the_rules_topic() {
        let mut connected = snapshot();
        let before = fixture_with(CONFIG, Some(connected.clone()));
        connected.outputs[0].connected = false;
        let after = fixture_with(CONFIG, Some(connected));
        let mut cached = None;
        assert!(!rules_changed(&mut cached, &before.session));
        assert!(rules_changed(&mut cached, &after.session));
        assert!(!rules_changed(&mut cached, &after.session));
    }
}
