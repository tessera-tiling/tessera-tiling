// SPDX-License-Identifier: Elastic-2.0
//! The Profiles page: where it sits, when it is offered, and what each control asks for.

use std::rc::Rc;

use tessera_core::profiles::{
    Finding, LocalMinute, LocalTime, TimeCondition, Trigger, UnknownReason, Verdict, Weekday,
};
use tessera_i18n::Localizer;
use tessera_pro::access::{FeatureAccess, FreeReason, ProStatus};
use tessera_pro::preferences::profiles::{self, SECTION};
use tessera_pro::preferences::profiles_pane::{ProfileChange, ProfileRow, ProfilesPaneModel};
use tessera_pro::preferences::profiles_state::ProfilesPageState;
use tessera_ui::extension::{contributed_change, page_state, set_page_state};
use tessera_ui::preferences::edit::Edit;
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::preferences::pages::driver::{PageEffect, PreferencesPage};
use tessera_ui::preferences::{PreferencesChange, PreferencesModel};
use tessera_ui::toolkit::component::{Look, NodeKind, NodeState, Symbol, TagTone, Tree, TreeNode};
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::layout::{Axis, Compact};

use crate::registered;

fn content() -> NodeId {
    NodeId::root(Surface::Preferences)
        .child("window")
        .child("content")
}

fn model_with(access: FeatureAccess) -> PreferencesModel {
    let mut model = PreferencesModel::new(&Localizer::with_locale("en"));
    tessera_pro::preferences::set_access(&mut model, &access);
    let rows = vec![
        ProfileRow {
            name: "docked".into(),
            priority: 10,
            changes: vec!["layouts".into()],
            error: None,
        },
        ProfileRow {
            name: "broken".into(),
            priority: 0,
            changes: Vec::new(),
            error: Some("refused".into()),
        },
    ];
    set_page_state(
        &mut model,
        SECTION,
        &ProfilesPaneModel {
            rows,
            active: Some("docked".into()),
            ..ProfilesPaneModel::default()
        },
    );
    model
}

/// `model` with what `edit` does to the state of the Profiles page.
fn with_profiles(
    mut model: PreferencesModel,
    edit: impl FnOnce(&mut ProfilesPaneModel),
) -> PreferencesModel {
    let mut profiles = page_state::<ProfilesPaneModel>(&model, SECTION);
    edit(&mut profiles);
    set_page_state(&mut model, SECTION, &profiles);
    model
}

/// The licensed page with a second valid profile, which is not in use.
fn with_evening() -> PreferencesModel {
    with_profiles(licensed(), |profiles| {
        profiles.rows.insert(
            1,
            ProfileRow {
                name: "evening".into(),
                ..ProfileRow::default()
            },
        );
    })
}

fn use_profile(name: Option<&str>) -> PreferencesChange {
    contributed_change(SECTION, &ProfileChange::Use(name.map(str::to_owned)), false)
}

fn licensed() -> PreferencesModel {
    model_with(FeatureAccess::offered(ProStatus::Licensed { holder: None }))
}

fn free() -> PreferencesModel {
    model_with(FeatureAccess::offered(ProStatus::Free(FreeReason::Absent)))
}

fn page() -> NodeId {
    profiles::page_id(&content())
}

fn node(tree: &Tree, id: &NodeId) -> TreeNode {
    tree.nodes()
        .find(|n| n.id == *id)
        .cloned()
        .unwrap_or_else(|| panic!("no node {id}"))
}

fn state(model: PreferencesModel) -> ProfilesPageState {
    ProfilesPageState::new(content(), Rc::new(move || model.clone()))
}

#[test]
fn profiles_closes_the_pro_group_with_its_slug() {
    registered();
    let all = SectionId::all();
    let at = all
        .iter()
        .position(|section| *section == SECTION)
        .expect("Profiles is a section");
    assert_eq!(
        all[at - 1],
        tessera_pro::preferences::window_sessions::SECTION
    );
    assert_eq!(all[at + 1], SectionId::About);
    assert_eq!(SECTION.id(), "profiles");
}

