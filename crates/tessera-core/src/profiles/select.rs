// SPDX-License-Identifier: GPL-3.0-or-later
//! Context facts, condition evaluation and the pure profile selector.

use std::cmp::Reverse;
use std::time::{Duration, Instant};

use super::{
    Condition, LocalMinute, NetworkCondition, OutputsCondition, ProfileName, TimeCondition, Weekday,
};
use crate::model::ApplicationIdentity;

/// How long a profile activated by a focused-application condition stays
/// before another automatic switch.
pub const FOCUSED_APP_HOLD: Duration = Duration::from_secs(10);

/// Why a fact is not known; a condition over it is false.
#[derive(
    serde::Serialize, serde::Deserialize, Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd,
)]
pub enum UnknownReason {
    Unsupported,
    PermissionMissing,
    ServiceAbsent,
    NotYetObserved,
}

/// A context fact as the platform reports it, never inferred.
#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, Eq, PartialEq)]
pub enum Fact<T> {
    Known(T),
    Unknown(UnknownReason),
}

impl<T> Fact<T> {
    pub fn is_known(&self) -> bool {
        matches!(self, Self::Known(_))
    }
    fn known(&self) -> Option<&T> {
        match self {
            Self::Known(value) => Some(value),
            Self::Unknown(_) => None,
        }
    }

    fn unknown(&self) -> Option<UnknownReason> {
        match self {
            Self::Known(_) => None,
            Self::Unknown(reason) => Some(*reason),
        }
    }
}

/// A connected output.
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, Eq, PartialEq)]
pub struct ConnectedOutput {
    /// Its storage key, the keys of earlier builds and its connector.
    pub names: Vec<String>,
    /// Its connector, when the platform has one.
    pub connector: Option<String>,
}

impl ConnectedOutput {
    pub(super) fn named(&self, name: &str) -> bool {
        self.names.iter().any(|own| own == name)
    }
}

/// The local weekday and wall time.
#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, Eq, PartialEq)]
pub struct LocalTime {
    pub day: Weekday,
    pub minute: LocalMinute,
}

/// The primary connection: its interface, and its SSID when it is wireless.
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, Eq, PartialEq)]
pub struct NetworkFacts {
    pub interface: Option<String>,
    pub ssid: Fact<Option<String>>,
}

/// The primary connection as the platform reports it. A source keeps the
/// value current from the platform's change notifications, never by polling,
/// and wakes the daemon when it changes.
pub trait NetworkSource {
    fn current(&self) -> Fact<NetworkFacts>;
}

/// Everything the conditions read.
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, Eq, PartialEq)]
pub struct ContextFacts {
    pub outputs: Fact<Vec<ConnectedOutput>>,
    pub local_time: Fact<LocalTime>,
    pub focused_app: Fact<Option<ApplicationIdentity>>,
    pub network: Fact<NetworkFacts>,
}

/// The kind of fact a condition reads.
#[derive(
    Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, serde::Serialize, serde::Deserialize,
)]
pub enum Trigger {
    Outputs,
    Time,
    FocusedApp,
    Network,
}

impl Trigger {
    /// How long the facts must stay stable before a profile they select activates.
    pub const fn settle(self) -> Duration {
        match self {
            Self::Outputs => Duration::from_secs(2),
            Self::Time => Duration::ZERO,
            Self::FocusedApp => Duration::from_millis(1500),
            Self::Network => Duration::from_secs(5),
        }
    }
}

impl Condition {
    pub fn trigger(&self) -> Trigger {
        match self {
            Self::Outputs(_) => Trigger::Outputs,
            Self::Time(_) => Trigger::Time,
            Self::FocusedApp(_) => Trigger::FocusedApp,
            Self::Network(_) => Trigger::Network,
        }
    }

    /// Whether the condition holds; a condition over an unknown fact is false.
    pub fn holds(&self, facts: &ContextFacts) -> bool {
        match self {
            Self::Outputs(outputs) => facts.outputs.known().is_some_and(|o| outputs.holds(o)),
            Self::Time(time) => facts.local_time.known().is_some_and(|t| time.holds(*t)),
            Self::FocusedApp(selector) => {
                matches!(facts.focused_app.known(), Some(Some(app)) if selector.matches(app))
            }
            Self::Network(network) => facts.network.known().is_some_and(|n| network.holds(n)),
        }
    }

