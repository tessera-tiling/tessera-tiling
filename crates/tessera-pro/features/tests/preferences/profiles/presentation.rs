// SPDX-License-Identifier: Elastic-2.0
//! Profile headings, row copy, marks, and control presentation.

use super::*;

/// The resolved text of every heading of the page in `locale`, in reading order.
fn headings(locale: &str) -> Vec<String> {
    tessera_pro::i18n::register();
    let localizer = Localizer::with_locale(locale);
    state(licensed())
        .tree()
        .nodes()
        .filter(|n| n.heading.is_some())
        .filter_map(|n| n.text.as_ref().map(|text| text.resolve(&localizer)))
        .collect()
}

#[test]
fn the_page_title_shows_once_and_the_list_has_its_own_heading() {
    // The prototype (`pageProfiles`) titles the page "Context profiles" and heads the list "Profiles".
    let en = headings("en");
    assert!(en.contains(&"Profiles".to_owned()), "{en:?}");
    for locale in tessera_i18n::shipped_locales() {
        let shown = headings(locale);
        let mut unique = shown.clone();
        unique.sort();
        unique.dedup();
        assert_eq!(unique.len(), shown.len(), "{locale}: {shown:?}");
    }
}

#[test]
fn each_profile_is_one_row_with_its_order_mark_reason_and_changes() {
    tessera_pro::i18n::register();
    let state = state(with_profiles(with_evening(), |profiles| {
        profiles.rows[0].changes = vec!["Gap: 4".into(), "Rules: off".into()];
        profiles.verdicts = vec![
            Verdict::Active,
            Verdict::Failed(vec![(Trigger::Time, None)]),
        ];
        profiles.findings = vec![
            vec![Finding::Connected(vec!["DP-1".into(), "DP-2".into()])],
            vec![Finding::NotInFocus("zoom*".into())],
        ];
    }));
    let tree = state.tree();
    let card = node(tree, &page().child("list").child("card"));
    assert_eq!(card.children.len(), 3, "one row for each profile");
    assert_eq!(
        row_texts(tree, "docked"),
        [
            "1",
            "docked",
            "In use",
            "Applies now: DP-1 and DP-2 connected.",
            "Changes Gap: 4 · Rules: off"
        ]
    );
    assert_eq!(
        row_texts(tree, "evening"),
        [
            "2",
            "evening",
            "Does not apply now: zoom* is not in focus.",
            "Use now"
        ]
    );
    assert_eq!(
        row_texts(tree, "broken"),
        [
            "broken",
            "Ignored, with an error in the file: refused",
            "Fix…"
        ]
    );
    let mark = node(tree, &profiles::row_id(&page(), "docked"))
        .nodes()
        .find(|n| n.look == Look::Tag(TagTone::Brand))
        .cloned();
    assert!(mark.is_some(), "the profile in use has its mark");
}

/// The sentence of a row whose only condition gives `finding`, in English.
#[rstest::rstest]
#[case::missing(Finding::NotConnected(vec!["DP-1".into(), "DP-2".into(), "DP-3".into()]), "DP-1, DP-2 and DP-3 not connected")]
#[case::none_of(Finding::NoneConnected(vec!["DP-1".into(), "DP-2".into()]), "none of DP-1 and DP-2 is connected")]
#[case::at_least(Finding::AtLeast { connected: 1, least: 2 }, "monitors connected: 1, at least 2 needed")]
#[case::at_most(Finding::AtMost { connected: 3, most: 2 }, "monitors connected: 3, at most 2 allowed")]
#[case::every_day(outside(Weekday::ALL), "Tue 20:00 is outside 08:05–12:00, every day")]
#[case::working_days(outside(&Weekday::ALL[..5]), "Tue 20:00 is outside 08:05–12:00, Mon to Fri")]
#[case::some_days(outside(&[Weekday::Mon, Weekday::Sat]), "Tue 20:00 is outside 08:05–12:00, Mon and Sat")]
#[case::app(Finding::NotInFocus("zoom*".into()), "zoom* is not in focus")]
#[case::network(Finding::OtherNetwork("Office*".into()), "the network is not Office*")]
#[case::interface(Finding::OtherInterface("enp*".into()), "the network does not go through enp*")]
#[case::offline(Finding::NoNetwork, "no network")]
#[case::macos(Finding::NameUnknown("Office*".into(), UnknownReason::PermissionMissing), "macOS does not tell the Wi-Fi name (Office*)")]
#[case::windows(Finding::NameUnknown("Office*".into(), UnknownReason::Unsupported), "Tessera cannot read the Wi-Fi name on this system (Office*)")]
#[case::no_service(Finding::NameUnknown("Office*".into(), UnknownReason::ServiceAbsent), "Network (Service unavailable)")]
#[case::pending(
    Finding::Unknown(Trigger::Outputs, UnknownReason::NotYetObserved),
    "Connected monitors (Not yet observed)"
)]
fn a_profile_that_does_not_apply_says_why_with_values(#[case] finding: Finding, #[case] why: &str) {
    tessera_pro::i18n::register();
    let state = state(with_profiles(with_evening(), |profiles| {
        profiles.verdicts = vec![Verdict::Active, Verdict::Failed(Vec::new())];
        profiles.findings = vec![Vec::new(), vec![finding]];
    }));
    assert_eq!(
        row_texts(state.tree(), "evening")[2],
        format!("Does not apply now: {why}.")
    );
}

