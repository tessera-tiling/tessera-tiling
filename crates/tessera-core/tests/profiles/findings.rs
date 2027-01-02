// SPDX-License-Identifier: GPL-3.0-or-later
//! What the facts say of each kind of condition, with the values a person needs to read.

use tessera_core::profiles::{Finding, findings};

use super::*;

fn desk() -> ContextFacts {
    ContextFacts {
        outputs: Fact::Known(vec![
            output("eDP-1"),
            ConnectedOutput {
                names: vec!["del-a0b1".to_owned(), "DP-1".to_owned()],
                connector: Some("DP-1".to_owned()),
            },
        ]),
        local_time: Fact::Known(at(Weekday::Tue, 20, 0)),
        focused_app: app("zoom.us"),
        network: Fact::Known(NetworkFacts {
            interface: Some("wlan0".to_owned()),
            ssid: Fact::Known(Some("Office-5G".to_owned())),
        }),
    }
}

fn names(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| (*name).to_owned()).collect()
}

fn outputs(test: OutputsCondition) -> Condition {
    Condition::Outputs(test)
}

fn hours(from: u8, to: u8) -> TimeCondition {
    TimeCondition {
        days: BTreeSet::from([Weekday::Tue]),
        from: minute(from, 0),
        to: minute(to, 0),
    }
}

fn focused(pattern: &str) -> Condition {
    Condition::FocusedApp(RuleSelector::new(IdentityField::AppId, pattern))
}

fn ssid(glob: &str) -> Condition {
    Condition::Network(NetworkCondition::Ssid(glob.to_owned()))
}

fn interface(glob: &str) -> Condition {
    Condition::Network(NetworkCondition::Interface(glob.to_owned()))
}

#[test]
fn each_kind_of_condition_says_its_values_when_it_holds_and_when_it_does_not() {
    use OutputsCondition::{ConnectedAll, ConnectedAny, CountAtLeast, CountAtMost};
    let now = at(Weekday::Tue, 20, 0);
    for (condition, expected) in [
        (
            outputs(ConnectedAll(names(&["del-a0b1", "eDP-1"]))),
            Finding::Connected(names(&["DP-1", "eDP-1"])),
        ),
        (
            outputs(ConnectedAll(names(&["DP-1", "DP-2", "DP-3"]))),
            Finding::NotConnected(names(&["DP-2", "DP-3"])),
        ),
        (
            outputs(ConnectedAny(names(&["DP-2", "DP-1"]))),
            Finding::Connected(names(&["DP-1"])),
        ),
        (
            outputs(ConnectedAny(names(&["DP-2", "DP-3"]))),
            Finding::NoneConnected(names(&["DP-2", "DP-3"])),
        ),
        (
            outputs(CountAtLeast(3)),
            Finding::AtLeast {
                connected: 2,
                least: 3,
            },
        ),
        (
            outputs(CountAtMost(1)),
            Finding::AtMost {
                connected: 2,
                most: 1,
            },
        ),
        (
            Condition::Time(hours(18, 23)),
            Finding::InTime {
                now,
                when: hours(18, 23),
            },
        ),
        (
            Condition::Time(hours(8, 12)),
            Finding::OutOfTime {
                now,
                when: hours(8, 12),
            },
        ),
        (focused("zoom*"), Finding::InFocus("zoom*".to_owned())),
        (focused("code*"), Finding::NotInFocus("code*".to_owned())),
        (ssid("Office*"), Finding::Network("Office-5G".to_owned())),
        (ssid("Home"), Finding::OtherNetwork("Home".to_owned())),
        (interface("wlan*"), Finding::Interface("wlan0".to_owned())),
        (
            interface("enp*"),
            Finding::OtherInterface("enp*".to_owned()),
        ),
    ] {
        assert_eq!(
            findings(std::slice::from_ref(&condition), &desk()),
            [expected],
            "{condition:?}"
        );
    }
}

#[test]
fn a_session_without_a_connection_has_no_network() {
    let mut facts = desk();
    facts.network = Fact::Known(NetworkFacts {
        interface: None,
        ssid: Fact::Known(None),
    });
    assert_eq!(
        findings(&[interface("enp*"), ssid("Office*")], &facts),
        [Finding::NoNetwork]
    );
}

#[test]
fn a_wired_connection_is_not_a_missing_network() {
    let mut facts = desk();
    facts.network = Fact::Known(NetworkFacts {
        interface: Some("enp0s1".to_owned()),
        ssid: Fact::Known(None),
    });
    assert_eq!(
        findings(&[ssid("Office*"), interface("enp*")], &facts),
        [Finding::OtherNetwork("Office*".to_owned())]
    );
}

#[test]
fn a_fact_that_is_not_known_gives_its_reason_and_no_guess() {
    for reason in [
        UnknownReason::Unsupported,
        UnknownReason::PermissionMissing,
        UnknownReason::ServiceAbsent,
        UnknownReason::NotYetObserved,
    ] {
        let hidden_name = ContextFacts {
            network: Fact::Known(NetworkFacts {
                interface: Some("en0".to_owned()),
                ssid: Fact::Unknown(reason),
            }),
            ..desk()
        };
        let nothing = ContextFacts {
            outputs: Fact::Unknown(reason),
            local_time: Fact::Unknown(reason),
            focused_app: Fact::Unknown(reason),
            network: Fact::Unknown(reason),
        };
        let name = Finding::NameUnknown("Office*".to_owned(), reason);
        assert_eq!(
            findings(&[ssid("Office*")], &hidden_name),
            std::slice::from_ref(&name)
        );
        assert_eq!(
            findings(
                &[
                    outputs(OutputsCondition::CountAtLeast(1)),
                    Condition::Time(hours(18, 23)),
                    focused("zoom*"),
                    interface("en*"),
                    ssid("Office*"),
                ],
                &nothing
            ),
            [
                Finding::Unknown(Trigger::Outputs, reason),
                Finding::Unknown(Trigger::Time, reason),
                Finding::Unknown(Trigger::FocusedApp, reason),
                Finding::Unknown(Trigger::Network, reason),
                name,
            ]
        );
    }
}

#[test]
fn a_profile_tells_every_condition_that_fails_and_all_of_them_when_none_does() {
    let holds = [focused("zoom*"), ssid("Office*")];
    assert_eq!(findings(&holds, &desk()).len(), 2);
    let mixed = [focused("zoom*"), ssid("Home"), interface("enp*")];
    assert_eq!(
        findings(&mixed, &desk()),
        [
            Finding::OtherNetwork("Home".to_owned()),
            Finding::OtherInterface("enp*".to_owned()),
        ]
    );
}

#[test]
fn a_wall_time_is_written_with_two_digits_each() {
    assert_eq!(minute(8, 5).to_string(), "08:05");
    assert_eq!(minute(23, 30).to_string(), "23:30");
}