    /// Why the fact this condition reads is unknown, if it is.
    pub fn unknown_fact(&self, facts: &ContextFacts) -> Option<UnknownReason> {
        match self {
            Self::Outputs(_) => facts.outputs.unknown(),
            Self::Time(_) => facts.local_time.unknown(),
            Self::FocusedApp(_) => facts.focused_app.unknown(),
            Self::Network(NetworkCondition::Ssid(_)) => match &facts.network {
                Fact::Known(network) => network.ssid.unknown(),
                Fact::Unknown(reason) => Some(*reason),
            },
            Self::Network(NetworkCondition::Interface(_)) => facts.network.unknown(),
        }
    }
}

impl OutputsCondition {
    fn holds(&self, outputs: &[ConnectedOutput]) -> bool {
        let connected = |name: &String| outputs.iter().any(|output| output.named(name));
        let count = u64::try_from(outputs.len()).unwrap_or(u64::MAX);
        match self {
            Self::ConnectedAll(names) => names.iter().all(connected),
            Self::ConnectedAny(names) => names.iter().any(connected),
            Self::CountAtLeast(min) => count >= u64::from(*min),
            Self::CountAtMost(max) => count <= u64::from(*max),
        }
    }
}

impl TimeCondition {
    /// `[from, to)` on one of `days`; a range crossing midnight belongs to the
    /// day it starts.
    pub fn holds(&self, now: LocalTime) -> bool {
        let minute = now.minute;
        if self.from < self.to {
            self.days.contains(&now.day) && self.from <= minute && minute < self.to
        } else {
            (self.days.contains(&now.day) && minute >= self.from)
                || (self.days.contains(&now.day.previous()) && minute < self.to)
        }
    }
}

impl NetworkCondition {
    fn holds(&self, network: &NetworkFacts) -> bool {
        match self {
            Self::Ssid(glob) => {
                matches!(&network.ssid, Fact::Known(Some(ssid)) if glob_match::glob_match(glob, ssid))
            }
            Self::Interface(glob) => network
                .interface
                .as_deref()
                .is_some_and(|interface| glob_match::glob_match(glob, interface)),
        }
    }
}

/// What the selector reads of one valid profile, in declaration order.
#[derive(Clone, Copy, Debug)]
pub struct ProfileRule<'a> {
    pub name: &'a ProfileName,
    pub priority: u8,
    /// Every condition must hold.
    pub when: &'a [Condition],
}

impl ProfileRule<'_> {
    fn settle(&self) -> Duration {
        self.when
            .iter()
            .map(|condition| condition.trigger().settle())
            .max()
            .unwrap_or(Duration::ZERO)
    }
}

/// The selector's memory between calls.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct SelectionState {
    /// The user's explicit choice; wins while it names a valid profile.
    pub manual: Option<ProfileName>,
    active: Option<ProfileName>,
    hold_until: Option<Instant>,
    /// The waiting winner and the instant it started winning.
    pending: Option<(Option<ProfileName>, Instant)>,
}