#[test]
fn the_section_is_hidden_only_where_context_profiles_are_not_offered() {
    assert!(!SECTION.offered(&model_with(FeatureAccess::unknown_platform())));
    assert!(!SECTION.offered(&free()));
    assert!(SECTION.offered(&licensed()));
}

#[test]
fn with_access_the_switch_and_each_valid_profile_can_be_used() {
    let state = state(with_profiles(licensed(), |profiles| profiles.active = None));
    let tree = state.tree();
    let automatic = node(tree, &profiles::automatic_id(&page()));
    assert!(automatic.enabled);
    assert_eq!(automatic.state, NodeState::Checked(true));
    assert!(node(tree, &profiles::use_id(&page(), "docked")).enabled);
    // An invalid profile never activates, so its row has no button.
    let broken = profiles::use_id(&page(), "broken");
    assert!(!tree.nodes().any(|n| n.id == broken));
    assert!(
        !tree
            .nodes()
            .any(|n| n.id == page().child("locked").child("action"))
    );
}

#[test]
fn each_control_asks_for_its_change() {
    let mut state = state(with_evening());
    let submitted = |effects: Vec<PageEffect>| match effects.as_slice() {
        [PageEffect::Submit(change)] => change.clone(),
        other => panic!("expected one change, got {other:?}"),
    };
    let automatic = profiles::automatic_id(&page());
    assert_eq!(
        submitted(
            state
                .handle_event(&automatic, Edit::Toggle(true))
                .expect("a bound control")
        ),
        use_profile(None)
    );
    assert_eq!(
        submitted(
            state
                .handle_event(&automatic, Edit::Toggle(false))
                .expect("a bound control")
        ),
        use_profile(Some("docked"))
    );
    assert_eq!(
        submitted(
            state
                .handle_event(&profiles::use_id(&page(), "evening"), Edit::Press)
                .expect("a bound control")
        ),
        use_profile(Some("evening"))
    );
    assert_eq!(
        submitted(
            state
                .handle_event(&profiles::open_config_id(&page()), Edit::Press)
                .expect("a bound control")
        ),
        PreferencesChange::OpenConfigFolder
    );
}

/// The profile in use has no "Use now", so the keyboard goes to the Automatic switch.
#[test]
fn use_now_gives_the_focus_to_automatic_once_it_is_accepted() {
    use tessera_ui::preferences::ChangeFailure;
    let automatic = profiles::automatic_id(&page());
    let press = |state: &mut ProfilesPageState| {
        state
            .handle_event(&profiles::use_id(&page(), "evening"), Edit::Press)
            .expect("a bound control");
    };
    let mut accepted = state(with_evening());
    press(&mut accepted);
    accepted.change_answered(&use_profile(Some("evening")), &Ok(()));
    assert!(node(accepted.tree(), &automatic).enabled);
    assert_eq!(accepted.focus_return(), Some(automatic));

    let mut refused = state(with_evening());
    press(&mut refused);
    let refusal = Err(ChangeFailure::Rejected("refused".into()));
    refused.change_answered(&use_profile(Some("evening")), &refusal);
    assert_eq!(refused.focus_return(), None, "the button is still there");

    let mut editing = state(with_evening());
    press(&mut editing);
    editing.handle_event(&profiles::new_id(&page()), Edit::Press);
    let in_the_sheet = editing.focus_return();
    assert!(in_the_sheet.is_some());
    editing.change_answered(&use_profile(Some("evening")), &Ok(()));
    assert_eq!(editing.focus_return(), in_the_sheet, "the sheet keeps it");
}

#[test]
fn turning_automatic_off_with_no_profile_in_force_puts_the_switch_back() {
    let model = with_profiles(licensed(), |profiles| profiles.active = None);
    let mut state = state(model);
    let automatic = profiles::automatic_id(&page());
    let effects = state
        .handle_event(&automatic, Edit::Toggle(false))
        .expect("a bound control");
    assert!(effects.contains(&PageEffect::RefreshControl(automatic.clone())));
    assert_eq!(
        node(state.tree(), &automatic).state,
        NodeState::Checked(true)
    );
}

