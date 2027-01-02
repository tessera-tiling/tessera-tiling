// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

#[test]
fn a_save_the_session_refuses_keeps_the_editor_with_the_fields_and_says_why() {
    let (mut state, asked) = Session {
        refusal: Some("no room"),
        ..Session::default()
    }
    .page();
    new_rule(&mut state);
    type_app(&mut state, "org.mozilla.firefox");

    let outcome = state.on_event(&save_id(), Edit::Press);

    assert_eq!(
        request(outcome),
        None,
        "the editor says it, the window need not"
    );
    assert_eq!(asked.borrow().len(), 1);
    let banner = dialog_node(&state, &dialog_id().keyed("banner", "error"));
    assert_eq!(
        banner.children[0].children[0].text,
        Some(
            TextRef::new(tessera_i18n::ids::UI_RULE_EDITOR_SAVE_FAILED_REASON)
                .arg("reason", TextArg::Data("no room".to_owned()))
        )
    );
    assert_eq!(
        dialog_node(
            &state,
            &dialog_id().child("when").child("app").child("entry")
        )
        .state,
        NodeState::Text("org.mozilla.firefox".to_owned())
    );

    type_app(&mut state, "org.mozilla.firefox ");
    assert!(
        missing(
            state.dialog().unwrap(),
            &dialog_id().keyed("banner", "error")
        ),
        "the next edit takes the reason away"
    );
}

#[test]
fn a_refused_save_keeps_its_reason_across_a_refresh_and_a_language_switch() {
    fn banner_text(state: &RulesPageState) -> Option<TextRef> {
        dialog_node(state, &dialog_id().keyed("banner", "error")).children[0].children[0]
            .text
            .clone()
    }
    let (mut state, _) = Session {
        refusal: Some("no room"),
        ..Session::default()
    }
    .page();
    new_rule(&mut state);
    type_app(&mut state, "org.mozilla.firefox");
    press(&mut state, &save_id());
    let expected = TextRef::new(tessera_i18n::ids::UI_RULE_EDITOR_SAVE_FAILED_REASON)
        .arg("reason", TextArg::Data("no room".to_owned()));
    assert_eq!(banner_text(&state), Some(expected.clone()));

    // A plain refresh rebuilds the tree over the same session: the refusal stays.
    state.session_changed();
    assert_eq!(
        banner_text(&state),
        Some(expected.clone()),
        "an ordinary refresh keeps the refusal"
    );

    // A language switch re-words the tree: the refusal stays to be re-read.
    state.set_localizer(Rc::new(Localizer::with_locale("pt-BR")));
    assert_eq!(
        banner_text(&state),
        Some(expected),
        "a language switch keeps the refusal until it is re-read"
    );
}

#[test]
fn editing_a_rule_opens_it_and_saving_rewrites_it_where_it_stands() {
    let (mut state, asked) = page_state();
    let row = rows(&state, "exceptions").remove(0);

    press(&mut state, &rules::control_id(&row, "edit"));
    assert_eq!(
        dialog_node(&state, &dialog_id()).text,
        Some(TextRef::new(tessera_i18n::ids::UI_RULES_EDIT))
    );
    assert!(
        !missing(
            state.dialog().unwrap(),
            &dialog_id().child("when").child("app").child("windows")
        ),
        "an edited rule is offered the open windows as a new one is"
    );
    assert_eq!(
        dialog_node(
            &state,
            &dialog_id().child("when").child("app").child("entry")
        )
        .state,
        NodeState::Text("org.gnome.Calculator".to_owned())
    );
    state.on_event(
        &dialog_id().child("then").child("area").child("switch"),
        Edit::Toggle(true),
    );
    press(&mut state, &save_id());

    assert!(state.dialog().is_none());
    assert_eq!(
        *asked.borrow(),
        [PreferencesChange::ReplaceRule {
            source: RuleSource::Floating { index: 0 },
            title_position: 0,
            app: "org.gnome.Calculator".to_owned(),
            condition: RuleCondition::App,
            effect: RuleEffect::Both(tessera_core::rules::RuleDestination::named(
                tessera_core::model::WorkspaceId::new(0)
            )),
            open_in_main: false,
            sticky: false,
            open_fullscreen: false,
            float_placement: None,
        }]
    );
}