/// Why the active profile is what it is.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Reason {
    Manual,
    Matched,
    NoMatch,
    /// A different winner waits for its settle time.
    Settling,
    /// A different winner waits for the focused-application hold.
    Held,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Explanation {
    pub reason: Reason,
    /// The unknown facts the profiles read, sorted, each once.
    pub unknown: Vec<(Trigger, UnknownReason)>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Selection {
    /// `None` is the base configuration.
    pub active: Option<ProfileName>,
    /// The profile that wins on the current facts.
    pub candidate: Option<ProfileName>,
    /// When to call `select` again for a waiting winner.
    pub next_check: Option<Instant>,
    pub explanation: Explanation,
}

/// Picks the active profile: the manual choice, else the highest-priority
/// match (ties to the earliest declared), after settle times and the
/// focused-application hold.
pub fn select(
    rules: &[ProfileRule<'_>],
    facts: &ContextFacts,
    state: &mut SelectionState,
    now: Instant,
) -> Selection {
    let mut unknown: Vec<_> = rules
        .iter()
        .flat_map(|rule| rule.when)
        .filter_map(|condition| Some((condition.trigger(), condition.unknown_fact(facts)?)))
        .collect();
    unknown.sort_unstable();
    unknown.dedup();
    let find = |name: &ProfileName| rules.iter().find(|rule| rule.name == name);
    let selection = |active: Option<ProfileName>, candidate, next_check, reason| Selection {
        active,
        candidate,
        next_check,
        explanation: Explanation {
            reason,
            unknown: unknown.clone(),
        },
    };

    if let Some(manual) = state.manual.clone().filter(|name| find(name).is_some()) {
        state.active = Some(manual.clone());
        state.pending = None;
        state.hold_until = None;
        return selection(Some(manual.clone()), Some(manual), None, Reason::Manual);
    }

    let winner = matching_rule(rules, facts);
    let candidate = winner.map(|rule| rule.name.clone());
    let matched = if candidate.is_some() {
        Reason::Matched
    } else {
        Reason::NoMatch
    };
    if candidate == state.active {
        state.pending = None;
        return selection(candidate.clone(), candidate, None, matched);
    }

    let since = match &state.pending {
        Some((pending, since)) if *pending == candidate => *since,
        _ => {
            state.pending = Some((candidate.clone(), now));
            now
        }
    };
    // Leaving a profile waits on its triggers too, so an output flap or a
    // focus blip does not drop it.
    let settle = winner
        .map(ProfileRule::settle)
        .into_iter()
        .chain(
            state
                .active
                .as_ref()
                .and_then(find)
                .map(ProfileRule::settle),
        )
        .max()
        .unwrap_or(Duration::ZERO);
    let settled = since + settle;
    let ready = state.hold_until.map_or(settled, |hold| hold.max(settled));
    if now < ready {
        let reason = if ready > settled {
            Reason::Held
        } else {
            Reason::Settling
        };
        return selection(state.active.clone(), candidate, Some(ready), reason);
    }

    state.active = candidate.clone();
    state.pending = None;
    state.hold_until = winner
        .filter(|rule| {
            rule.when
                .iter()
                .any(|condition| condition.trigger() == Trigger::FocusedApp)
        })
        .map(|_| now + FOCUSED_APP_HOLD);
    selection(candidate.clone(), candidate, None, matched)
}

fn matching_rule<'a, 'b>(
    rules: &'a [ProfileRule<'b>],
    facts: &ContextFacts,
) -> Option<&'a ProfileRule<'b>> {
    rules
        .iter()
        .enumerate()
        .filter(|(_, rule)| rule.when.iter().all(|condition| condition.holds(facts)))
        .min_by_key(|(index, rule)| (Reverse(rule.priority), *index))
        .map(|(_, rule)| rule)
}

/// How one rule relates to the current choice and observations.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Verdict {
    Active,
    Waiting,
    Preceded(ProfileName),
    Failed(Vec<(Trigger, Option<UnknownReason>)>),
}

/// Evaluates conditions in declaration order, including those of a manual choice.
/// The active name is supplied by the follower so settling never implies activation.
#[must_use]
pub fn verdicts(
    rules: &[ProfileRule<'_>],
    facts: &ContextFacts,
    active: Option<&ProfileName>,
) -> Vec<Verdict> {
    let first = matching_rule(rules, facts);
    rules
        .iter()
        .map(|rule| {
            let failures: Vec<_> = rule
                .when
                .iter()
                .filter(|c| !c.holds(facts))
                .map(|c| (c.trigger(), c.unknown_fact(facts)))
                .collect();
            if !failures.is_empty() {
                Verdict::Failed(failures)
            } else if active == Some(rule.name) {
                Verdict::Active
            } else if let Some(other) = first.filter(|other| other.name != rule.name) {
                Verdict::Preceded(other.name.clone())
            } else {
                Verdict::Waiting
            }
        })
        .collect()
}

impl SelectionState {
    /// Carries the active and pending choices through a rename or deletion.
    pub fn replace_name(&mut self, old: &ProfileName, new: Option<&ProfileName>) {
        for choice in [&mut self.manual, &mut self.active] {
            if choice.as_ref() == Some(old) {
                *choice = new.cloned();
            }
        }
        if let Some((choice, _)) = &mut self.pending
            && choice.as_ref() == Some(old)
        {
            *choice = new.cloned();
        }
    }
}