/// The status names why a profile applies; with none in force only a profile that waits is news.
#[test]
fn the_status_gives_no_reason_when_no_profile_applies() {
    use tessera_pro::preferences::profiles_pane::ProfileReason;
    let reason = |active: Option<&str>, reason| {
        let model = with_profiles(licensed(), |profiles| {
            profiles.active = active.map(str::to_owned);
            profiles.reason = reason;
        });
        state(model)
            .tree()
            .nodes()
            .any(|node| node.id.to_string().ends_with("copy/reason"))
    };
    assert!(!reason(None, ProfileReason::NoMatch));
    assert!(reason(None, ProfileReason::Settling));
    assert!(reason(None, ProfileReason::Held));
    assert!(reason(Some("docked"), ProfileReason::Matched));
}

#[test]
fn the_search_anchors_are_on_the_page() {
    let tree = state(licensed()).tree().clone();
    for anchor in ["profiles.automatic", "profiles.use"] {
        assert!(
            tree.nodes().any(|n| n.anchor.as_deref() == Some(anchor)),
            "{anchor}"
        );
    }
}

#[test]
fn the_search_offers_use_now_only_while_a_profile_row_draws_it() {
    registered();
    let localizer = Localizer::with_locale("en");
    let offers_use = |model: &PreferencesModel| {
        tessera_ui::preferences::navigation::build_search_index(&localizer)
            .offered(model)
            .entries()
            .iter()
            .any(|entry| entry.key == "profiles.use")
    };
    let model = licensed();
    assert!(
        !offers_use(&model),
        "the one valid profile is in use, so its row has no Use now"
    );
    let model = with_profiles(model, |profiles| profiles.active = None);
    assert!(offers_use(&model), "a profile not in use draws Use now");
    let model = with_profiles(model, |profiles| {
        profiles.rows.clear();
        profiles.active = None;
    });
    assert!(
        !offers_use(&model),
        "no profile row, so no Use now to land on"
    );
}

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