#[rstest::rstest]
#[case::main_pane("open-in-main", (true, false, false))]
#[case::sticky("sticky", (false, true, false))]
#[case::full_screen("open-fullscreen", (false, false, true))]
fn each_switch_of_the_effect_moves_and_is_saved(
    #[case] switch: &'static str,
    #[case] saved: (bool, bool, bool),
) {
    let (mut state, asked) = page_state();
    let row = rows(&state, "exceptions").remove(0);
    press(&mut state, &rules::control_id(&row, "edit"));
    let switch = dialog_id().child("then").child(switch);

    state.on_event(&switch, Edit::Toggle(true));

    assert_eq!(dialog_node(&state, &switch).state, NodeState::Checked(true));
    press(&mut state, &save_id());
    let asked = asked.borrow();
    let [
        PreferencesChange::ReplaceRule {
            open_in_main,
            sticky,
            open_fullscreen,
            ..
        },
    ] = asked[..]
    else {
        panic!("one rule is rewritten: {asked:?}");
    };
    assert_eq!((open_in_main, sticky, open_fullscreen), saved);
}

#[test]
fn applying_to_the_open_windows_follows_the_save_only_when_a_window_is_reached() {
    let (mut state, asked) = page_state();
    new_rule(&mut state);
    type_app(&mut state, "org.mozilla.firefox");
    state.on_event(
        &dialog_id().child("apply").child("switch"),
        Edit::Toggle(true),
    );
    assert_eq!(
        dialog_node(&state, &dialog_id().child("apply").child("switch")).state,
        NodeState::Checked(true)
    );
    press(&mut state, &save_id());
    assert_eq!(asked.borrow().len(), 2);
    assert_eq!(
        asked.borrow()[1],
        PreferencesChange::ApplyRuleToOpenWindows {
            app: "org.mozilla.firefox".to_owned(),
            condition: RuleCondition::App,
            effect: RuleEffect::Float,
        }
    );

    let (mut state, asked) = page_state();
    new_rule(&mut state);
    type_app(&mut state, "org.nobody.Home");
    state.on_event(
        &dialog_id().child("apply").child("switch"),
        Edit::Toggle(true),
    );
    press(&mut state, &save_id());
    assert_eq!(asked.borrow().len(), 1, "no window is reached, so no apply");
}

#[test]
fn removing_a_rule_shows_the_notice_and_its_button_takes_it_back() {
    let (mut state, asked) = page_state();
    let toast = page().keyed("toast", "removed");
    assert!(missing(state.tree(), &toast));
    let row = rows(&state, "exceptions").remove(0);

    press(&mut state, &rules::control_id(&row, "remove"));
    assert!(!missing(state.tree(), &toast));
    assert_eq!(rows(&state, "exceptions").len(), 2);

    press(&mut state, &toast.child("action"));
    assert!(missing(state.tree(), &toast));
    assert_eq!(rows(&state, "exceptions").len(), 3);
    let asked = asked.borrow();
    assert_eq!(asked[0], PreferencesChange::RemoveFloatingRule { index: 0 });
    assert!(matches!(
        asked[1],
        PreferencesChange::RestoreFloatingRule { .. }
    ));
}

#[test]
fn a_removal_notice_expires_without_restoring_the_rule() {
    let (mut state, asked) = page_state();
    let toast = page().keyed("toast", "removed");
    let row = rows(&state, "exceptions").remove(0);
    press(&mut state, &rules::control_id(&row, "remove"));
    let notice = state.tree().get(&toast).expect("removal notice");
    assert_eq!(
        tessera_ui::preferences::pages::notices::lifetime(notice),
        tessera_ui::preferences::pages::notices::TOAST_ACTION_LIFETIME
    );
    state.expire_toast();
    assert!(missing(state.tree(), &toast));
    state.session_changed();
    assert!(
        missing(state.tree(), &toast),
        "expiry clears undo, not only its view"
    );
    assert_eq!(asked.borrow().len(), 1);
}

#[test]
fn a_removal_the_session_refuses_comes_back_as_the_failure_and_the_rule_stays() {
    let (mut state, _) = Session {
        refusal: Some("no"),
        ..Session::default()
    }
    .page();
    let row = rows(&state, "exceptions").remove(0);

    state.on_event(&rules::control_id(&row, "remove"), Edit::Press);
    let failure = state.refusals().pop().expect("the session refused");

    assert_eq!(failure, ChangeFailure::Rejected("no".to_owned()));
    assert_eq!(rows(&state, "exceptions").len(), 3);
    assert!(missing(state.tree(), &page().keyed("toast", "removed")));
}

