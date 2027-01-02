// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

#[test]
fn a_language_swap_keeps_the_open_editor_and_its_draft_and_words_the_tree_anew() {
    let (mut state, _) = page_state();
    let first = rows(&state, "areas").remove(0);
    let button = rules::control_id(&first, "move-later");
    let said = |state: &RulesPageState| node(state.tree(), &button).accessible_name.clone();
    let before = said(&state);
    new_rule(&mut state);
    type_app(&mut state, "org.mozilla.fir");

    let portuguese = Localizer::with_locale("pt-BR");
    state.set_localizer(Rc::new(Localizer::with_locale("pt-BR")));
    assert_eq!(
        node(state.tree(), &button).text,
        None,
        "the button stays an icon with no text"
    );

    assert_ne!(
        said(&state),
        before,
        "the rule sentence is in the new language"
    );
    let TextArg::Data(sentence) = &said(&state).expect("a text").args[0].1 else {
        panic!("the rule sentence is the data of the text");
    };
    assert!(sentence.contains(&portuguese.text("ui-rules-condition-app")));
    assert_eq!(
        dialog_node(
            &state,
            &dialog_id().child("when").child("app").child("entry")
        )
        .state,
        NodeState::Text("org.mozilla.fir".to_owned())
    );
}

#[test]
fn the_small_window_switch_asks_the_session_and_turns_the_limit_on() {
    let mut model = model_floating_small_windows(false);
    model.floating.small_window_threshold = tessera_core::window_limit::SMALL_WINDOW_SIZE_DEFAULT;
    let (mut state, asked) = Session::default().page_over(model);
    let (switch, threshold) = small_windows();
    assert_eq!(node(state.tree(), &switch).state, NodeState::Checked(false));
    assert!(!node(state.tree(), &threshold).enabled);

    state.on_event(&switch, Edit::Toggle(true));

    assert_eq!(
        *asked.borrow(),
        [small_windows_rule(Some(
            tessera_core::window_limit::SMALL_WINDOW_SIZE_DEFAULT
        ))]
    );
    assert_eq!(node(state.tree(), &switch).state, NodeState::Checked(true));
    assert!(node(state.tree(), &threshold).enabled);

    state.on_event(&switch, Edit::Toggle(false));
    assert_eq!(asked.borrow()[1], small_windows_rule(None));
    assert!(!node(state.tree(), &threshold).enabled);
}

#[test]
fn the_small_window_limit_is_a_number_the_session_takes() {
    let (mut state, asked) = Session::default().page_over(model_floating_small_windows(true));
    let (_, threshold) = small_windows();
    let (low, high) = NumericField::SmallWindowThreshold.bounds();

    state.on_event(&threshold, Edit::Number(640));
    assert_eq!(*asked.borrow(), [small_windows_rule(Some(640))]);
    assert_eq!(
        node(state.tree(), &threshold).state,
        NodeState::Number(NumberState {
            value: 640,
            low,
            high,
            step: 1,
            draft: None,
        })
    );

    state.on_event(&threshold, Edit::Press);
    state.on_event(&threshold, Edit::Toggle(true));
    assert_eq!(asked.borrow().len(), 1, "only a number is sent");
}

#[test]
fn the_small_window_limit_takes_nothing_while_the_switch_is_off() {
    let (mut state, asked) = Session::default().page_over(model_floating_small_windows(false));
    let (_, threshold) = small_windows();

    state.on_event(&threshold, Edit::Number(640));

    assert!(asked.borrow().is_empty());
}

#[test]
fn a_small_window_change_the_session_refuses_shows_the_confirmed_value_again() {
    let (mut state, _) = Session {
        refusal: Some("no"),
        ..Session::default()
    }
    .page_over(model_floating_small_windows(false));
    let (switch, threshold) = small_windows();

    state.on_event(&switch, Edit::Toggle(true));
    assert!(!state.refusals().is_empty(), "the session refused");
    assert_eq!(node(state.tree(), &switch).state, NodeState::Checked(false));
    assert!(!node(state.tree(), &threshold).enabled);

    let (mut state, _) = Session {
        refusal: Some("no"),
        ..Session::default()
    }
    .page_over(model_floating_small_windows(true));
    state.on_event(&threshold, Edit::Number(640));
    assert!(!state.refusals().is_empty(), "the session refused");
    let NodeState::Number(shown) = &node(state.tree(), &threshold).state else {
        panic!("the limit is a number");
    };
    assert_eq!(shown.value, 420);
}

