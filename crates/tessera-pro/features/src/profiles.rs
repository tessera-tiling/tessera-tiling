// SPDX-License-Identifier: Elastic-2.0
//! The context-profile follower of the official build: the wall clock and the
//! network source the conditions read, the selector's memory and the user's
//! choice.

mod context;

use std::sync::Arc;
use std::time::Instant;

use tessera_app::platform::LoopWaker;
use tessera_app::runtime::wakeup::WakeUnavailable;
use tessera_app::{ContextProfilePort, ObservedContext};
use tessera_core::profiles::{
    ContextFacts, Explanation, Fact, NetworkSource, ProfileName, ProfileRule, SelectionState,
    UnknownReason, WallClock, next_change_after, select,
};

#[cfg(target_os = "linux")]
pub use context::NetworkManagerSource;
#[cfg(target_os = "macos")]
pub use context::SystemConfigurationSource;
pub use context::{SystemWallClock, local_time, network_source, wake_delay};

/// The follower of one session, woken through `waker` when the network changes.
pub fn follower(waker: Result<LoopWaker, WakeUnavailable>) -> Box<dyn ContextProfilePort> {
    let network = waker
        .ok()
        .and_then(|waker| network_source(move || waker.wake()))
        .map(Arc::from);
    Box::new(ProfileFollower::new(Arc::new(SystemWallClock), network))
}

/// The selector's memory, its sources, and when the facts must be read again.
pub struct ProfileFollower {
    state: SelectionState,
    clock: Arc<dyn WallClock + Send + Sync>,
    /// `None` where the platform has no network source; its conditions are
    /// then unknown.
    network: Option<Arc<dyn NetworkSource + Send + Sync>>,
    /// The earliest instant a waiting winner or a time condition changes.
    next_check: Option<Instant>,
    /// Why the active profile is what it is, as the selector last answered.
    explanation: Option<Explanation>,
}

impl ProfileFollower {
    /// A follower reading `clock` and, where there is one, `network`.
    pub fn new(
        clock: Arc<dyn WallClock + Send + Sync>,
        network: Option<Arc<dyn NetworkSource + Send + Sync>>,
    ) -> Self {
        Self {
            state: SelectionState::default(),
            clock,
            network,
            next_check: None,
            explanation: None,
        }
    }
}

impl ContextProfilePort for ProfileFollower {
    fn replace_name(&mut self, old: &ProfileName, new: Option<&ProfileName>) {
        self.state.replace_name(old, new);
    }
    fn facts(&self, session: ObservedContext) -> ContextFacts {
        ContextFacts {
            outputs: Fact::Known(session.outputs),
            local_time: self.clock.now_local(),
            focused_app: Fact::Known(session.focused_app),
            network: self
                .network
                .as_ref()
                .map_or(Fact::Unknown(UnknownReason::Unsupported), |source| {
                    source.current()
                }),
        }
    }
    fn follow(
        &mut self,
        rules: &[ProfileRule<'_>],
        session: ObservedContext,
        now: Instant,
    ) -> Option<ProfileName> {
        let facts = self.facts(session);
        let selection = select(rules, &facts, &mut self.state, now);
        let conditions: Vec<_> = rules
            .iter()
            .flat_map(|rule| rule.when.iter().cloned())
            .collect();
        let time_change = match facts.local_time {
            Fact::Known(local) => next_change_after(&conditions, local)
                .map(|minutes| now + wake_delay(&jiff::ZonedDateTime::now(), minutes)),
            Fact::Unknown(_) => None,
        };
        self.next_check = [selection.next_check, time_change]
            .into_iter()
            .flatten()
            .min();
        self.explanation = Some(selection.explanation);
        selection.active
    }

    fn forget(&mut self) {
        self.next_check = None;
        self.explanation = None;
    }

    fn next_check(&self) -> Option<Instant> {
        self.next_check
    }

    fn explanation(&self) -> Option<&Explanation> {
        self.explanation.as_ref()
    }

    fn manual(&self) -> Option<&ProfileName> {
        self.state.manual.as_ref()
    }

    fn choose(&mut self, manual: Option<ProfileName>) {
        self.state.manual = manual;
    }
}
