// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

#[test]
fn the_page_opens_with_no_dialog_and_the_tester_on_its_first_window() {
    let (state, asked) = page_state();

    assert!(state.dialog().is_none());
    assert_eq!(
        node(state.tree(), &page().child("test").child("window")).selected,
        Some(0)
    );
    assert!(asked.borrow().is_empty());
    assert_eq!(
        state.tree().get(&page()).map(|page| page.kind),
        Some(NodeKind::Group)
    );
}

#[test]
fn choosing_a_window_for_the_tester_shows_it() {
    let (mut state, asked) = page_state();
    let window_choice = page().child("test").child("window");

    state.on_event(&window_choice, Edit::Choice(1));
    assert_eq!(node(state.tree(), &window_choice).selected, Some(1));

    state.on_event(&window_choice, Edit::Choice(9));
    assert_eq!(
        node(state.tree(), &window_choice).selected,
        Some(1),
        "an index past the list rests on the last window"
    );
    assert!(asked.borrow().is_empty());
}

#[test]
fn the_new_button_and_the_empty_list_button_open_the_editor_on_a_new_rule() {
    let (mut state, _) = page_state();

    new_rule(&mut state);
    assert_eq!(
        dialog_node(&state, &dialog_id()).text,
        Some(TextRef::new(tessera_i18n::ids::UI_RULES_DIALOG_NEW))
    );
    assert_eq!(
        dialog_node(
            &state,
            &dialog_id().child("when").child("app").child("entry")
        )
        .state,
        NodeState::Text(String::new())
    );
    assert!(
        dialog_node(
            &state,
            &dialog_id().child("then").child("float").child("switch")
        )
        .state
            == NodeState::Checked(true),
        "a new rule opens with the exception ticked"
    );

    let mut bare = model();
    bare.floating.applications.clear();
    let (mut state, _) = Session::default().page_over(bare);
    press(&mut state, &rules::empty_action_id(&page()));
    assert!(state.dialog().is_some());
}

#[test]
fn the_window_asks_for_a_rule_on_an_application() {
    let (mut state, _) = page_state();

    state.open_new_rule(Some("org.mozilla.firefox"), None);

    assert_eq!(
        dialog_node(
            &state,
            &dialog_id().child("when").child("app").child("entry")
        )
        .state,
        NodeState::Text("org.mozilla.firefox".to_owned()),
        "the form holds the literal pattern of the class"
    );
    assert!(
        missing(
            state.dialog().expect("the editor is open"),
            &dialog_id().child("when").child("title").child("entry")
        ),
        "no title field while the rule matches the application"
    );
}

#[test]
fn the_window_asks_for_a_rule_on_the_title_it_gave() {
    let (mut state, _) = page_state();

    state.open_new_rule(Some("org.mozilla.firefox"), Some("Mozilla Firefox"));

    let when = dialog_id().child("when");
    assert_eq!(
        dialog_node(&state, &when.child("app").child("entry")).state,
        NodeState::Text("org.mozilla.firefox".to_owned())
    );
    assert_eq!(
        dialog_node(&state, &when.child("title").child("entry")).state,
        NodeState::Text("Mozilla Firefox".to_owned()),
        "the form holds the title the window gave"
    );
    assert!(
        dialog_node(&state, &when.child("match").keyed("option", "contains")).state
            == NodeState::Checked(true),
        "the rule matches a title that contains it"
    );
}

#[test]
fn cancel_and_close_take_the_dialog_away_and_nothing_is_sent() {
    let (mut state, asked) = page_state();
    for leave in [
        dialog_id().child("footer").child("cancel"),
        dialog_id().child("close"),
    ] {
        new_rule(&mut state);
        press(&mut state, &leave);
        assert!(state.dialog().is_none());
    }
    assert!(asked.borrow().is_empty());
}