#[test]
fn a_node_the_tree_does_not_offer_changes_nothing() {
    let (mut state, asked) = page_state();
    let ghost = page().keyed("toast", "removed").child("action");

    assert_eq!(request(state.on_event(&ghost, Edit::Press)), None);
    assert_eq!(
        request(state.on_event(&dialog_id().child("footer").child("save"), Edit::Press)),
        None,
        "the editor is not open"
    );
    assert!(asked.borrow().is_empty());
}

#[test]
fn a_pick_by_click_is_a_request_the_window_serves_and_fills_the_application() {
    let picker = Rc::new(Picker::default());
    let (mut state, _) = Session {
        picker: Some(Rc::clone(&picker)),
        ..Session::default()
    }
    .page();
    new_rule(&mut state);
    let note = page().keyed("toast", "pick");
    assert!(missing(state.tree(), &note));

    let request = press(
        &mut state,
        &dialog_id().child("when").child("app").child("pick"),
    );
    assert_eq!(request, Some(RulesRequest::PickWindow));
    state.begin_pick(Box::new(|_| {}));
    assert_eq!(
        node(state.tree(), &note).text,
        Some(TextRef::new(tessera_i18n::ids::UI_CLICK_PICK_WAITING))
    );

    state.pick_ended(ClickPickOutcome::Picked(Box::new(firefox())));
    assert_eq!(
        dialog_node(
            &state,
            &dialog_id().child("when").child("app").child("entry")
        )
        .state,
        NodeState::Text("Firefox".to_owned())
    );
    assert_eq!(
        node(state.tree(), &note)
            .text
            .as_ref()
            .map(|text| text.id.as_str()),
        Some("ui-click-pick-picked")
    );

    state.pick_ended(ClickPickOutcome::Cancelled);
    assert_eq!(
        node(state.tree(), &note).text,
        Some(TextRef::new(tessera_i18n::ids::UI_CLICK_PICK_CANCELLED))
    );
    state.pick_ended(ClickPickOutcome::Failed("denied".to_owned()));
    assert_eq!(
        node(state.tree(), &note).text,
        Some(
            TextRef::new(tessera_i18n::ids::UI_CLICK_PICK_FAILED)
                .arg("detail", TextArg::Data("denied".to_owned()))
        )
    );
}

#[test]
fn a_pick_that_cannot_start_says_so_and_closing_the_editor_ends_a_running_one() {
    let picker = Rc::new(Picker::default());
    picker.refuse.set(true);
    let (mut state, _) = Session {
        picker: Some(Rc::clone(&picker)),
        ..Session::default()
    }
    .page();
    new_rule(&mut state);
    let note = page().keyed("toast", "pick");

    state.begin_pick(Box::new(|_| {}));
    assert_eq!(
        node(state.tree(), &note).text,
        Some(TextRef::new(
            tessera_i18n::ids::UI_WINDOW_PICKER_UNSUPPORTED
        ))
    );

    picker.refuse.set(false);
    state.begin_pick(Box::new(|_| {}));
    press(&mut state, &dialog_id().child("close"));
    assert!(picker.cancelled.get(), "the pick ends with the editor");
    state.pick_ended(ClickPickOutcome::Cancelled);
    assert!(state.dialog().is_none(), "a late end finds no editor");
}

/// The place, the application and the effect of a rule stand out as in the prototype
/// (`.ord`, `strong`, `.fx`), so no library picks a weight.
#[test]
fn a_rule_row_declares_the_weight_of_its_texts() {
    use tessera_ui::toolkit::layout::Weight;
    let (state, _) = page_state();
    let copy = rows(&state, "areas").remove(0).child("copy");
    let words = copy.child("words");
    for (id, weight) in [
        (copy.child("grip").child("place"), Weight::Semibold),
        (words.child("when").child("app"), Weight::Semibold),
        (words.child("effect"), Weight::Medium),
    ] {
        assert_eq!(node(state.tree(), &id).layout.weight, weight, "{id}");
    }
}

/// A hand-written rule keeps its pattern: the row names it and says it was written, and the
/// editor is offered for its effect without changing the written pattern.
#[test]
fn a_hand_written_rule_names_its_pattern_and_has_a_pencil() {
    let mut model = model();
    model.floating.applications = vec![FloatingBundle {
        bundle_id: "org.gnome.Calculator".to_owned(),
        window_titles: vec!["^Doc.*s$".to_owned()],
        enabled: true,
        open_in_main: false,
        sticky: false,
        open_fullscreen: false,
        float_placement: None,
    }];
    let (state, _) = Session::default().page_over(model);
    let row = rows(&state, "exceptions").remove(0);
    let tree = state.tree();

    let words = row.child("copy").child("words");
    assert!(
        node(tree, &words)
            .children
            .iter()
            .any(|child| child.id == words.child("tag")),
        "the row says the rule was written by hand"
    );
    assert!(
        card(&state, &row).contains("doc"),
        "the row names the pattern: {}",
        card(&state, &row)
    );
    assert!(
        !missing(tree, &rules::control_id(&row, "edit")),
        "the pencil opens the editor, which keeps the written pattern"
    );
}