/// The texts of the row of `name`, in reading order.
fn row_texts(tree: &Tree, name: &str) -> Vec<String> {
    let localizer = Localizer::with_locale("en");
    node(tree, &profiles::row_id(&page(), name))
        .nodes()
        .filter_map(|n| n.text.as_ref().map(|text| text.resolve(&localizer)))
        .collect()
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

#[test]
fn profiles_redraw_keeps_unsaved_name_and_cancel_returns_to_editor() {
    registered();
    let mut editor = state(licensed());
    editor.handle_event(&profiles::new_id(&page()), Edit::Press);
    let name = page().keyed("sheet", "edit").child("name");
    editor.handle_event(&name, Edit::Text("Mesa de reunião".into()));
    editor.session_changed();
    assert_eq!(
        node(editor.dialog().unwrap(), &name).state,
        NodeState::Text("Mesa de reunião".into())
    );
}

#[test]
fn profiles_editor_defaults_verdict_file_and_failed_save() {
    use tessera_core::profiles::*;
    use tessera_ui::preferences::ChangeFailure;
    let model = with_profiles(licensed(), |p| {
        p.rows.clear();
        p.active = None;
        p.facts = Some(tessera_app::ProfileFacts {
            revision: "first".into(),
            gap: 8,
            padding: 2,
            layouts: [("del-a0b1".into(), "tall".into())].into(),
            applications: vec![],
            context: ContextFacts {
                outputs: Fact::Known(vec![ConnectedOutput {
                    names: ["del-a0b1", "port-dp", "DP"].map(str::to_owned).into(),
                    connector: Some("DP".into()),
                }]),
                local_time: Fact::Unknown(UnknownReason::NotYetObserved),
                focused_app: Fact::Known(None),
                network: Fact::Known(NetworkFacts {
                    interface: Some("en0".into()),
                    ssid: Fact::Known(Some("Home".into())),
                }),
            },
        });
    });
    let mut editor = state(model);
    let id = page().keyed("sheet", "edit");
    assert!(node(editor.tree(), &profiles::new_id(&page())).enabled);
    editor.handle_event(&profiles::new_id(&page()), Edit::Press);
    assert!(!node(editor.dialog().unwrap(), &id.child("save")).enabled);
    assert_eq!(
        node(editor.dialog().unwrap(), &id.keyed("monitor", "del-a0b1")).state,
        NodeState::Checked(true)
    );
    assert_eq!(
        node(editor.dialog().unwrap(), &id.child("gap")).state,
        NodeState::Text("8".into())
    );
    editor.handle_event(&id.child("name"), Edit::Text("Mesa".into()));
    assert!(node(editor.dialog().unwrap(), &id.child("save")).enabled);
    assert!(
        node(editor.dialog().unwrap(), &id.child("verdict"))
            .live
            .is_some()
    );
    let changes = editor
        .handle_event(&id.child("save"), Edit::Press)
        .expect("a bound control");
    let [PageEffect::Submit(change)] = changes.as_slice() else {
        panic!("no save")
    };
    editor.change_answered(change, &Err(ChangeFailure::Rejected("stale".into())));
    assert_eq!(
        node(editor.dialog().unwrap(), &id.child("name")).state,
        NodeState::Text("Mesa".into())
    );
    editor.handle_escape();
    editor.handle_event(&page().child("file"), Edit::Press);
    assert!(
        !editor
            .dialog()
            .unwrap()
            .nodes()
            .any(|n| n.kind == NodeKind::TextField)
    );
}

#[test]
fn profiles_network_matches_the_platform() {
    use tessera_core::profiles::{Fact, NetworkFacts};
    use tessera_pro::preferences::profiles_pane::network_offer;
    use tessera_ui::Platform;
    let net = Fact::Known(NetworkFacts {
        interface: Some("en0".into()),
        ssid: Fact::Known(Some("Home".into())),
    });
    assert_eq!(network_offer(Platform::Linux, &net), Some(("ssid", "Home")));
    assert_eq!(
        network_offer(Platform::MacOs, &net),
        Some(("interface", "en0"))
    );
    assert_eq!(network_offer(Platform::Windows, &net), None);
}

fn editor_model() -> PreferencesModel {
    with_profiles(licensed(), |p| {
        p.entries = vec![
            serde_json::json!({"name":"docked","when":{"outputs":{"connected-all":["DP"]}},"set":{"rules-disabled":["hand"],"window-margin-size":8}}),
            serde_json::json!({"name":"broken","priority":140,"when":{"outputs":{"count-at-least":1}},"set":{"window-margin-size":7}}),
        ];
        p.indices = vec![0, 1];
    })
}

fn with_verdicts(model: PreferencesModel) -> PreferencesModel {
    with_profiles(model, |p| {
        p.verdicts = vec![Verdict::Active, Verdict::Waiting];
    })
}

#[test]
fn the_buttons_of_a_profile_share_one_line_that_wraps() {
    let page_state = state(editor_model());
    let line = node(page_state.tree(), &profiles::actions_id(&page(), "docked"));
    assert!(line.children.len() > 1, "{line:?}");
    assert_eq!(
        (line.layout.axis, line.layout.wrap),
        (Axis::Horizontal, true)
    );
}
/// A profile of an earlier build names the port; the session has the layout under the new key.
#[test]
fn a_monitor_that_the_profile_names_by_its_port_has_one_row() {
    use tessera_core::profiles::*;
    let model = with_profiles(editor_model(), |p| {
        p.facts = Some(tessera_app::ProfileFacts {
            revision: "first".into(),
            gap: 8,
            padding: 2,
            layouts: [("del-a0b1".into(), "wide".into())].into(),
            applications: vec![],
            context: ContextFacts {
                outputs: Fact::Known(vec![ConnectedOutput {
                    names: ["del-a0b1", "port-dp", "DP"].map(str::to_owned).into(),
                    connector: Some("DP".into()),
                }]),
                local_time: Fact::Unknown(UnknownReason::NotYetObserved),
                focused_app: Fact::Known(None),
                network: Fact::Unknown(UnknownReason::NotYetObserved),
            },
        });
    });
    let mut editor = state(model);
    let edit = profiles::actions_id(&page(), "docked").keyed("edit", "0");
    editor.handle_event(&edit, Edit::Press);
    let id = page().keyed("sheet", "edit");
    let dialog = editor.dialog().unwrap();
    assert_eq!(
        node(dialog, &id.keyed("monitor", "DP")).state,
        NodeState::Checked(true)
    );
    assert!(
        dialog
            .nodes()
            .all(|n| n.id != id.keyed("monitor", "del-a0b1"))
    );
}

#[test]
fn profiles_discard_confirmation_keeps_handwritten_fields_and_unsaved_text() {
    let mut page_state = state(editor_model());
    let id = page().keyed("sheet", "edit");
    page_state.handle_event(
        &profiles::actions_id(&page(), "docked").keyed("edit", "0"),
        Edit::Press,
    );
    page_state.handle_event(&id.child("name"), Edit::Text("Nova mesa".into()));
    page_state.handle_event(&id.child("delete"), Edit::Press);
    assert!(
        node(
            page_state.dialog().unwrap(),
            &page().keyed("sheet", "delete").child("confirm")
        )
        .enabled
    );
    page_state.handle_escape();
    assert_eq!(
        node(page_state.dialog().unwrap(), &id.child("name")).state,
        NodeState::Text("Nova mesa".into())
    );
    assert!(
        node(page_state.dialog().unwrap(), &id.child("kept"))
            .text
            .unwrap()
            .resolve(&Localizer::with_locale("en"))
            .contains("hand")
    );
    assert!(node(page_state.dialog().unwrap(), &id.child("save")).enabled);
    assert_eq!(page_state.focus_return(), Some(id.child("delete")));
    page_state.handle_escape();
    assert!(page_state.dialog().is_none());
    assert_eq!(
        page_state.focus_return(),
        Some(profiles::actions_id(&page(), "docked").keyed("edit", "0"))
    );
}

#[test]
fn deleting_a_profile_focuses_its_successor_last_or_new() {
    use std::cell::RefCell;
    use tessera_ui_test_support::test_support::extension::check_removal_focus;

    registered();
    let edit = |model: &PreferencesModel, i: usize| {
        profiles::edit_id(&page(), &page_state::<ProfilesPaneModel>(model, SECTION), i)
    };
    check_removal_focus(|removed, remaining, expected| {
        // Priority reverses file order. The middle display slot need not be the file index.
        let model =
            |deleted: bool| {
                with_profiles(licensed(), |p| {
                    p.active = None;
                    let file = (0..=remaining).filter(|&i| !deleted || i != remaining - removed);
                    p.entries = file.clone().map(|i| {
                serde_json::json!({
                    "name": format!("desk{i}"), "priority": i,
                    "when": {"outputs":{"count-at-least":1}}, "set":{"window-margin-size":7}
                })
            }).collect();
                    p.indices = (0..p.entries.len()).rev().collect();
                    p.rows = file
                        .rev()
                        .map(|i| ProfileRow {
                            name: format!("desk{i}"),
                            ..ProfileRow::default()
                        })
                        .collect();
                })
            };
        let snapshot = Rc::new(RefCell::new(model(false)));
        let read = Rc::clone(&snapshot);
        let mut state = ProfilesPageState::new(content(), Rc::new(move || read.borrow().clone()));
        state
            .handle_event(&edit(&model(false), removed), Edit::Press)
            .unwrap();
        state
            .handle_event(&page().keyed("sheet", "edit").child("delete"), Edit::Press)
            .unwrap();
        let effects = state
            .handle_event(
                &page().keyed("sheet", "delete").child("confirm"),
                Edit::Press,
            )
            .unwrap();
        let [PageEffect::Submit(change)] = effects.as_slice() else {
            panic!("delete must submit once")
        };
        *snapshot.borrow_mut() = model(true);
        state.session_changed();
        state.change_answered(change, &Ok(()));
        assert!(state.dialog().is_none());
        let target = expected.map_or_else(|| profiles::new_id(&page()), |i| edit(&model(true), i));
        assert!(node(state.tree(), &target).enabled);
        assert_eq!(state.focus_return(), Some(target));
    });
}

#[test]
fn profiles_reorder_refusal_leaves_the_original_order() {
    let mut editor = state(with_profiles(editor_model(), |p| p.rows[1].error = None));
    let changes = editor
        .handle_event(
            &profiles::actions_id(&page(), "docked").keyed("down", "0"),
            Edit::Press,
        )
        .expect("a bound control");
    let [PageEffect::Submit(change)] = changes.as_slice() else {
        panic!("move")
    };
    editor.change_answered(
        change,
        &Err(tessera_ui::preferences::ChangeFailure::Rejected(
            "stale".into(),
        )),
    );
    let rows: Vec<_> = editor
        .tree()
        .nodes()
        .filter(|n| n.kind == NodeKind::ListRow)
        .filter_map(|n| n.id.key("profile"))
        .collect();
    assert_eq!(rows, ["docked", "broken"]);
    assert!(node(editor.tree(), &page().child("failure")).text.is_some());
    editor.change_answered(change, &Ok(()));
    assert!(
        editor.focus_return().is_none(),
        "a late duplicate answer cannot move focus"
    );
    assert!(node(editor.tree(), &page().child("failure")).text.is_some());
}

#[test]
fn profiles_new_is_searchable_and_fix_can_save() {
    registered();
    let model = editor_model();
    assert!(
        tessera_ui::preferences::navigation::build_search_index(&Localizer::with_locale("en"))
            .offered(&model)
            .entries()
            .iter()
            .any(|e| e.key == "profiles.new")
    );
    let mut editor = state(model);
    editor.handle_event(
        &profiles::actions_id(&page(), "broken").keyed("edit", "1"),
        Edit::Press,
    );
    assert!(
        node(
            editor.dialog().unwrap(),
            &page().keyed("sheet", "edit").child("save")
        )
        .enabled
    );
}

#[test]
fn profiles_reasons_are_distinct_and_announced_beside_save() {
    registered();
    let mut editor = state(editor_model());
    let id = page().keyed("sheet", "edit");
    editor.handle_event(&profiles::new_id(&page()), Edit::Press);
    let check = |e: &ProfilesPageState, key: &str| {
        let reason = node(e.dialog().unwrap(), &id.child("reason"));
        assert_eq!(reason.text.unwrap().id, format!("ui-pe-{key}"));
        assert!(!node(e.dialog().unwrap(), &id.child("save")).enabled);
    };
    check(&editor, "need-name");
    for (text, key) in [
        ("x".repeat(65), "long"),
        ("Dócked".into(), "duplicate"),
        ("Desk".into(), "need-when"),
    ] {
        editor.handle_event(&id.child("name"), Edit::Text(text));
        check(&editor, key);
    }
    editor.handle_event(&id.child("time"), Edit::Toggle(true));
    editor.handle_event(&id.child("to"), Edit::Text("00:00".into()));
    check(&editor, "bad-time");
    editor.handle_event(&id.child("to"), Edit::Text("03:00".into()));
    for day in ["mon", "tue", "wed", "thu", "fri"] {
        editor.handle_event(&id.keyed("day", day), Edit::Toggle(false));
    }
    check(&editor, "need-day");
    editor.handle_event(&id.keyed("day", "sun"), Edit::Toggle(true));
    editor.handle_event(&id.child("gap"), Edit::Text("101".into()));
    check(&editor, "bad-px");
    editor.handle_event(&id.child("gap-on"), Edit::Toggle(false));
    check(&editor, "need-set");
}

#[test]
fn profiles_handwritten_time_extension_survives_disabling_the_condition() {
    let mut editor = state(with_profiles(editor_model(), |p| {
        p.entries[0]["when"]["time"] =
            serde_json::json!({"from":"08:00","to":"12:00","future-zone":"keep"});
    }));
    editor.handle_event(
        &profiles::actions_id(&page(), "docked").keyed("edit", "0"),
        Edit::Press,
    );
    let id = page().keyed("sheet", "edit");
    assert!(
        node(editor.dialog().unwrap(), &id.child("kept"))
            .text
            .unwrap()
            .resolve(&Localizer::with_locale("en"))
            .contains("future-zone")
    );
    assert!(!node(editor.dialog().unwrap(), &id.child("time")).enabled);
}

#[test]
fn profiles_the_sheet_says_which_fields_become_comments() {
    tessera_pro::i18n::register();
    let mut editor = state(with_profiles(editor_model(), |p| {
        p.entries[0]["set"]["window-margn-size"] = 4.into();
    }));
    editor.handle_event(
        &profiles::actions_id(&page(), "docked").keyed("edit", "0"),
        Edit::Press,
    );
    let id = page().keyed("sheet", "edit");
    let text = |part: &'static str| {
        node(editor.dialog().unwrap(), &id.child(part))
            .text
            .unwrap()
            .resolve(&Localizer::with_locale("en"))
    };
    let unknown = text("unknown");
    assert!(unknown.contains("become comments"), "{unknown}");
    assert!(unknown.contains("window-margn-size: 4"), "{unknown}");
    assert!(!text("kept").contains("margn"), "it is not kept as a field");
}

