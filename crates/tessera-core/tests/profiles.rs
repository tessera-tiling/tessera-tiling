// SPDX-License-Identifier: GPL-3.0-or-later
//! Context profile selection: condition evaluation over known and unknown
//! facts, precedence, settle times, the focused-application hold and the
//! wall-clock boundaries of `time` conditions.

use std::collections::BTreeSet;
use std::time::{Duration, Instant};

use tessera_core::profiles::{
    Condition, ConnectedOutput, ContextFacts, FOCUSED_APP_HOLD, Fact, LocalMinute, LocalTime,
    NetworkCondition, NetworkFacts, OutputsCondition, ProfileName, ProfileRule, Reason, Selection,
    SelectionState, TimeCondition, Trigger, UnknownReason, Weekday, next_change_after, select,
};
use tessera_core::{ApplicationIdentity, IdentityField, RuleSelector};

#[path = "profiles/findings.rs"]
mod findings;

fn name(text: &str) -> ProfileName {
    ProfileName::parse(text).unwrap()
}

fn minute(hour: u8, minute: u8) -> LocalMinute {
    LocalMinute::from_hm(hour, minute).unwrap()
}

fn at(day: Weekday, hour: u8, min: u8) -> LocalTime {
    LocalTime {
        day,
        minute: minute(hour, min),
    }
}

fn output(key: &str) -> ConnectedOutput {
    ConnectedOutput {
        names: vec![key.to_owned()],
        connector: None,
    }
}

fn docked_when() -> Vec<Condition> {
    vec![Condition::Outputs(OutputsCondition::ConnectedAll(vec![
        "DP-1".to_owned(),
    ]))]
}

fn evening_when() -> Vec<Condition> {
    vec![Condition::Time(TimeCondition {
        days: [
            Weekday::Mon,
            Weekday::Tue,
            Weekday::Wed,
            Weekday::Thu,
            Weekday::Fri,
        ]
        .into_iter()
        .collect(),
        from: minute(18, 0),
        to: minute(23, 30),
    })]
}

fn meeting_when() -> Vec<Condition> {
    vec![Condition::FocusedApp(RuleSelector::new(
        IdentityField::AppId,
        "zoom*",
    ))]
}

fn facts() -> ContextFacts {
    ContextFacts {
        outputs: Fact::Known(vec![output("eDP-1")]),
        local_time: Fact::Known(at(Weekday::Mon, 12, 0)),
        focused_app: Fact::Known(None),
        network: Fact::Known(NetworkFacts {
            interface: Some("enp3s0".to_owned()),
            ssid: Fact::Known(None),
        }),
    }
}

fn app(app_id: &str) -> Fact<Option<ApplicationIdentity>> {
    Fact::Known(Some(ApplicationIdentity::new().with_app_id(app_id)))
}

mod conditions {
    use super::*;

    #[test]
    fn outputs_match_by_every_name() {
        let mut facts = facts();
        facts.outputs = Fact::Known(vec![
            output("eDP-1"),
            ConnectedOutput {
                // An output storage key fixture, not a secret.
                names: vec!["dell-u2720q-ABC".to_owned(), "DP-1".to_owned()], // gitleaks:allow
                connector: Some("DP-1".to_owned()),
            },
        ]);
        for (condition, expected) in [
            (
                OutputsCondition::ConnectedAll(vec!["DP-1".into(), "eDP-1".into()]),
                true,
            ),
            (
                OutputsCondition::ConnectedAll(vec!["DP-1".into(), "DP-2".into()]),
                false,
            ),
            (
                OutputsCondition::ConnectedAny(vec!["DP-2".into(), "dell-u2720q-ABC".into()]),
                true,
            ),
            (OutputsCondition::ConnectedAny(vec!["DP-2".into()]), false),
            (OutputsCondition::CountAtLeast(2), true),
            (OutputsCondition::CountAtLeast(3), false),
            (OutputsCondition::CountAtMost(2), true),
            (OutputsCondition::CountAtMost(1), false),
        ] {
            assert_eq!(
                Condition::Outputs(condition.clone()).holds(&facts),
                expected,
                "{condition:?}"
            );
        }
    }

    #[test]
    fn time_range_crossing_midnight_belongs_to_the_day_it_starts() {
        let night = Condition::Time(TimeCondition {
            days: BTreeSet::from([Weekday::Fri]),
            from: minute(22, 0),
            to: minute(2, 0),
        });
        let mut facts = facts();
        for (now, expected) in [
            (at(Weekday::Fri, 21, 59), false),
            (at(Weekday::Fri, 22, 0), true),
            (at(Weekday::Sat, 1, 59), true),
            (at(Weekday::Sat, 2, 0), false),
            (at(Weekday::Sat, 23, 0), false),
            (at(Weekday::Fri, 1, 0), false),
        ] {
            facts.local_time = Fact::Known(now);
            assert_eq!(night.holds(&facts), expected, "{now:?}");
        }
    }