/// The editor of a rule written by hand shows the expression and offers only the effect: a
/// change of the effect saves the rule back with the same expression.
#[test]
fn changing_only_the_effect_of_a_rule_written_by_hand_keeps_its_expression() {
    let mut model = model();
    model.floating.applications = vec![FloatingBundle {
        bundle_id: "org.gnome.Calculator".to_owned(),
        window_titles: vec!["^Doc.*s$".to_owned()],
        enabled: true,
        open_in_main: false,
        sticky: false,
        open_fullscreen: false,
        float_placement: None,
    }];
    let (mut state, asked) = Session::default().page_over(model);
    let row = rows(&state, "exceptions").remove(0);

    press(&mut state, &rules::control_id(&row, "edit"));
    let dialog = state.dialog().expect("the editor is open");
    assert!(
        missing(dialog, &dialog_id().child("when").child("match")),
        "no way to match is offered for an expression"
    );
    assert!(
        !missing(
            dialog,
            &dialog_id().child("when").child("regex").child("note")
        ),
        "the editor says the expression is kept"
    );
    state.on_event(
        &dialog_id().child("then").child("area").child("switch"),
        Edit::Toggle(true),
    );
    press(&mut state, &save_id());

    assert_eq!(
        *asked.borrow(),
        [PreferencesChange::ReplaceRule {
            source: RuleSource::Floating { index: 0 },
            title_position: 0,
            app: "org.gnome.Calculator".to_owned(),
            condition: RuleCondition::Regex("^Doc.*s$".to_owned()),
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

#[test]
fn the_draft_of_a_new_rule_survives_a_read_of_the_session() {
    let (mut state, _) = page_state();
    new_rule(&mut state);
    type_app(&mut state, "org.mozilla.fir");

    state.session_changed();

    assert_eq!(
        dialog_node(
            &state,
            &dialog_id().child("when").child("app").child("entry")
        )
        .state,
        NodeState::Text("org.mozilla.fir".to_owned()),
        "a page switch or a refresh keeps what the reader typed"
    );
}

#[test]
fn a_typed_limit_that_is_not_a_number_stays_as_the_draft_and_asks_nothing() {
    let (mut state, asked) = Session::default().page_over(model_floating_small_windows(true));
    let (_, threshold) = small_windows();

    state.on_event(&threshold, Edit::Text("4x".to_owned()));

    assert_eq!(limit_draft(&state, &threshold).as_deref(), Some("4x"));
    assert!(asked.borrow().is_empty());
    state.session_changed();
    assert_eq!(
        limit_draft(&state, &threshold).as_deref(),
        Some("4x"),
        "a read of the session keeps what the reader typed"
    );

    state.on_event(&threshold, Edit::Text(" 640 ".to_owned()));
    assert_eq!(*asked.borrow(), [small_windows_rule(Some(640))]);
    assert_eq!(
        limit_draft(&state, &threshold),
        None,
        "a number ends the draft"
    );
}

#[test]
fn escape_drops_the_draft_of_the_limit_and_names_the_field_to_show_the_value_again() {
    let (mut state, asked) = Session::default().page_over(model_floating_small_windows(true));
    let (_, threshold) = small_windows();
    state.on_event(&threshold, Edit::Text("4x".to_owned()));

    assert_eq!(
        state.on_escape(),
        tessera_ui::preferences::pages::state::Escape::Refresh(threshold.clone())
    );

    assert_eq!(
        limit_draft(&state, &threshold),
        None,
        "the box shows the value again"
    );
    assert!(asked.borrow().is_empty());
    assert_eq!(
        state.on_escape(),
        tessera_ui::preferences::pages::state::Escape::Pass,
        "nothing is left to drop"
    );
}

/// What the box of the limit shows in place of its value, as the tree tells the peer.
fn limit_draft(state: &RulesPageState, threshold: &NodeId) -> Option<String> {
    match &node(state.tree(), threshold).state {
        NodeState::Number(number) => number.draft.clone(),
        other => panic!("the limit is a number: {other:?}"),
    }
}

#[test]
fn the_small_window_controls_are_the_ids_the_page_builds() {
    let (state, _) = Session::default().page_over(model_floating_small_windows(false));
    let (switch, threshold) = small_windows();
    assert_eq!(node(state.tree(), &switch).kind, NodeKind::Switch);
    assert_eq!(node(state.tree(), &threshold).kind, NodeKind::Number);
}
