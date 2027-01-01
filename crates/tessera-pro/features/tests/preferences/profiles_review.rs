// SPDX-License-Identifier: Elastic-2.0
//! A clock tick is readable without repeating a live announcement; a night names its start day.

use super::*;
use tessera_core::profiles::{Condition, ContextFacts, Fact, NetworkFacts, findings};
use tessera_ui_test_support::{assert_eq, assert_ne};

fn timed_model(minute: u8) -> PreferencesModel {
    let now = LocalTime {
        day: Weekday::Mon,
        minute: LocalMinute::from_hm(20, minute).unwrap(),
    };
    let when = TimeCondition {
        days: Weekday::ALL.iter().copied().collect(),
        from: LocalMinute::from_hm(8, 0).unwrap(),
        to: LocalMinute::from_hm(12, 0).unwrap(),
    };
    with_profiles(editor_model(), |p| {
        p.entries[0] = serde_json::json!({
            "name": "docked",
            "when": {"time": {"days": ["mon", "tue", "wed", "thu", "fri", "sat", "sun"], "from": "08:00", "to": "12:00"}},
            "set": {"window-margin-size": 8}
        });
        p.facts = Some(tessera_app::ProfileFacts {
            revision: "same-file".into(),
            gap: 8,
            padding: 2,
            layouts: Default::default(),
            applications: vec![],
            context: ContextFacts {
                outputs: Fact::Known(vec![]),
                local_time: Fact::Known(now),
                focused_app: Fact::Known(None),
                network: Fact::Known(NetworkFacts {
                    interface: None,
                    ssid: Fact::Known(None),
                }),
            },
        });
        p.verdicts = vec![Verdict::Failed(vec![(Trigger::Time, None)])];
        p.findings = vec![vec![Finding::OutOfTime { now, when }]];
    })
}

fn live_texts(tree: &Tree) -> Vec<(NodeId, String)> {
    tree.nodes()
        .filter(|n| n.live.is_some())
        .filter_map(|n| {
            n.text
                .as_ref()
                .map(|text| (n.id.clone(), text.resolve(&Localizer::with_locale("en"))))
        })
        .collect()
}

#[test]
fn a_minute_later_the_same_reason_is_not_announced_again() {
    registered();
    tessera_pro::i18n::register();
    let first = state(timed_model(0));
    let later = state(timed_model(1));
    assert_eq!(live_texts(first.tree()), live_texts(later.tree()));
    assert_ne!(
        row_texts(first.tree(), "docked"),
        row_texts(later.tree(), "docked")
    );

    let edit = profiles::actions_id(&page(), "docked").keyed("edit", "0");
    let mut first = state(timed_model(0));
    let mut later = state(timed_model(1));
    first.handle_event(&edit, Edit::Press);
    later.handle_event(&edit, Edit::Press);
    let first = first.dialog().expect("the first editor is open");
    let later = later.dialog().expect("the later editor is open");
    let live = live_texts(first);
    assert!(!live.is_empty(), "the editor announces its verdict");
    assert_eq!(live, live_texts(later));
    let texts = |tree: &Tree| {
        tree.nodes()
            .filter_map(|n| {
                n.text
                    .as_ref()
                    .map(|t| t.resolve(&Localizer::with_locale("en")))
            })
            .collect::<Vec<_>>()
    };
    assert!(texts(first).iter().any(|t| t.contains("20:00")));
    assert!(texts(later).iter().any(|t| t.contains("20:01")));
}

#[rstest::rstest]
#[case::before_start(Weekday::Mon, 1, false, "Mon 01:00 is outside")]
#[case::night_begins(Weekday::Mon, 23, true, "Mon 23:00 is in")]
#[case::last_night_ends(Weekday::Sat, 1, true, "Sat 01:00 is in")]
fn a_night_belongs_to_the_day_on_which_it_began(
    #[case] day: Weekday,
    #[case] hour: u8,
    #[case] holds: bool,
    #[case] phrase: &str,
) {
    registered();
    tessera_pro::i18n::register();
    let when = Condition::Time(TimeCondition {
        days: Weekday::ALL[..5].iter().copied().collect(),
        from: LocalMinute::from_hm(22, 0).unwrap(),
        to: LocalMinute::from_hm(6, 0).unwrap(),
    });
    let facts = ContextFacts {
        local_time: Fact::Known(LocalTime {
            day,
            minute: LocalMinute::from_hm(hour, 0).unwrap(),
        }),
        outputs: Fact::Known(vec![]),
        focused_app: Fact::Known(None),
        network: Fact::Known(NetworkFacts {
            interface: None,
            ssid: Fact::Known(None),
        }),
    };
    assert_eq!(when.holds(&facts), holds);
    let state = state(with_profiles(with_evening(), |p| {
        p.verdicts = vec![
            Verdict::Active,
            if holds {
                Verdict::Waiting
            } else {
                Verdict::Failed(vec![(Trigger::Time, None)])
            },
        ];
        p.findings = vec![vec![], findings(&[when], &facts)];
    }));
    let text = row_texts(state.tree(), "evening").join(" ");
    assert!(text.contains(phrase), "{text}");
    assert!(
        text.contains("from 22:00 to 06:00 the next day, starting Mon to Fri"),
        "{text}"
    );
}

#[rstest::rstest]
#[case::portuguese("pt-BR", "não está conectado", "não estão conectados")]
#[case::spanish("es", "no está conectado", "no están conectados")]
#[case::french("fr", "n’est pas connecté", "ne sont pas connectés")]
#[case::italian("it", "non è collegato", "non sono collegati")]
fn a_missing_monitor_does_not_sound_like_a_network(
    #[case] locale: &str,
    #[case] one: &str,
    #[case] several: &str,
) {
    registered();
    tessera_pro::i18n::register();
    for (names, expected) in [
        (vec!["DP-1".into()], one),
        (vec!["DP-1".into(), "DP-2".into()], several),
    ] {
        let state = state(with_profiles(with_evening(), |p| {
            p.verdicts = vec![
                Verdict::Active,
                Verdict::Failed(vec![(Trigger::Outputs, None)]),
            ];
            p.findings = vec![vec![], vec![Finding::NotConnected(names)]];
        }));
        let text = node(state.tree(), &profiles::row_id(&page(), "evening"))
            .nodes()
            .filter_map(|n| {
                n.text
                    .as_ref()
                    .map(|t| t.resolve(&Localizer::with_locale(locale)))
            })
            .collect::<Vec<_>>()
            .join(" ");
        assert!(text.contains(expected), "{locale}: {text}");
    }
}