    #[test]
    fn focused_app_and_network_use_globs() {
        let mut facts = facts();
        facts.focused_app = app("zoom.us");
        assert!(meeting_when()[0].holds(&facts));
        facts.focused_app = app("firefox");
        assert!(!meeting_when()[0].holds(&facts));
        facts.focused_app = Fact::Known(None);
        assert!(!meeting_when()[0].holds(&facts));

        facts.network = Fact::Known(NetworkFacts {
            interface: Some("wlp2s0".to_owned()),
            ssid: Fact::Known(Some("Office-5G".to_owned())),
        });
        assert!(Condition::Network(NetworkCondition::Ssid("Office*".into())).holds(&facts));
        assert!(Condition::Network(NetworkCondition::Interface("wl*".into())).holds(&facts));
        assert!(!Condition::Network(NetworkCondition::Interface("enp*".into())).holds(&facts));
    }

    #[test]
    fn a_condition_over_an_unknown_fact_is_false_and_names_the_reason() {
        let ssid = Condition::Network(NetworkCondition::Ssid("*".into()));
        let interface = Condition::Network(NetworkCondition::Interface("*".into()));
        let mut facts = facts();
        facts.network = Fact::Known(NetworkFacts {
            interface: Some("en0".to_owned()),
            ssid: Fact::Unknown(UnknownReason::PermissionMissing),
        });
        assert!(!ssid.holds(&facts));
        assert_eq!(
            ssid.unknown_fact(&facts),
            Some(UnknownReason::PermissionMissing)
        );
        assert!(interface.holds(&facts));
        assert_eq!(interface.unknown_fact(&facts), None);

        facts.network = Fact::Unknown(UnknownReason::ServiceAbsent);
        assert!(!interface.holds(&facts));
        assert_eq!(
            interface.unknown_fact(&facts),
            Some(UnknownReason::ServiceAbsent)
        );

        let every_output = Condition::Outputs(OutputsCondition::CountAtMost(u32::MAX));
        facts.outputs = Fact::Unknown(UnknownReason::NotYetObserved);
        assert!(!every_output.holds(&facts));
        facts.local_time = Fact::Unknown(UnknownReason::Unsupported);
        assert!(!evening_when()[0].holds(&facts));
        facts.focused_app = Fact::Unknown(UnknownReason::NotYetObserved);
        assert!(!meeting_when()[0].holds(&facts));
    }

    #[test]
    fn settle_times_per_trigger() {
        assert_eq!(Trigger::Outputs.settle(), Duration::from_secs(2));
        assert_eq!(Trigger::Network.settle(), Duration::from_secs(5));
        assert_eq!(Trigger::FocusedApp.settle(), Duration::from_millis(1500));
        assert_eq!(Trigger::Time.settle(), Duration::ZERO);
        assert_eq!(FOCUSED_APP_HOLD, Duration::from_secs(10));
    }
}

mod selection {
    use super::*;

    struct Owned {
        name: ProfileName,
        priority: u8,
        when: Vec<Condition>,
    }

    fn profile(text: &str, priority: u8, when: Vec<Condition>) -> Owned {
        Owned {
            name: name(text),
            priority,
            when,
        }
    }

