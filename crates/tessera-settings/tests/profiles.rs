// SPDX-License-Identifier: GPL-3.0-or-later
//! Context profile values: the name grammar, the priority range, the closed
//! overlay keys and the numeric bounds the overlay shares with the base keys.

use std::collections::BTreeSet;

use tessera_core::profiles::{
    Condition, InvalidProfileName, LocalMinute, NetworkCondition, OutputsCondition, ProfileName,
    TimeCondition, Weekday,
};
use tessera_core::{IdentityField, RuleSelector};
use tessera_settings::{
    InvalidProfileKind, OverlayKey, PROFILE_PRIORITY_MAX, Profile, ProfileOverlay,
};

fn name(text: &str) -> ProfileName {
    ProfileName::parse(text).unwrap()
}

fn docked() -> Profile {
    Profile {
        name: name("docked"),
        priority: 20,
        when: vec![Condition::Outputs(OutputsCondition::ConnectedAll(vec![
            "DP-1".to_owned(),
        ]))],
        set: ProfileOverlay {
            window_margin_size: Some(12),
            ..ProfileOverlay::default()
        },
    }
}

#[test]
fn a_profile_name_is_lowercase_ascii_digits_and_hyphens_up_to_64() {
    for text in [
        "docked",
        "a",
        "evening-2",
        &"x".repeat(ProfileName::MAX_LEN),
    ] {
        assert_eq!(
            ProfileName::parse(text).map(|n| n.as_str().to_owned()),
            Ok(text.to_owned())
        );
    }
    assert_eq!(ProfileName::parse(""), Err(InvalidProfileName::Empty));
    assert_eq!(
        ProfileName::parse(&"x".repeat(ProfileName::MAX_LEN + 1)),
        Err(InvalidProfileName::TooLong {
            max: ProfileName::MAX_LEN
        })
    );
    for (text, bad) in [("Docked", 'D'), ("a_b", '_'), ("café", 'é'), ("a b", ' ')] {
        assert_eq!(
            ProfileName::parse(text),
            Err(InvalidProfileName::Character(bad)),
            "{text}"
        );
    }
}

#[test]
fn a_complete_profile_is_valid() {
    let mut profile = docked();
    profile.when.extend([
        Condition::Time(TimeCondition {
            days: BTreeSet::from([Weekday::Mon, Weekday::Fri]),
            from: LocalMinute::from_hm(18, 0).unwrap(),
            to: LocalMinute::from_hm(2, 30).unwrap(),
        }),
        Condition::FocusedApp(RuleSelector::new(IdentityField::AppId, "zoom*")),
        Condition::Network(NetworkCondition::Ssid("Office*".to_owned())),
    ]);
    profile.priority = PROFILE_PRIORITY_MAX;
    assert_eq!(profile.validate(), Ok(()));
}

#[test]
fn a_priority_above_the_maximum_is_refused() {
    let profile = Profile {
        priority: PROFILE_PRIORITY_MAX + 1,
        ..docked()
    };
    assert_eq!(
        profile.validate(),
        Err(InvalidProfileKind::NumberOutOfRange {
            key: "priority",
            min: 0,
            max: 100,
            got: 101,
        })
    );
}

#[test]
fn a_profile_without_conditions_is_refused() {
    let profile = Profile {
        when: Vec::new(),
        ..docked()
    };
    assert_eq!(profile.validate(), Err(InvalidProfileKind::NoCondition));
}

#[test]
fn empty_lists_and_an_empty_time_range_are_refused() {
    let midnight = LocalMinute::from_hm(0, 0).unwrap();
    for (condition, fault) in [
        (
            Condition::Outputs(OutputsCondition::ConnectedAll(Vec::new())),
            InvalidProfileKind::Empty("connected-all"),
        ),
        (
            Condition::Outputs(OutputsCondition::ConnectedAny(Vec::new())),
            InvalidProfileKind::Empty("connected-any"),
        ),
        (
            Condition::Time(TimeCondition {
                days: BTreeSet::new(),
                from: midnight,
                to: LocalMinute::from_hm(1, 0).unwrap(),
            }),
            InvalidProfileKind::Empty("days"),
        ),
        (
            Condition::Time(TimeCondition {
                days: BTreeSet::from([Weekday::Sun]),
                from: midnight,
                to: midnight,
            }),
            InvalidProfileKind::SameTimes,
        ),
    ] {
        let profile = Profile {
            when: vec![condition.clone()],
            ..docked()
        };
        assert_eq!(profile.validate(), Err(fault), "{condition:?}");
    }
}

#[test]
fn a_wall_time_is_hours_below_24_and_minutes_below_60() {
    assert_eq!(
        LocalMinute::from_hm(23, 59).map(LocalMinute::minute_of_day),
        Some(1439)
    );
    assert_eq!(LocalMinute::from_hm(24, 0), None);
    assert_eq!(LocalMinute::from_hm(12, 60), None);
}

#[test]
fn only_the_closed_overlay_keys_are_accepted_and_an_unknown_key_is_named() {
    for key in [
        "layouts",
        "output-layouts",
        "window-margins",
        "smart-window-margins",
        "window-margin-size",
        "screen-padding-top",
        "screen-padding-right",
        "screen-padding-bottom",
        "screen-padding-left",
        "window-max-count",
        "rules-enabled",
        "rules-disabled",
    ] {
        assert_eq!(OverlayKey::parse(key).map(OverlayKey::as_str), Ok(key));
    }
    for key in ["shortcuts", "theme", "language", "mcp"] {
        assert_eq!(
            OverlayKey::parse(key),
            Err(InvalidProfileKind::UnknownOverlayKey(key.to_owned()))
        );
    }
}

#[test]
fn an_overlay_number_reuses_the_bounds_of_its_base_key() {
    assert_eq!(OverlayKey::WindowMarginSize.unsigned(12), Ok(12));
    assert_eq!(
        OverlayKey::ScreenPaddingLeft.unsigned(u64::from(u32::MAX)),
        Ok(u32::MAX)
    );
    assert_eq!(
        OverlayKey::WindowMaxCount.unsigned(u64::from(u32::MAX) + 1),
        Err(InvalidProfileKind::NumberOutOfRange {
            key: "window-max-count",
            min: 0,
            max: u32::MAX,
            got: u64::from(u32::MAX) + 1,
        })
    );
    assert_eq!(
        OverlayKey::Layouts.unsigned(1),
        Err(InvalidProfileKind::NotANumber {
            key: "layouts",
            got: "1".to_owned(),
        })
    );
}

#[test]
fn a_rule_both_enabled_and_disabled_is_refused() {
    let profile = Profile {
        set: ProfileOverlay {
            rules_enabled: vec!["float-dialogs".to_owned()],
            rules_disabled: vec!["float-dialogs".to_owned()],
            ..ProfileOverlay::default()
        },
        ..docked()
    };
    assert_eq!(
        profile.validate(),
        Err(InvalidProfileKind::RuleEnabledAndDisabled(
            "float-dialogs".to_owned()
        ))
    );
}

#[test]
fn an_empty_layout_cycle_is_refused() {
    let profile = Profile {
        set: ProfileOverlay {
            layouts: Some(Vec::new()),
            ..ProfileOverlay::default()
        },
        ..docked()
    };
    assert_eq!(
        profile.validate(),
        Err(InvalidProfileKind::Empty("layouts"))
    );
}