fn outside(days: &[Weekday]) -> Finding {
    let minute = |hour, minute| LocalMinute::from_hm(hour, minute).unwrap();
    Finding::OutOfTime {
        now: LocalTime {
            day: Weekday::Tue,
            minute: minute(20, 0),
        },
        when: TimeCondition {
            days: days.iter().copied().collect(),
            from: minute(8, 5),
            to: minute(12, 0),
        },
    }
}

#[test]
fn a_profile_names_every_condition_that_fails() {
    tessera_pro::i18n::register();
    let state = state(with_profiles(with_evening(), |profiles| {
        profiles.verdicts = vec![Verdict::Active, Verdict::Failed(Vec::new())];
        profiles.findings = vec![
            Vec::new(),
            vec![
                Finding::NotInFocus("zoom*".into()),
                Finding::OtherNetwork("Office*".into()),
            ],
        ];
    }));
    assert_eq!(
        row_texts(state.tree(), "evening")[2],
        "Does not apply now: zoom* is not in focus and the network is not Office*."
    );
}

#[test]
fn the_icon_buttons_of_a_profile_are_named_and_the_ends_do_not_move() {
    tessera_pro::i18n::register();
    let localizer = Localizer::with_locale("en");
    let state = state(with_evening());
    for (name, at, up, down) in [("docked", 0, false, true), ("evening", 1, true, false)] {
        for (key, symbol, title, enabled) in [
            ("up", Symbol::MoveEarlier, "Move up", up),
            ("down", Symbol::MoveLater, "Move down", down),
            ("edit", Symbol::Edit, "Edit profile", true),
        ] {
            let id = profiles::actions_id(&page(), name).keyed(key, at.to_string());
            let button = node(state.tree(), &id);
            assert_eq!(button.symbol, Some(symbol));
            assert_eq!(button.text, None, "{id} is an icon");
            assert_eq!(
                button.accessible_name.unwrap().resolve(&localizer),
                format!("{title}\n{name}")
            );
            assert_eq!(button.enabled, enabled, "{id}");
        }
    }
}

#[test]
fn the_page_says_what_a_profile_does_and_new_is_its_primary_button() {
    tessera_pro::i18n::register();
    let localizer = Localizer::with_locale("en");
    let state = state(with_profiles(licensed(), |profiles| {
        profiles.reason = tessera_pro::preferences::profiles_pane::ProfileReason::Matched;
    }));
    let texts: Vec<_> = state
        .tree()
        .nodes()
        .filter_map(|n| n.text.as_ref().map(|text| text.resolve(&localizer)))
        .collect();
    for text in [
        "A profile changes some settings while its conditions are true. When they stop, the base configuration comes back.",
        "It is the first in the list with everything true now.",
        "In automatic, the first one with everything true becomes active. The move buttons change the order.",
    ] {
        assert!(texts.iter().any(|shown| shown == text), "{text}: {texts:?}");
    }
    let primary: Vec<_> = state
        .tree()
        .nodes()
        .filter(|n| n.prominent)
        .map(|n| n.id.clone())
        .collect();
    assert_eq!(primary, [profiles::new_id(&page())]);
}

/// In the narrow window the buttons take the line under the words.
#[test]
fn the_buttons_of_a_profile_go_under_its_words_when_narrow() {
    let row = node(
        state(licensed()).tree(),
        &profiles::row_id(&page(), "docked"),
    );
    assert_eq!(row.kind, NodeKind::ListRow);
    assert_eq!(
        (row.layout.compact, row.layout.wrap),
        (Compact::Stack, true)
    );
}

/// The rows of the page stand on cards, not in the columns of a form.
#[test]
fn every_card_of_the_page_is_a_list_of_rows() {
    registered();
    let page = profiles::page(&content(), &licensed());
    let cards: Vec<&TreeNode> = page
        .children
        .iter()
        .flat_map(|part| std::iter::once(part).chain(&part.children))
        .filter(|node| node.kind == NodeKind::Card)
        .collect();
    assert_eq!(cards.len(), 3, "status, Automatic and the profiles");
    for card in cards {
        assert_eq!(card.look, Look::RowList, "{}", card.id);
    }
}