    fn rules(owned: &[Owned]) -> Vec<ProfileRule<'_>> {
        owned
            .iter()
            .map(|p| ProfileRule {
                name: &p.name,
                priority: p.priority,
                when: &p.when,
            })
            .collect()
    }

    fn active(selection: &Selection) -> Option<&str> {
        selection.active.as_ref().map(ProfileName::as_str)
    }

    /// Runs `select` again at its `next_check`, past the settle time.
    fn settled(
        owned: &[Owned],
        facts: &ContextFacts,
        state: &mut SelectionState,
        now: Instant,
    ) -> Selection {
        let first = select(&rules(owned), facts, state, now);
        match first.next_check {
            Some(at) => select(&rules(owned), facts, state, at),
            None => first,
        }
    }

    #[test]
    fn highest_priority_wins_and_ties_go_to_the_earliest_declaration() {
        let mut facts = facts();
        facts.outputs = Fact::Known(vec![output("DP-1")]);
        facts.local_time = Fact::Known(at(Weekday::Mon, 19, 0));
        let now = Instant::now();

        let owned = [
            profile("evening", 10, evening_when()),
            profile("docked", 20, docked_when()),
        ];
        let selection = settled(&owned, &facts, &mut SelectionState::default(), now);
        assert_eq!(active(&selection), Some("docked"));
        assert_eq!(selection.explanation.reason, Reason::Matched);

        let owned = [
            profile("evening", 20, evening_when()),
            profile("docked", 20, docked_when()),
        ];
        let selection = settled(&owned, &facts, &mut SelectionState::default(), now);
        assert_eq!(active(&selection), Some("evening"));
    }

    #[test]
    fn no_match_is_the_base_configuration() {
        let owned = [profile("docked", 20, docked_when())];
        let selection = settled(
            &owned,
            &facts(),
            &mut SelectionState::default(),
            Instant::now(),
        );
        assert_eq!(selection.active, None);
        assert_eq!(selection.candidate, None);
        assert_eq!(selection.next_check, None);
        assert_eq!(selection.explanation.reason, Reason::NoMatch);
    }

    #[test]
    fn changing_the_pending_profile_restarts_its_wait() {
        let mut facts = facts();
        facts.outputs = Fact::Known(vec![output("DP-1")]);
        let mut state = SelectionState::default();
        let start = Instant::now();
        for (second, winner) in [(0, "first"), (1, "second")] {
            let owned = [profile(winner, 20, docked_when())];
            let now = start + Duration::from_secs(second);
            let selection = select(&rules(&owned), &facts, &mut state, now);
            assert_eq!(selection.candidate, Some(name(winner)));
            assert_eq!(selection.next_check, Some(now + Duration::from_secs(2)));
        }
    }

    #[test]
    fn a_new_winner_waits_for_its_settle_time() {
        let owned = [profile("docked", 20, docked_when())];
        let mut facts = facts();
        facts.outputs = Fact::Known(vec![output("DP-1")]);
        let mut state = SelectionState::default();
        let t0 = Instant::now();

        let selection = select(&rules(&owned), &facts, &mut state, t0);
        assert_eq!(selection.active, None);
        assert_eq!(selection.candidate, Some(name("docked")));
        assert_eq!(selection.next_check, Some(t0 + Duration::from_secs(2)));
        assert_eq!(selection.explanation.reason, Reason::Settling);

        let early = t0 + Duration::from_millis(1999);
        assert_eq!(
            select(&rules(&owned), &facts, &mut state, early).active,
            None
        );

        let selection = select(
            &rules(&owned),
            &facts,
            &mut state,
            t0 + Duration::from_secs(2),
        );
        assert_eq!(active(&selection), Some("docked"));
        assert_eq!(selection.next_check, None);
    }

    #[test]
    fn a_time_boundary_switches_at_once() {
        let owned = [profile("evening", 10, evening_when())];
        let mut facts = facts();
        facts.local_time = Fact::Known(at(Weekday::Mon, 18, 0));
        let selection = select(
            &rules(&owned),
            &facts,
            &mut SelectionState::default(),
            Instant::now(),
        );
        assert_eq!(active(&selection), Some("evening"));
    }

    #[test]
    fn output_unplugged_and_replugged_within_a_second_keeps_the_profile() {
        let owned = [profile("docked", 20, docked_when())];
        let mut docked = facts();
        docked.outputs = Fact::Known(vec![output("eDP-1"), output("DP-1")]);
        let undocked = facts();
        let mut state = SelectionState::default();
        let t0 = Instant::now();
        assert_eq!(
            active(&settled(&owned, &docked, &mut state, t0)),
            Some("docked")
        );

        let t1 = t0 + Duration::from_secs(10);
        let flap = select(&rules(&owned), &undocked, &mut state, t1);
        assert_eq!(active(&flap), Some("docked"));
        assert_eq!(flap.next_check, Some(t1 + Duration::from_secs(2)));
        let back = select(
            &rules(&owned),
            &docked,
            &mut state,
            t1 + Duration::from_secs(1),
        );
        assert_eq!(active(&back), Some("docked"));
        assert_eq!(back.next_check, None);
        let later = select(
            &rules(&owned),
            &docked,
            &mut state,
            t1 + Duration::from_secs(5),
        );
        assert_eq!(active(&later), Some("docked"));
    }

    #[test]
    fn rapid_focus_alternation_never_switches() {
        let owned = [profile("meeting", 0, meeting_when())];
        let mut state = SelectionState::default();
        let t0 = Instant::now();
        let mut facts = facts();
        for step in 0..40_u32 {
            facts.focused_app = if step % 2 == 0 {
                app("zoom.us")
            } else {
                app("firefox")
            };
            let selection = select(
                &rules(&owned),
                &facts,
                &mut state,
                t0 + Duration::from_millis(500) * step,
            );
            assert_eq!(selection.active, None, "step {step}");
        }
    }

    #[test]
    fn a_focused_app_activation_holds_for_ten_seconds() {
        let owned = [profile("meeting", 0, meeting_when())];
        let mut state = SelectionState::default();
        let t0 = Instant::now();
        let mut facts = facts();
        facts.focused_app = app("zoom.us");
        assert_eq!(select(&rules(&owned), &facts, &mut state, t0).active, None);
        let activated = t0 + Duration::from_millis(1500);
        let selection = select(&rules(&owned), &facts, &mut state, activated);
        assert_eq!(active(&selection), Some("meeting"));

        facts.focused_app = app("firefox");
        let left = activated + Duration::from_secs(1);
        let held = select(&rules(&owned), &facts, &mut state, left);
        assert_eq!(active(&held), Some("meeting"));
        assert_eq!(held.candidate, None);
        assert_eq!(held.next_check, Some(activated + FOCUSED_APP_HOLD));
        assert_eq!(held.explanation.reason, Reason::Held);

        let released = select(
            &rules(&owned),
            &facts,
            &mut state,
            activated + FOCUSED_APP_HOLD,
        );
        assert_eq!(released.active, None);
    }

    #[test]
    fn the_slowest_trigger_of_the_winner_applies() {
        let mut when = docked_when();
        when.push(Condition::Network(NetworkCondition::Interface(
            "enp*".into(),
        )));
        let owned = [profile("office", 0, when)];
        let mut facts = facts();
        facts.outputs = Fact::Known(vec![output("DP-1")]);
        let t0 = Instant::now();
        let selection = select(&rules(&owned), &facts, &mut SelectionState::default(), t0);
        assert_eq!(selection.next_check, Some(t0 + Duration::from_secs(5)));
    }

    #[test]
    fn a_manual_choice_wins_at_once_and_auto_returns_to_matching() {
        let owned = [
            profile("docked", 20, docked_when()),
            profile("evening", 10, evening_when()),
        ];
        let mut facts = facts();
        facts.outputs = Fact::Known(vec![output("DP-1")]);
        let mut state = SelectionState::default();
        let t0 = Instant::now();
        assert_eq!(
            active(&settled(&owned, &facts, &mut state, t0)),
            Some("docked")
        );

        state.manual = Some(name("evening"));
        let manual = select(
            &rules(&owned),
            &facts,
            &mut state,
            t0 + Duration::from_secs(3),
        );
        assert_eq!(active(&manual), Some("evening"));
        assert_eq!(manual.explanation.reason, Reason::Manual);

        state.manual = None;
        let auto = settled(&owned, &facts, &mut state, t0 + Duration::from_secs(4));
        assert_eq!(active(&auto), Some("docked"));
    }

    #[test]
    fn a_manual_choice_of_a_missing_profile_is_ignored() {
        let owned = [profile("docked", 20, docked_when())];
        let mut state = SelectionState::default();
        state.manual = Some(name("gone"));
        let selection = select(&rules(&owned), &facts(), &mut state, Instant::now());
        assert_eq!(selection.active, None);
        assert_eq!(selection.explanation.reason, Reason::NoMatch);
    }

    #[test]
    fn the_explanation_names_unknown_facts_a_profile_reads() {
        let owned = [profile(
            "office",
            0,
            vec![Condition::Network(NetworkCondition::Ssid("Office*".into()))],
        )];
        let mut facts = facts();
        facts.network = Fact::Known(NetworkFacts {
            interface: Some("en0".to_owned()),
            ssid: Fact::Unknown(UnknownReason::PermissionMissing),
        });
        let selection = settled(
            &owned,
            &facts,
            &mut SelectionState::default(),
            Instant::now(),
        );
        assert_eq!(selection.active, None);
        assert_eq!(
            selection.explanation.unknown,
            vec![(Trigger::Network, UnknownReason::PermissionMissing)]
        );
    }

    #[test]
    fn the_same_inputs_give_the_same_selection() {
        let owned = [
            profile("docked", 20, docked_when()),
            profile("meeting", 5, meeting_when()),
        ];
        let mut facts = facts();
        facts.outputs = Fact::Known(vec![output("DP-1")]);
        facts.focused_app = app("zoom.us");
        let now = Instant::now();
        let a = settled(&owned, &facts, &mut SelectionState::default(), now);
        let b = settled(&owned, &facts, &mut SelectionState::default(), now);
        assert_eq!(a, b);
    }
}

