// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

#[test]
fn add_rule_lists_the_rule_and_asks_the_session_to_save_it() {
    let (rules, sent) = accepting_rules();

    let added = rules.add_rule("org.mozilla.firefox", RuleCondition::App, RuleEffect::Float);

    assert_eq!(added, Ok(()));
    let rows = rules.rows();
    assert_eq!(rows.len(), 1, "the rule is listed: {rows:?}");
    assert_eq!(rows[0].app, "org.mozilla.firefox");
    assert_eq!(rows[0].condition, RuleCondition::App);
    assert_eq!(rows[0].effect, RuleEffect::Float);
    assert_eq!(
        *sent.borrow(),
        [PreferencesChange::AddRule {
            app: "org.mozilla.firefox".to_owned(),
            condition: RuleCondition::App,
            effect: RuleEffect::Float,
            open_in_main: false,
            sticky: false,
            open_fullscreen: false,
            float_placement: None,
        }],
        "the session is asked to save exactly this rule"
    );
}

#[test]
fn add_rule_refused_by_the_session_stays_out_of_the_model_and_keeps_the_reason() {
    let localizer = Rc::new(Localizer::with_locale("en"));
    let model = PreferencesModel::new(&localizer);
    let on_change = |_: PreferencesChange| {
        Err::<(), _>(ChangeFailure::Rejected(
            "no room for another rule".to_owned(),
        ))
    };
    let rules = RulesRig::new(
        RulesState::new(model, localizer, Rc::new(|| OpenWindows::Unsupported), None),
        on_change,
    );

    let added = rules.add_rule("org.mozilla.firefox", RuleCondition::App, RuleEffect::Float);

    assert_eq!(
        added,
        Err(ChangeFailure::Rejected(
            "no room for another rule".to_owned()
        ))
    );
    assert!(rules.rows().is_empty(), "a refused rule is not listed");
    assert_eq!(
        rules.last_error().as_deref(),
        Some("no room for another rule"),
        "the page can tell the reader why"
    );
}

#[test]
fn add_rule_without_an_application_adds_nothing_and_says_why() {
    let localizer = Rc::new(Localizer::with_locale("en"));
    let why = localizer.text("error-ui-rule-empty");
    assert_ne!(why, "error-ui-rule-empty", "the catalog words the reason");
    let model = PreferencesModel::new(&localizer);
    let (rules, sent, _) = recording_rules_over(model, localizer, no_windows(), None);

    let added = rules.add_rule("   ", RuleCondition::App, RuleEffect::Float);

    assert_eq!(
        added,
        Err(ChangeFailure::Rejected(why.clone())),
        "a blank application is not a rule"
    );
    assert!(sent.borrow().is_empty(), "nothing goes to the session");
    assert!(rules.rows().is_empty(), "nothing reaches the model");
    assert_eq!(rules.last_error().as_deref(), Some(why.as_str()));

    assert_eq!(
        rules.add_rule("org.x", RuleCondition::App, RuleEffect::Float),
        Ok(())
    );
    assert_eq!(rules.last_error(), None, "a saved rule clears the reason");
}

#[test]
fn rules_state_names_badges_and_rule_fields_for_a_provider_that_keeps_no_model() {
    let localizer = Rc::new(Localizer::with_locale("en"));
    let mut model = PreferencesModel::new(&localizer);
    model.floating.applications = vec![bundle("org.a", &[], true), bundle("org.b", &[], true)];
    let (rules, _, _) = recording_rules_over(model, Rc::clone(&localizer), no_windows(), None);

    let row = rules.rows().remove(0);
    assert_eq!(
        rules.card_badges(&row),
        vec![localizer.text("ui-rules-badge-float")]
    );
    let fields = rules.rule_fields((true, 300));
    assert_eq!(fields.float_rules, "org.a, org.b");
    assert_eq!(fields.small_window_threshold, Some(300));
    assert_eq!(rules.rule_fields((false, 300)).small_window_threshold, None);
}

#[test]
fn unavailable_controls_show_the_reason_provided_by_the_session() {
    let localizer = Rc::new(Localizer::with_locale("en"));
    let mut model = PreferencesModel::new(&localizer);
    let group = DiagnosticsState::new(model.clone(), Rc::clone(&localizer)).hidden_controls_group();
    assert!(group.rows.is_empty());
    model
        .general
        .unavailable
        .insert("workspaces.assignments".into(), "No areas".into());
    let group = DiagnosticsState::new(model, localizer).hidden_controls_group();
    assert_eq!(group.rows.len(), 1);
    assert_eq!(group.rows[0].reason, "No areas");
}

#[test]
fn after_set_blacklist_the_verdict_and_the_sentences_use_the_new_default() {
    let (rules, localizer) = verdict_rules(|model| {
        model.floating.is_blacklist = true;
        model.floating.applications = vec![bundle("org.mozilla.firefox", &[], true)];
    });
    let row = rules.exception_rows().remove(0);
    assert!(rules.verdict(&firefox(), false).floats);
    assert_eq!(
        rules.effect_label(RuleEffect::Float),
        localizer.text("ui-rules-effect-float")
    );

    rules.show(&PreferencesChange::SetFloatingIsBlacklist(false));

    assert!(!rules.verdict(&firefox(), false).floats);
    assert_eq!(
        rules.effect_label(RuleEffect::Float),
        localizer.text("ui-rules-effect-tile")
    );
    assert!(
        rules
            .row_sentence(&row)
            .ends_with(&localizer.text("ui-rules-effect-tile"))
    );
}

