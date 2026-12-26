// SPDX-License-Identifier: GPL-3.0-or-later
//! A state-based double of the context-profile port: the core selector over a
//! wall clock the test moves, with no network source.

use std::sync::Arc;
use std::time::{Duration, Instant};

use tessera_app::{ContextProfilePort, ObservedContext};
use tessera_core::profiles::{
    ContextFacts, Explanation, Fact, ProfileName, ProfileRule, SelectionState, UnknownReason,
    WallClock, next_change_after, select,
};

use crate::FakeWallClock;

/// A follower that reads `clock` and knows no network. A time boundary is
/// looked at again a whole number of minutes later.
pub struct FakeContextProfiles {
    clock: Arc<FakeWallClock>,
    state: SelectionState,
    next_check: Option<Instant>,
    explanation: Option<Explanation>,
}

impl FakeContextProfiles {
    /// A follower that reads `clock`.
    pub fn new(clock: Arc<FakeWallClock>) -> Self {
        Self {
            clock,
            state: SelectionState::default(),
            next_check: None,
            explanation: None,
        }
    }
}

impl ContextProfilePort for FakeContextProfiles {
    fn replace_name(&mut self, old: &ProfileName, new: Option<&ProfileName>) {
        self.state.replace_name(old, new);
    }
    fn facts(&self, session: ObservedContext) -> ContextFacts {
        ContextFacts {
            outputs: Fact::Known(session.outputs),
            local_time: self.clock.now_local(),
            focused_app: Fact::Known(session.focused_app),
            network: Fact::Unknown(UnknownReason::Unsupported),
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
                .map(|minutes| now + Duration::from_secs(60 * u64::from(minutes))),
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