mod wall_clock {
    use super::*;

    fn weekdays_evening() -> TimeCondition {
        match evening_when().remove(0) {
            Condition::Time(time) => time,
            _ => unreachable!(),
        }
    }

    #[test]
    fn next_change_is_the_next_boundary_in_minutes() {
        let evening = weekdays_evening();
        assert_eq!(evening.next_change_after(at(Weekday::Mon, 17, 59)), Some(1));
        assert_eq!(
            evening.next_change_after(at(Weekday::Mon, 18, 0)),
            Some(330)
        );
        // Friday 23:30 to Monday 18:00 skips the weekend.
        assert_eq!(
            evening.next_change_after(at(Weekday::Fri, 23, 30)),
            Some(30 + 2 * 1440 + 18 * 60)
        );
    }

    #[test]
    fn next_change_crosses_midnight() {
        let night = TimeCondition {
            days: BTreeSet::from([Weekday::Sun]),
            from: minute(22, 0),
            to: minute(2, 0),
        };
        assert_eq!(night.next_change_after(at(Weekday::Sun, 23, 0)), Some(180));
        assert_eq!(
            night.next_change_after(at(Weekday::Mon, 2, 0)),
            Some(6 * 1440 + 20 * 60)
        );
    }

    #[test]
    fn the_earliest_time_boundary_of_all_conditions() {
        let mut when = evening_when();
        when.push(Condition::Time(TimeCondition {
            days: BTreeSet::from([Weekday::Mon]),
            from: minute(17, 0),
            to: minute(17, 45),
        }));
        when.extend(docked_when());
        assert_eq!(next_change_after(&when, at(Weekday::Mon, 17, 30)), Some(15));
        assert_eq!(
            next_change_after(&docked_when(), at(Weekday::Mon, 17, 30)),
            None
        );
    }