#[test]
fn a_rules_switch_turns_it_on_or_off_and_a_refusal_puts_it_back() {
    let (mut state, asked) = page_state();
    let row = rows(&state, "exceptions").remove(0);

    state.on_event(&rules::control_id(&row, "enabled"), Edit::Toggle(false));

    assert_eq!(
        node(state.tree(), &rules::control_id(&row, "enabled")).state,
        NodeState::Checked(false)
    );
    assert_eq!(
        *asked.borrow(),
        [PreferencesChange::SetRuleEnabled {
            source: RuleSource::Floating { index: 0 },
            enabled: false
        }]
    );
    state.on_event(&rules::control_id(&row, "enabled"), Edit::Press);
    assert_eq!(asked.borrow().len(), 1, "a switch takes a toggle only");

    let (mut state, _) = Session {
        refusal: Some("no"),
        ..Session::default()
    }
    .page();
    let row = rows(&state, "exceptions").remove(0);
    state.on_event(&rules::control_id(&row, "enabled"), Edit::Toggle(false));
    assert!(!state.refusals().is_empty(), "the session refused");
    assert_eq!(
        node(state.tree(), &rules::control_id(&row, "enabled")).state,
        NodeState::Checked(true)
    );
}

#[test]
fn an_area_rule_moves_by_its_buttons_and_the_end_of_the_list_takes_no_event() {
    let (mut state, asked) = page_state();
    let first = rows(&state, "areas").remove(0);

    press(&mut state, &rules::control_id(&first, "move-earlier"));
    assert!(
        asked.borrow().is_empty(),
        "the first rule cannot go earlier"
    );
    press(&mut state, &rules::control_id(&first, "move-later"));

    assert_eq!(
        *asked.borrow(),
        [PreferencesChange::MoveWorkspaceAssignment { index: 0, to: 1 }]
    );
    let order: Vec<String> = rows(&state, "areas")
        .iter()
        .map(|row| card(&state, row))
        .collect();
    assert!(order[0].contains("slack"), "{order:?}");
}

#[test]
fn the_default_for_the_other_windows_is_the_radio_the_user_presses() {
    let (mut state, asked) = page_state();
    let mode = page().child("others").child("card").child("mode");
    let float = mode.keyed("option", "float");
    let tile = mode.keyed("option", "tile");
    assert_eq!(node(state.tree(), &float).state, NodeState::Checked(true));

    state.on_event(&tile, Edit::Press);
    assert!(
        asked.borrow().is_empty(),
        "a radio takes a toggle on, not a press"
    );
    state.on_event(&tile, Edit::Toggle(true));

    assert_eq!(
        *asked.borrow(),
        [PreferencesChange::SetFloatingIsBlacklist(true)]
    );
    assert_eq!(node(state.tree(), &float).state, NodeState::Checked(false));
    assert_eq!(node(state.tree(), &tile).state, NodeState::Checked(true));

    state.on_event(&float, Edit::Toggle(false));
    assert_eq!(asked.borrow().len(), 1, "a radio takes a toggle on only");
}

#[test]
fn a_default_the_session_refuses_stays_as_it_was() {
    let (mut state, _) = Session {
        refusal: Some("no"),
        ..Session::default()
    }
    .page();
    let mode = page().child("others").child("card").child("mode");

    state.on_event(&mode.keyed("option", "tile"), Edit::Toggle(true));
    assert!(!state.refusals().is_empty(), "the session refused");

    assert_eq!(
        node(state.tree(), &mode.keyed("option", "float")).state,
        NodeState::Checked(true)
    );
}

#[test]
fn the_session_changing_on_its_own_moves_the_default_and_keeps_the_editor() {
    let session = Rc::new(RefCell::new(model()));
    let held = Rc::clone(&session);
    let state = RulesState::new(
        model(),
        Rc::new(Localizer::with_locale("en")),
        Rc::new(|| OpenWindows::Listed(Vec::new())),
        None,
    );
    let mut page_state =
        RulesPageState::new(window(), state, Box::new(move || held.borrow().clone()));
    page_state.open_new_rule(None, None);

    session.borrow_mut().floating.is_blacklist = true;
    page_state.session_changed();

    let mode = page().child("others").child("card").child("mode");
    assert_eq!(
        node(page_state.tree(), &mode.keyed("option", "tile")).state,
        NodeState::Checked(true)
    );
    assert!(page_state.dialog().is_some());
}