#[test]
fn profiles_sheet_and_order_use_the_window_contract_at_both_widths() {
    use tessera_ui::toolkit::drawn::DrawnValues;
    use tessera_ui::toolkit::layout::{Direction, Size, Viewport, solve};
    use tessera_ui_test_support::test_support::TestTable;
    let mut editor = state(editor_model());
    editor.handle_event(&profiles::new_id(&page()), Edit::Press);
    let sheet = editor
        .dialog()
        .expect("the window keeps the sheet above the page");
    assert_eq!(sheet.root().kind, NodeKind::Sheet);
    for width in [430, 1120] {
        let view = Viewport {
            size: Size { width, height: 780 },
            compact: width == 430,
        };
        for tree in [editor.tree(), sheet] {
            let frames = solve(
                tree,
                &TestTable,
                view,
                Direction::Ltr,
                &DrawnValues::for_design(tessera_ui::Design::MacOs),
                |_, limit| Size {
                    width: limit.min(90),
                    height: 24,
                },
            );
            for n in tree.realized_nodes(view.compact).filter(|n| {
                matches!(
                    n.kind,
                    NodeKind::Button | NodeKind::TextField | NodeKind::Switch | NodeKind::Choice
                )
            }) {
                assert!(n.accessible_name.is_some() || n.text.is_some(), "{}", n.id);
                let frame = frames
                    .iter()
                    .find(|f| f.id == n.id)
                    .expect("control laid out");
                assert!(
                    frame.rect.x + frame.rect.width <= width,
                    "{} {:?}",
                    n.id,
                    frame.rect
                );
            }
        }
    }
    editor.handle_escape();
    assert!(editor.dialog().is_none());
}

