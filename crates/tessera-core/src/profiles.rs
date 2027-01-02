// SPDX-License-Identifier: GPL-3.0-or-later
//! Context profiles: the names and condition grammar the profile selector reads.

use std::collections::BTreeSet;

use crate::model::RuleSelector;

mod clock;
mod finding;
mod select;

pub use clock::{WallClock, next_change_after};
pub use finding::{Finding, findings};

pub use select::{
    ConnectedOutput, ContextFacts, Explanation, FOCUSED_APP_HOLD, Fact, LocalTime, NetworkFacts,
    NetworkSource, ProfileRule, Reason, Selection, SelectionState, Trigger, UnknownReason, Verdict,
    select, verdicts,
};

/// A profile name: 1 to [`ProfileName::MAX_LEN`] characters of `[a-z0-9-]`.
#[derive(
    Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, serde::Serialize, serde::Deserialize,
)]
pub struct ProfileName(String);

impl ProfileName {
    pub const MAX_LEN: usize = 64;

    pub fn parse(text: &str) -> Result<Self, InvalidProfileName> {
        if text.is_empty() {
            return Err(InvalidProfileName::Empty);
        }
        if let Some(bad) = text
            .chars()
            .find(|c| !(c.is_ascii_lowercase() || c.is_ascii_digit() || *c == '-'))
        {
            return Err(InvalidProfileName::Character(bad));
        }
        if text.len() > Self::MAX_LEN {
            return Err(InvalidProfileName::TooLong { max: Self::MAX_LEN });
        }
        Ok(Self(text.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Why a profile name is refused.
#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error)]
pub enum InvalidProfileName {
    #[error("empty")]
    Empty,
    #[error("longer than {max}")]
    TooLong { max: usize },
    #[error("character {0:?}")]
    Character(char),
}

/// One test of a context fact; a profile's conditions must all hold.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Condition {
    Outputs(OutputsCondition),
    Time(TimeCondition),
    /// The focused application, with the identity grammar of window rules.
    FocusedApp(RuleSelector),
    Network(NetworkCondition),
}

/// A test of the connected outputs, named by storage key or connector name.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum OutputsCondition {
    ConnectedAll(Vec<String>),
    ConnectedAny(Vec<String>),
    CountAtLeast(u32),
    CountAtMost(u32),
}

/// Local weekdays and a wall-time range; `to` before `from` crosses midnight.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct TimeCondition {
    pub days: BTreeSet<Weekday>,
    pub from: LocalMinute,
    pub to: LocalMinute,
}

#[derive(
    serde::Serialize,
    serde::Deserialize,
    Clone,
    Copy,
    Debug,
    Eq,
    Hash,
    Ord,
    PartialEq,
    PartialOrd,
    strum::Display,
    strum::EnumString,
    strum::IntoStaticStr,
    strum::VariantArray,
)]
#[strum(serialize_all = "lowercase")]
pub enum Weekday {
    Mon,
    Tue,
    Wed,
    Thu,
    Fri,
    Sat,
    Sun,
}

impl Weekday {
    /// Monday to Sunday.
    pub const ALL: &'static [Self] = <Self as strum::VariantArray>::VARIANTS;

    /// The day before.
    pub fn previous(self) -> Self {
        Self::ALL[(self as usize + Self::ALL.len() - 1) % Self::ALL.len()]
    }
}

/// A local wall time with minute precision, midnight by default.
#[derive(
    serde::Serialize,
    serde::Deserialize,
    Clone,
    Copy,
    Debug,
    Default,
    Eq,
    Hash,
    Ord,
    PartialEq,
    PartialOrd,
)]
pub struct LocalMinute(u16);

impl LocalMinute {
    /// `None` unless `hour < 24` and `minute < 60`.
    pub fn from_hm(hour: u8, minute: u8) -> Option<Self> {
        (hour < 24 && minute < 60).then(|| Self(u16::from(hour) * 60 + u16::from(minute)))
    }

    /// Minutes since local midnight, `0..1440`.
    pub fn minute_of_day(self) -> u16 {
        self.0
    }
}

impl std::fmt::Display for LocalMinute {
    /// `HH:MM`, as the configuration writes it.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:02}:{:02}", self.0 / 60, self.0 % 60)
    }
}

/// A glob over the network of the primary connection.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum NetworkCondition {
    Ssid(String),
    Interface(String),
}
