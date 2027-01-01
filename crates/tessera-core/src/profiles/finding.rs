// SPDX-License-Identifier: GPL-3.0-or-later
//! What the facts say of the conditions of a profile, with the values that tell a person why the
//! profile applies or not.

use serde::{Deserialize, Serialize};

use super::{
    Condition, ConnectedOutput, ContextFacts, Fact, LocalTime, NetworkCondition, OutputsCondition,
    TimeCondition, Trigger, UnknownReason,
};

/// One condition against the facts. A connected output has the name of its connector, when it has
/// one. A pattern of the profile stays as the file has it.
///
/// [`Network`](Self::Network) holds the name of the Wi-Fi network in use: it is for the page of the
/// session and stays out of logs and reports.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum Finding {
    Connected(Vec<String>),
    /// The outputs that are missing among those that must all be connected.
    NotConnected(Vec<String>),
    /// The outputs of which one must be connected.
    NoneConnected(Vec<String>),
    AtLeast {
        connected: usize,
        least: u32,
    },
    AtMost {
        connected: usize,
        most: u32,
    },
    InTime {
        now: LocalTime,
        when: TimeCondition,
    },
    OutOfTime {
        now: LocalTime,
        when: TimeCondition,
    },
    InFocus(String),
    NotInFocus(String),
    Network(String),
    OtherNetwork(String),
    Interface(String),
    OtherInterface(String),
    NoNetwork,
    /// The profile asks for this Wi-Fi name, and the system does not tell the name in use.
    NameUnknown(String, UnknownReason),
    Unknown(Trigger, UnknownReason),
}

/// What keeps a profile with the conditions `when` from applying: each condition that fails, in
/// their order. When all hold, what makes it apply: each condition.
#[must_use]
pub fn findings(when: &[Condition], facts: &ContextFacts) -> Vec<Finding> {
    let failed: Vec<_> = when.iter().filter(|c| !c.holds(facts)).collect();
    let told = if failed.is_empty() {
        when.iter().collect()
    } else {
        failed
    };
    let mut found = Vec::new();
    for condition in told {
        let finding = condition.finding(facts);
        if finding != Finding::NoNetwork || !found.contains(&Finding::NoNetwork) {
            found.push(finding);
        }
    }
    found
}

impl Condition {
    fn finding(&self, facts: &ContextFacts) -> Finding {
        let holds = self.holds(facts);
        let unknown = |reason: &UnknownReason| Finding::Unknown(self.trigger(), *reason);
        match self {
            Self::Outputs(test) => match &facts.outputs {
                Fact::Known(outputs) => test.finding(outputs),
                Fact::Unknown(reason) => unknown(reason),
            },
            Self::Time(when) => match (facts.local_time, when.clone()) {
                (Fact::Known(now), when) if holds => Finding::InTime { now, when },
                (Fact::Known(now), when) => Finding::OutOfTime { now, when },
                (Fact::Unknown(reason), _) => unknown(&reason),
            },
            Self::FocusedApp(app) => match &facts.focused_app {
                Fact::Known(_) if holds => Finding::InFocus(app.pattern.clone()),
                Fact::Known(_) => Finding::NotInFocus(app.pattern.clone()),
                Fact::Unknown(reason) => unknown(reason),
            },
            Self::Network(NetworkCondition::Ssid(wanted)) => {
                let ssid = match &facts.network {
                    Fact::Known(network) => &network.ssid,
                    Fact::Unknown(reason) => &Fact::Unknown(*reason),
                };
                match ssid {
                    Fact::Known(Some(name)) if holds => Finding::Network(name.clone()),
                    Fact::Known(Some(_)) => Finding::OtherNetwork(wanted.clone()),
                    Fact::Known(None) => Finding::NoNetwork,
                    Fact::Unknown(reason) => Finding::NameUnknown(wanted.clone(), *reason),
                }
            }
            Self::Network(NetworkCondition::Interface(wanted)) => match &facts.network {
                Fact::Known(network) => match &network.interface {
                    Some(name) if holds => Finding::Interface(name.clone()),
                    Some(_) => Finding::OtherInterface(wanted.clone()),
                    None => Finding::NoNetwork,
                },
                Fact::Unknown(reason) => unknown(reason),
            },
        }
    }
}

impl OutputsCondition {
    fn finding(&self, outputs: &[ConnectedOutput]) -> Finding {
        let connected = outputs.len();
        let label = |name: &String| {
            let output = outputs.iter().find(|output| output.named(name))?;
            Some(output.connector.as_ref().unwrap_or(name).clone())
        };
        match self {
            Self::ConnectedAll(names) => {
                let missing = names.iter().filter(|name| label(name).is_none());
                let missing: Vec<_> = missing.cloned().collect();
                if missing.is_empty() {
                    Finding::Connected(names.iter().filter_map(label).collect())
                } else {
                    Finding::NotConnected(missing)
                }
            }
            Self::ConnectedAny(names) => {
                let found: Vec<_> = names.iter().filter_map(label).collect();
                if found.is_empty() {
                    Finding::NoneConnected(names.clone())
                } else {
                    Finding::Connected(found)
                }
            }
            Self::CountAtLeast(least) => Finding::AtLeast {
                connected,
                least: *least,
            },
            Self::CountAtMost(most) => Finding::AtMost {
                connected,
                most: *most,
            },
        }
    }
}
