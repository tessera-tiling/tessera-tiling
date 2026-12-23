// SPDX-License-Identifier: GPL-3.0-or-later
//! The context-profile port: the follower that answers which profile is in
//! force, behind one engine the session asks on every tick.
//!
//! The session keeps reading what it observes (the connected outputs and the
//! focused application), deciding whether the access allows profiles and
//! applying a switch; the engine owns the wall clock, the network source, the
//! selector's memory and the user's explicit choice. The core build has none
//! ([`NoContextProfiles`]).
//!
//! Pattern: Strategy, with a Null Object for the core build.

use std::time::Instant;

use tessera_core::ApplicationIdentity;
use tessera_core::profiles::{ConnectedOutput, Explanation, ProfileName, ProfileRule};

/// What the session observes for the profile conditions.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ObservedContext {
    /// The connected outputs, each with its stored key and connector.
    pub outputs: Vec<ConnectedOutput>,
    /// The application of the focused window, `None` without one.
    pub focused_app: Option<ApplicationIdentity>,
}

/// The context-profile follower of one session.
///
/// Pattern: Strategy, with a Null Object ([`NoContextProfiles`]) for the core build.
pub trait ContextProfilePort {
    /// Completes `session` with the facts the engine reads itself, asks which of
    /// `rules` is in force at monotonic time `now`, and remembers why and when to
    /// look again. `None` is the base configuration.
    fn facts(&self, session: ObservedContext) -> tessera_core::profiles::ContextFacts {
        use tessera_core::profiles::{ContextFacts, Fact, UnknownReason};
        ContextFacts {
            outputs: Fact::Known(session.outputs),
            focused_app: Fact::Known(session.focused_app),
            local_time: Fact::Unknown(UnknownReason::Unsupported),
            network: Fact::Unknown(UnknownReason::Unsupported),
        }
    }
    /// Keep selection memory in step with a successful edit.
    fn replace_name(&mut self, old: &ProfileName, new: Option<&ProfileName>) {
        if self.manual() == Some(old) {
            self.choose(new.cloned());
        }
    }
    /// Selects a profile.
    fn follow(
        &mut self,
        rules: &[ProfileRule<'_>],
        session: ObservedContext,
        now: Instant,
    ) -> Option<ProfileName>;
    /// Forgets the last answer: nothing is followed until the next `follow`.
    fn forget(&mut self);
    /// When the facts must be read again without an event.
    fn next_check(&self) -> Option<Instant>;
    /// Why the active profile is what it is, as the last `follow` answered.
    fn explanation(&self) -> Option<&Explanation>;
    /// The profile the user chose, which wins until it is cleared.
    fn manual(&self) -> Option<&ProfileName>;
    /// Sets the user's choice, or clears it with `None`.
    fn choose(&mut self, manual: Option<ProfileName>);
}

/// No follower: the base configuration is always in force and a choice is ignored.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoContextProfiles;

impl ContextProfilePort for NoContextProfiles {
    fn follow(
        &mut self,
        _rules: &[ProfileRule<'_>],
        _session: ObservedContext,
        _now: Instant,
    ) -> Option<ProfileName> {
        None
    }

    fn forget(&mut self) {}

    fn next_check(&self) -> Option<Instant> {
        None
    }

    fn explanation(&self) -> Option<&Explanation> {
        None
    }

    fn manual(&self) -> Option<&ProfileName> {
        None
    }

    fn choose(&mut self, _manual: Option<ProfileName>) {}
}