#[test]
fn closing_the_editor_without_saving_returns_the_focus_to_the_control_that_opened_it() {
    let (mut state, _) = page_state();
    new_rule(&mut state);
    assert_eq!(state.focus_return(), None, "the editor holds the focus");
    press(&mut state, &dialog_id().child("footer").child("cancel"));
    assert_eq!(focus_of(&state), rules::new_id(&page()));
    assert_eq!(state.announcement(), None);

    let row = rows(&state, "exceptions").remove(0);
    press(&mut state, &rules::control_id(&row, "edit"));
    press(&mut state, &dialog_id().child("close"));
    assert_eq!(focus_of(&state), rules::control_id(&row, "edit"));

    state.open_new_rule(Some("org.mozilla.firefox"), None);
    press(&mut state, &dialog_id().child("close"));
    assert_eq!(
        focus_of(&state),
        rules::new_id(&page()),
        "no control asked for it: the button that makes a rule"
    );

    let mut bare = model();
    bare.floating.applications.clear();
    let (mut state, _) = Session::default().page_over(bare);
    let action = rules::empty_action_id(&page());
    press(&mut state, &action);
    press(&mut state, &dialog_id().child("footer").child("cancel"));
    assert_eq!(focus_of(&state), action);
}

#[test]
fn saving_a_rule_says_so_and_sends_the_focus_to_its_row() {
    let (mut state, _) = page_state();
    new_rule(&mut state);
    type_app(&mut state, "org.mozilla.firefox");
    press(&mut state, &save_id());
    assert_eq!(
        state.announcement(),
        Some(&TextRef::new(tessera_i18n::ids::UI_RULES_SAVED))
    );
    let added = rows(&state, "exceptions").pop().expect("the new rule");
    assert_eq!(focus_of(&state), added);
    assert!(card(&state, &added).contains("firefox"));

    let first = rows(&state, "exceptions").remove(0);
    press(&mut state, &rules::control_id(&first, "edit"));
    press(&mut state, &save_id());
    assert_eq!(
        state.announcement(),
        Some(&TextRef::new(tessera_i18n::ids::UI_RULES_SAVED))
    );
    assert_eq!(focus_of(&state), first);
}

#[test]
fn saving_with_the_apply_switch_says_how_many_open_windows_it_reached() {
    let (mut state, _) = page_state();
    new_rule(&mut state);
    type_app(&mut state, "org.mozilla.firefox");
    state.on_event(
        &dialog_id().child("apply").child("switch"),
        Edit::Toggle(true),
    );
    press(&mut state, &save_id());
    assert_eq!(
        state.announcement(),
        Some(
            &TextRef::new(tessera_i18n::ids::UI_RULES_SAVED_APPLIED)
                .arg("count", TextArg::Count(1))
        )
    );
}

#[test]
fn a_refused_save_or_removal_says_nothing_and_moves_no_focus() {
    let (mut state, _) = Session {
        refusal: Some("no"),
        ..Session::default()
    }
    .page();
    new_rule(&mut state);
    type_app(&mut state, "org.mozilla.firefox");
    press(&mut state, &save_id());
    assert_eq!((state.announcement(), state.focus_return()), (None, None));

    let row = rows(&state, "exceptions").remove(0);
    state.on_event(&rules::control_id(&row, "remove"), Edit::Press);
    assert!(!state.refusals().is_empty(), "the session refused");
    assert_eq!((state.announcement(), state.focus_return()), (None, None));
}

/// A restored hand-written rule focuses its edit button.
#[test]
fn a_restored_hand_written_rule_sends_the_focus_to_its_pencil() {
    let mut model = model();
    model.floating.applications = vec![
        FloatingBundle {
            bundle_id: "org.gnome.Calculator".to_owned(),
            window_titles: vec!["^Doc.*s$".to_owned()],
            enabled: true,
            open_in_main: false,
            sticky: false,
            open_fullscreen: false,
            float_placement: None,
        },
        FloatingBundle {
            bundle_id: "org.gimp.Gimp".to_owned(),
            window_titles: Vec::new(),
            enabled: true,
            open_in_main: false,
            sticky: false,
            open_fullscreen: false,
            float_placement: None,
        },
    ];
    let (mut state, _) = Session::default().page_over(model);
    let first = rows(&state, "exceptions").remove(0);
    press(&mut state, &rules::control_id(&first, "remove"));
    press(
        &mut state,
        &page().keyed("toast", "removed").child("action"),
    );
    assert_eq!(
        focus_of(&state),
        rules::control_id(&first, "edit"),
        "the pencil of the restored rule"
    );
}