/// The state of a session with profiles: a verdict for each. A tree that refuses an id would end
/// the program here.
#[test]
fn the_page_opens_with_a_verdict_and_working_buttons_for_each_profile() {
    let model = with_verdicts(editor_model());
    let opened = state(model.clone());
    let nodes: Vec<_> = opened.tree().nodes().collect();
    let verdicts = nodes.iter().filter(|n| n.id.name() == Some("verdict"));
    assert_eq!(verdicts.count(), 2);
    let edits: Vec<_> = nodes
        .iter()
        .filter(|n| n.id.name() == Some("edit"))
        .map(|n| n.id.clone())
        .collect();
    assert_eq!(edits.len(), 2);
    for edit in edits {
        let mut page = state(model.clone());
        page.handle_event(&edit, Edit::Press);
        assert!(page.dialog().is_some(), "{edit:?} opens the sheet");
    }
}

/// The card has no padding of its own, so a child that is no row would touch its edge.
#[test]
fn everything_in_the_card_of_the_profiles_stands_in_a_row() {
    let model = with_verdicts(editor_model());
    let tree = Tree::new(profiles::page(&content(), &model)).unwrap();
    let card = node(&tree, &page().child("list").child("card"));
    assert!(!card.children.is_empty());
    for child in &card.children {
        assert_eq!(child.kind, NodeKind::ListRow, "{:?}", child.id);
    }
}