#[test]
fn the_verdict_names_the_exception_that_floats_a_window() {
    let (rules, _) = verdict_rules(|model| {
        model.floating.is_blacklist = true;
        model.floating.applications = vec![bundle("org.mozilla.firefox", &[], true)];
    });
    assert_eq!(
        rules.verdict(&firefox(), false),
        RuleVerdict {
            floats: true,
            cause: FloatCause::Rule(0),
            destination: None,
        }
    );
}

#[test]
fn the_first_area_rule_wins() {
    let (rules, _) = verdict_rules(|model| {
        model.workspace_assignment_rows = vec![
            assignment("org.mozilla.firefox", &[], 2, true),
            assignment("org.mozilla.firefox", &[], 0, true),
        ];
    });
    assert_eq!(
        rules.verdict(&firefox(), false).destination,
        Some((
            tessera_core::rules::RuleDestination::named(tessera_core::model::WorkspaceId::new(2),),
            0,
        ))
    );
}

#[test]
fn an_unlisted_small_window_floats_by_size() {
    let (rules, _) = verdict_rules(|model| {
        model.floating.is_blacklist = true;
        model.floating.float_small_windows = true;
    });
    let small = rules.verdict(&firefox(), true);
    assert!(small.floats);
    assert_eq!(small.cause, FloatCause::SmallWindow);
    let large = rules.verdict(&firefox(), false);
    assert!(!large.floats);
    assert_eq!(large.cause, FloatCause::Default);
}

#[test]
fn in_whitelist_mode_an_exception_tiles() {
    let (rules, localizer) = verdict_rules(|model| {
        model.floating.is_blacklist = false;
        model.floating.applications = vec![bundle("org.mozilla.firefox", &[], true)];
    });
    assert!(!rules.verdict(&firefox(), false).floats);
    assert_eq!(
        rule_effect_label(&localizer, RuleEffect::Float, false, |_| String::new()),
        localizer.text("ui-rules-effect-tile")
    );
    assert_eq!(
        rules.effect_label(RuleEffect::Float),
        localizer.text("ui-rules-effect-tile")
    );
}

#[test]
fn without_areas_the_verdict_has_one_line() {
    let (rules, _) = verdict_rules(|model| {
        model.general.workspace_assignments_unsupported = Some("x".into());
    });
    assert_eq!(rules.verdict_lines(&firefox(), false).len(), 1);
    let (rules, _) = verdict_rules(|_| {});
    assert_eq!(rules.verdict_lines(&firefox(), false).len(), 2);
}

#[test]
fn the_verdict_lines_name_the_cause_and_the_area_rule() {
    let (rules, _) = verdict_rules(|model| {
        model.floating.is_blacklist = true;
        model.floating.applications = vec![bundle("org.mozilla.firefox", &[], true)];
        model.workspace_assignment_rows = vec![assignment("org.mozilla.firefox", &[], 1, true)];
    });
    let lines = rules.verdict_lines(&firefox(), false);
    let parts = rules.verdict_parts(&firefox());
    assert!(lines[0].starts_with(&parts[0].what), "{}", lines[0]);
    assert!(lines[0].contains("org.mozilla.firefox"), "{}", lines[0]);
    assert!(lines[1].contains(&parts[1].why), "{}", lines[1]);
}

#[test]
fn the_two_lists_split_the_rules_by_source() {
    let (rules, _) = verdict_rules(|model| {
        model.floating.applications = vec![bundle("org.a", &[], true)];
        model.workspace_assignment_rows = vec![assignment("org.b", &[], 1, true)];
    });
    assert_eq!(rules.area_rows().len(), 1);
    assert_eq!(rules.area_rows()[0].app, "org.b");
    assert_eq!(rules.exception_rows().len(), 1);
    assert_eq!(rules.exception_rows()[0].app, "org.a");
}

#[test]
fn an_area_rule_moves_one_place_and_the_ends_do_not_move() {
    let localizer = Rc::new(Localizer::with_locale("en"));
    let mut model = PreferencesModel::new(&localizer);
    model.floating.applications = vec![bundle("org.x", &[], true)];
    model.workspace_assignment_rows = vec![
        assignment("a", &[], 0, true),
        assignment("b", &[], 1, true),
        assignment("c", &[], 2, true),
    ];
    let (rules, sent, refusal) = recording_rules_over(model, localizer, no_windows(), None);
    let order = |rules: &RulesState| -> Vec<String> {
        rules.area_rows().into_iter().map(|row| row.app).collect()
    };

    assert!(!rules.can_move_area_rule(0, true));
    assert!(rules.can_move_area_rule(0, false));
    assert!(!rules.can_move_area_rule(2, false));
    assert_eq!(rules.area_index(&rules.exception_rows()[0]), None);

    assert_eq!(rules.move_area_rule(0, true), Ok(()));
    assert!(
        sent.borrow().is_empty(),
        "the first rule cannot go earlier: nothing is sent"
    );

    assert_eq!(rules.move_area_rule(0, false), Ok(()));
    assert_eq!(
        *sent.borrow(),
        [PreferencesChange::MoveWorkspaceAssignment { index: 0, to: 1 }]
    );
    assert_eq!(order(&rules), ["b", "a", "c"]);

    *refusal.borrow_mut() = Some("read-only".into());
    assert!(rules.move_area_rule(0, false).is_err());
    assert_eq!(
        order(&rules),
        ["b", "a", "c"],
        "a refused move leaves the order"
    );
}