#[test]
fn removing_a_rule_says_so_and_sends_the_focus_to_the_rule_that_takes_its_place() {
    let (mut state, _) = page_state();
    let toast = page().keyed("toast", "removed");
    let first = rows(&state, "exceptions").remove(0);
    press(&mut state, &rules::control_id(&first, "remove"));
    assert_eq!(
        state.announcement(),
        Some(&TextRef::new(tessera_i18n::ids::UI_RULES_REMOVED))
    );
    assert!(card(&state, &focus_of(&state)).contains("gimp"), "the next");

    press(&mut state, &toast.child("action"));
    assert_eq!(
        state.announcement(),
        Some(&TextRef::new(tessera_i18n::ids::UI_RULES_RESTORED))
    );
    assert_eq!(
        focus_of(&state),
        rules::control_id(&first, "edit"),
        "the pencil of the rule that came back"
    );

    let last = rows(&state, "exceptions").pop().expect("the last rule");
    press(&mut state, &rules::control_id(&last, "remove"));
    assert!(
        card(&state, &focus_of(&state)).contains("inbox"),
        "the one before, as nothing follows"
    );

    let mut single = model();
    single.floating.applications.truncate(1);
    let (mut state, _) = Session::default().page_over(single);
    let only = rows(&state, "exceptions").remove(0);
    press(&mut state, &rules::control_id(&only, "remove"));
    assert_eq!(
        focus_of(&state),
        rules::new_id(&page()),
        "no rule is left in the list"
    );
}

#[test]
fn moving_an_area_rule_says_where_it_went_and_the_focus_follows_it() {
    let (mut state, _) = page_state();
    let first = rows(&state, "areas").remove(0);
    press(&mut state, &rules::control_id(&first, "move-later"));
    let spoken = state
        .announcement()
        .expect("the move is announced")
        .resolve(&Localizer::with_locale("en"));
    assert!(spoken.ends_with("is now workspace rule 2."), "{spoken}");
    let moved = focus_of(&state);
    assert_eq!(moved, rows(&state, "areas")[1]);
    assert!(card(&state, &moved).contains("firefox"));

    press(&mut state, &rules::control_id(&moved, "move-later"));
    assert_eq!(
        (state.announcement(), state.focus_return()),
        (None, None),
        "the last rule cannot go later: the input changed nothing"
    );
}

#[test]
fn every_field_of_the_form_follows_the_event_it_takes() {
    let (mut state, _) = page_state();
    new_rule(&mut state);
    let when = dialog_id().child("when");
    let then = dialog_id().child("then");

    type_app(&mut state, "org.mozilla.firefox");
    assert_eq!(
        dialog_node(&state, &when.child("app").child("entry")).state,
        NodeState::Text("org.mozilla.firefox".to_owned())
    );

    let exact = when.child("match").keyed("option", "exact");
    state.on_event(&exact, Edit::Press);
    assert_eq!(
        dialog_node(&state, &exact).state,
        NodeState::Checked(false),
        "a radio takes a toggle on, not a press"
    );
    state.on_event(&exact, Edit::Toggle(true));
    state.on_event(
        &when.child("title").child("entry"),
        Edit::Text("Inbox".into()),
    );
    let options = ["app", "contains", "exact"].map(|key| {
        dialog_node(&state, &when.child("match").keyed("option", key))
            .state
            .clone()
    });
    assert_eq!(
        options,
        [
            NodeState::Checked(false),
            NodeState::Checked(false),
            NodeState::Checked(true)
        ]
    );
    assert_eq!(
        dialog_node(&state, &when.child("title").child("entry")).state,
        NodeState::Text("Inbox".to_owned())
    );

    state.on_event(&then.child("float").child("switch"), Edit::Toggle(false));
    assert_eq!(
        dialog_node(&state, &then.child("float").child("switch")).state,
        NodeState::Checked(false)
    );
    assert!(
        !dialog_node(&state, &save_id()).enabled,
        "no effect, no save"
    );

    state.on_event(&then.child("area").child("switch"), Edit::Toggle(true));
    assert!(dialog_node(&state, &save_id()).enabled);
    state.on_event(&then.child("area").child("choice"), Edit::Choice(7));
    assert_eq!(
        dialog_node(&state, &then.child("area").child("choice")).selected,
        Some(0),
        "an index the list does not offer changes nothing"
    );
    state.on_event(&then.child("area").child("choice"), Edit::Choice(0));
    assert_eq!(
        dialog_node(&state, &then.child("area").child("choice")).selected,
        Some(0)
    );
    state.on_event(&then.child("area").child("switch"), Edit::Toggle(false));
    assert_eq!(
        dialog_node(&state, &then.child("area").child("choice")).selected,
        None
    );
}