#[rstest::rstest]
#[case::accepted(true)]
#[case::refused(false)]
fn a_second_up_press_waits_for_the_first_profile_move(#[case] accepted: bool) {
    use tessera_config::ProfileEdit;
    use tessera_core::profiles::{ContextFacts, Fact};
    use tessera_ui::ChangeFailure;

    registered();
    let model = with_profiles(licensed(), |profiles| {
        profiles.rows = ["docked", "evening", "travel"]
            .map(|name| ProfileRow {
                name: name.into(),
                ..ProfileRow::default()
            })
            .into();
        profiles.facts = Some(tessera_app::ProfileFacts {
            revision: "first".into(),
            context: ContextFacts {
                outputs: Fact::Known(vec![]),
                local_time: Fact::Unknown(tessera_core::profiles::UnknownReason::NotYetObserved),
                focused_app: Fact::Known(None),
                network: Fact::Unknown(tessera_core::profiles::UnknownReason::NotYetObserved),
            },
            applications: vec![],
            layouts: Default::default(),
            gap: 0,
            padding: 0,
        });
    });
    let model = Rc::new(std::cell::RefCell::new(model));
    let read = Rc::clone(&model);
    let mut state = ProfilesPageState::new(content(), Rc::new(move || read.borrow().clone()));
    let up = state
        .tree()
        .nodes()
        .find(|node| node.id.key("up") == Some("2"))
        .unwrap()
        .id
        .clone();
    let submit = |revision: &str, from, to| {
        contributed_change(
            SECTION,
            &ProfileChange::Edit {
                revision: revision.into(),
                edit: ProfileEdit::Move { from, to },
            },
            true,
        )
    };
    let first = submit("first", 2, 1);
    assert!(
        state
            .handle_event(&up, Edit::Press)
            .unwrap()
            .contains(&PageEffect::Submit(first.clone()))
    );
    let second = state.handle_event(&up, Edit::Press).unwrap();
    assert!(
        !second
            .iter()
            .any(|effect| matches!(effect, PageEffect::Submit(_))),
        "a stale move escaped: {second:?}"
    );

    if accepted {
        let mut updated = page_state::<ProfilesPaneModel>(&model.borrow(), SECTION);
        updated.rows.swap(1, 2);
        updated.facts.as_mut().unwrap().revision = "second".into();
        set_page_state(&mut model.borrow_mut(), SECTION, &updated);
        let after = state.change_answered(&first, &Ok(()));
        let next: Vec<_> = after
            .into_iter()
            .filter(|effect| matches!(effect, PageEffect::Submit(_)))
            .collect();
        assert_eq!(next, [PageEffect::Submit(submit("second", 1, 0))]);
        assert!(
            !state
                .change_answered(&first, &Ok(()))
                .iter()
                .any(|effect| matches!(effect, PageEffect::Submit(_)))
        );
        updated.rows.swap(0, 1);
        updated.facts.as_mut().unwrap().revision = "third".into();
        set_page_state(&mut model.borrow_mut(), SECTION, &updated);
        state.change_answered(&submit("second", 1, 0), &Ok(()));
        assert_eq!(
            state.focus_return(),
            Some(profiles::actions_id(&page(), "travel").keyed("edit", "0"))
        );
    } else {
        let after =
            state.change_answered(&first, &Err(ChangeFailure::Rejected("move refused".into())));
        assert!(
            !after
                .iter()
                .any(|effect| matches!(effect, PageEffect::Submit(_)))
        );
        assert!(
            state
                .tree()
                .nodes()
                .any(|node| node.level == tessera_ui::toolkit::component::Level::Failure)
        );
        assert!(
            state
                .handle_event(&up, Edit::Press)
                .unwrap()
                .contains(&PageEffect::Submit(first))
        );
    }
}

#[path = "profiles_review.rs"]
mod review;