    #[test]
    fn a_time_zone_change_moves_the_next_boundary() {
        let evening = weekdays_evening();
        // The same instant read in UTC-3 then in UTC+0.
        let before = evening.next_change_after(at(Weekday::Mon, 15, 0));
        let after = evening.next_change_after(at(Weekday::Mon, 18, 0));
        assert_eq!(before, Some(180));
        assert_eq!(after, Some(330));
    }
}

#[test]
fn profile_verdicts_follow_selection_and_report_failed_facts() {
    use tessera_core::profiles::{Verdict, verdicts};
    let names = ["a", "b", "c", "d"].map(name);
    let conditions = [
        evening_when(),
        evening_when(),
        docked_when(),
        meeting_when(),
    ];
    let rules: Vec<_> = names
        .iter()
        .zip(&conditions)
        .map(|(name, when)| ProfileRule {
            name,
            priority: 10,
            when,
        })
        .collect();
    let mut context = facts();
    context.local_time = Fact::Known(at(Weekday::Mon, 19, 0));
    context.focused_app = Fact::Unknown(UnknownReason::PermissionMissing);
    let selected = select(
        &rules,
        &context,
        &mut SelectionState::default(),
        Instant::now(),
    );
    let results = verdicts(&rules, &context, selected.active.as_ref());
    assert_eq!(results[0], Verdict::Active);
    assert_eq!(results[1], Verdict::Preceded(names[0].clone()));
    assert_eq!(results[2], Verdict::Failed(vec![(Trigger::Outputs, None)]));
    assert_eq!(
        results[3],
        Verdict::Failed(vec![(
            Trigger::FocusedApp,
            Some(UnknownReason::PermissionMissing)
        )])
    );
}

#[test]
fn profile_names_and_clock_fields_accept_the_last_valid_value() {
    let longest = format!("a-1{}", "z".repeat(61));
    assert_eq!(name(&longest).as_str(), longest);
    assert!(ProfileName::parse(&format!("{longest}a")).is_err());
    assert!(ProfileName::parse("bad/name").is_err());
    assert!(LocalMinute::from_hm(24, 0).is_none());
    assert!(LocalMinute::from_hm(0, 60).is_none());
    assert_eq!(minute(23, 59).minute_of_day(), 1439);
}

#[test]
fn equal_endpoints_cover_a_full_day_from_the_selected_start() {
    let shift = TimeCondition {
        days: BTreeSet::from([Weekday::Mon]),
        from: minute(9, 0),
        to: minute(9, 0),
    };
    assert!(shift.holds(at(Weekday::Mon, 9, 0)));
    assert!(shift.holds(at(Weekday::Tue, 8, 59)));
    assert!(!shift.holds(at(Weekday::Tue, 9, 0)));
}