#[test]
fn an_open_window_fills_the_application_and_its_title() {
    let (mut state, _) = page_state();
    new_rule(&mut state);
    let windows = dialog_id().child("when").child("app").child("windows");

    state.on_event(&windows, Edit::Choice(1));

    assert_eq!(
        dialog_node(
            &state,
            &dialog_id().child("when").child("app").child("entry")
        )
        .state,
        NodeState::Text("Terminal".to_owned())
    );
    state.on_event(&windows, Edit::Choice(7));
    assert_eq!(
        dialog_node(
            &state,
            &dialog_id().child("when").child("app").child("entry")
        )
        .state,
        NodeState::Text("Terminal".to_owned()),
        "an index past the windows changes nothing"
    );
}

#[test]
fn save_is_off_without_an_application_and_an_event_on_it_changes_nothing() {
    let (mut state, asked) = page_state();
    new_rule(&mut state);

    press(&mut state, &save_id());

    assert!(state.dialog().is_some());
    assert!(asked.borrow().is_empty());
}

#[test]
fn saving_a_new_rule_asks_the_session_closes_the_editor_and_lists_the_rule() {
    let (mut state, asked) = page_state();
    let before = rows(&state, "exceptions").len();
    new_rule(&mut state);
    type_app(&mut state, "org.mozilla.firefox");

    press(&mut state, &save_id());

    assert!(state.dialog().is_none());
    assert_eq!(
        *asked.borrow(),
        [PreferencesChange::AddRule {
            app: "org.mozilla.firefox".to_owned(),
            condition: RuleCondition::App,
            effect: RuleEffect::Float,
            open_in_main: false,
            sticky: false,
            open_fullscreen: false,
            float_placement: None,
        }]
    );
    assert_eq!(rows(&state, "exceptions").len(), before + 1);
}

#[test]
fn escape_closes_the_editor_drops_its_draft_and_returns_the_focus() {
    let (mut state, asked) = page_state();
    new_rule(&mut state);
    type_app(&mut state, "org.mozilla.fir");

    assert_eq!(
        state.on_escape(),
        tessera_ui::preferences::pages::state::Escape::Closed
    );

    assert!(state.dialog().is_none(), "Escape leaves the editor");
    assert_eq!(focus_of(&state), rules::new_id(&page()));
    assert!(asked.borrow().is_empty(), "nothing is saved");
    new_rule(&mut state);
    assert_eq!(
        dialog_node(
            &state,
            &dialog_id().child("when").child("app").child("entry")
        )
        .state,
        NodeState::Text(String::new()),
        "the next editor starts from a fresh form"
    );
}

#[test]
fn escape_with_no_editor_open_changes_nothing() {
    let (mut state, asked) = page_state();
    let before = state.tree().clone();

    assert_eq!(
        state.on_escape(),
        tessera_ui::preferences::pages::state::Escape::Pass
    );

    assert_eq!(*state.tree(), before);
    assert_eq!(state.focus_return(), None);
    assert!(asked.borrow().is_empty());
}

#[test]
fn escape_during_a_pick_cancels_it() {
    let picker = Rc::new(Picker::default());
    let (mut state, _) = Session {
        picker: Some(Rc::clone(&picker)),
        ..Session::default()
    }
    .page();
    new_rule(&mut state);
    state.begin_pick(Box::new(|_| {}));

    assert_eq!(
        state.on_escape(),
        tessera_ui::preferences::pages::state::Escape::Closed
    );

    assert!(picker.cancelled.get(), "the pick that was running ends");
    assert!(state.dialog().is_none());
}