#[test]
fn rules_the_session_changed_on_its_own_are_listed_after_session_changed() {
    let session = Rc::new(RefCell::new(model()));
    let held = Rc::clone(&session);
    let state = RulesState::new(
        model(),
        Rc::new(Localizer::with_locale("en")),
        Rc::new(|| OpenWindows::Listed(Vec::new())),
        None,
    );
    let mut page_state =
        RulesPageState::new(window(), state, Box::new(move || held.borrow().clone()));
    let (exceptions, areas) = (
        rows(&page_state, "exceptions").len(),
        rows(&page_state, "areas").len(),
    );

    {
        let mut session = session.borrow_mut();
        session.floating.applications.push(FloatingBundle {
            bundle_id: "org.mozilla.firefox".to_owned(),
            window_titles: Vec::new(),
            enabled: true,
            open_in_main: false,
            sticky: false,
            open_fullscreen: false,
            float_placement: None,
        });
        session.workspace_assignment_rows.pop();
    }
    page_state.session_changed();

    assert_eq!(rows(&page_state, "exceptions").len(), exceptions + 1);
    assert_eq!(rows(&page_state, "areas").len(), areas - 1);
}

#[test]
fn removing_or_undoing_a_rule_closes_an_editor_that_named_another_place() {
    let (mut state, asked) = page_state();
    let toast = page().keyed("toast", "removed");
    let rows_of = rows(&state, "exceptions");

    press(&mut state, &rules::control_id(&rows_of[0], "edit"));
    press(&mut state, &rules::control_id(&rows_of[1], "remove"));
    assert!(state.dialog().is_none(), "the place may name another rule");

    edit_first(&mut state, "exceptions");
    assert!(state.dialog().is_some());
    press(&mut state, &toast.child("action"));
    assert!(state.dialog().is_none());
    assert!(
        asked
            .borrow()
            .iter()
            .all(|change| !matches!(change, PreferencesChange::ReplaceRule { .. })),
        "no save rewrote a rule"
    );
}

#[test]
fn a_refresh_that_moves_or_changes_the_rules_closes_the_editor_of_a_rule() {
    let edits: [Change; 4] = [
        ("the rules move", |model| {
            model.workspace_assignment_rows.swap(0, 1);
        }),
        ("the edited row changes", |model| {
            model.floating.applications[0].bundle_id = "org.mozilla.firefox".to_owned();
        }),
        ("a new exception comes", |model| {
            model.floating.applications.push(calculator());
        }),
        ("a rule before it goes", |model| {
            model.floating.applications.remove(0);
        }),
    ];
    for (what, change) in edits {
        for list in ["exceptions", "areas"] {
            let (mut state, session) = live_page(model());
            edit_first(&mut state, list);
            assert!(state.dialog().is_some());

            change(&mut session.borrow_mut());
            state.session_changed();

            assert!(state.dialog().is_none(), "{what}, editing {list}");
        }
    }
}

#[test]
fn a_refresh_that_shifts_an_identical_rule_into_the_edited_row_closes_the_editor() {
    let mut twins = model();
    twins.floating.applications = vec![calculator(), calculator()];
    let (mut state, session) = live_page(twins);
    edit_first(&mut state, "exceptions");

    session.borrow_mut().floating.applications.remove(0);
    state.session_changed();

    assert!(
        state.dialog().is_none(),
        "the rule in that row is the other one"
    );
}

#[test]
fn a_refresh_that_leaves_the_rules_as_they_were_keeps_the_editor_of_a_rule() {
    let (mut state, session) = live_page(model());
    edit_first(&mut state, "exceptions");
    type_app(&mut state, "org.mozilla.firefox");

    session.borrow_mut().floating.is_blacklist = true;
    state.session_changed();

    assert_eq!(
        dialog_node(
            &state,
            &dialog_id().child("when").child("app").child("entry")
        )
        .state,
        NodeState::Text("org.mozilla.firefox".to_owned())
    );
}
