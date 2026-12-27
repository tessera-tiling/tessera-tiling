// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use crate::preferences::WorkspaceAssignmentRow;
use tessera_core::model::ApplicationIdentity;

fn window(app: &str, title: Option<&str>) -> OpenWindowRow {
    OpenWindowRow {
        app: app.to_owned(),
        app_name: Some(app.to_owned()),
        instance: String::new(),
        title: title.map(str::to_owned),
        size: None,
        placement: None,
        workspace: None,
        identity: ApplicationIdentity::new().with_wm_class(app.to_owned()),
    }
}

fn form(app: &str) -> RuleForm {
    RuleForm {
        app: app.to_owned(),
        floats: true,
        ..RuleForm::default()
    }
}

#[test]
fn a_form_saves_only_when_it_names_an_application_an_effect_and_a_needed_title() {
    assert!(!RuleForm::default().can_save());
    assert!(form("Notes").can_save());
    assert!(
        !RuleForm {
            floats: false,
            ..form("Notes")
        }
        .can_save()
    );
    let by_title = RuleForm {
        match_by: RuleMatch::TitleContains,
        ..form("Notes")
    };
    assert!(!by_title.can_save(), "a title match needs its title");
    assert!(
        RuleForm {
            title: "inbox".into(),
            ..by_title
        }
        .can_save()
    );
    assert_eq!(RuleForm::default().save_change(RuleTarget::New), None);
}

#[test]
fn the_effect_keeps_the_area_the_reader_chose() {
    let with = |floats, area| {
        RuleForm {
            floats,
            area,
            ..RuleForm::default()
        }
        .effect()
    };
    assert_eq!(with(true, None), Some(RuleEffect::Float));
    assert_eq!(
        with(false, Some(2)),
        Some(RuleEffect::Workspace(
            tessera_core::rules::RuleDestination::named(tessera_core::model::WorkspaceId::new(2))
        ))
    );
    assert_eq!(
        with(true, Some(2)),
        Some(RuleEffect::Both(
            tessera_core::rules::RuleDestination::named(tessera_core::model::WorkspaceId::new(2))
        ))
    );
    assert_eq!(with(false, None), None);
}

#[test]
fn a_rule_comes_back_as_the_same_form_it_was_made_from() {
    for (match_by, title, floats, area) in [
        (RuleMatch::App, "", true, None),
        (RuleMatch::TitleContains, "inbox", false, Some(1)),
        (RuleMatch::TitleExact, "Inbox", true, Some(0)),
    ] {
        let made = RuleForm {
            app: "Mail".into(),
            match_by,
            title: title.into(),
            area,
            floats,
            kept_pattern: None,
            apply_existing: false,
            ..RuleForm::default()
        };
        let row = RuleRow {
            app: made.app.clone(),
            condition: made.condition(),
            effect: made.effect().expect("an effect"),
            source: RuleSource::Floating { index: 0 },
            monitor_choices: Vec::new(),
            enabled: true,
            open_in_main: false,
            sticky: false,
            open_fullscreen: false,
            float_placement: None,
        };
        assert_eq!(RuleForm::from_rule(&row), made);
    }
}

#[test]
fn saving_an_edit_keeps_the_condition_the_reader_left_alone() {
    for condition in [
        RuleCondition::App,
        RuleCondition::TitleContains("inbox".into()),
        RuleCondition::TitleExact("Inbox".into()),
        RuleCondition::Regex("^Doc(ument)?s? [0-9]+$".into()),
    ] {
        let row = RuleRow {
            app: "Mail".into(),
            condition: condition.clone(),
            effect: RuleEffect::Float,
            source: RuleSource::Floating { index: 0 },
            monitor_choices: Vec::new(),
            enabled: true,
            open_in_main: false,
            sticky: false,
            open_fullscreen: false,
            float_placement: None,
        };
        let target = RuleTarget::Edit {
            source: row.source,
            title_position: 0,
        };
        let untouched = RuleForm::from_rule(&row);
        let effect_only = RuleForm {
            floats: false,
            area: Some(2),
            ..untouched.clone()
        };
        for (form, effect) in [
            (untouched, RuleEffect::Float),
            (
                effect_only,
                RuleEffect::Workspace(tessera_core::rules::RuleDestination::named(
                    tessera_core::model::WorkspaceId::new(2),
                )),
            ),
        ] {
            assert_eq!(
                form.save_change(target),
                Some(PreferencesChange::ReplaceRule {
                    source: row.source,
                    title_position: 0,
                    app: "Mail".into(),
                    condition: condition.clone(),
                    effect,
                    open_in_main: false,
                    sticky: false,
                    open_fullscreen: false,
                    float_placement: None,
                })
            );
        }
    }
}

#[test]
fn saving_a_new_rule_adds_it_and_saving_an_edit_replaces_it() {
    let rule = form(" Mail ");
    assert_eq!(
        rule.save_change(RuleTarget::New),
        Some(PreferencesChange::AddRule {
            app: "Mail".into(),
            condition: RuleCondition::App,
            effect: RuleEffect::Float,
            open_in_main: false,
            sticky: false,
            open_fullscreen: false,
            float_placement: None,
        })
    );
    let target = RuleTarget::Edit {
        source: RuleSource::Assignment { index: 3 },
        title_position: 1,
    };
    assert!(matches!(
        rule.save_change(target),
        Some(PreferencesChange::ReplaceRule {
            title_position: 1,
            ..
        })
    ));
    assert!(matches!(
        rule.apply_change(),
        Some(PreferencesChange::ApplyRuleToOpenWindows { .. })
    ));
}

#[test]
fn the_preview_lists_the_open_windows_the_rule_reaches() {
    let windows = [
        window("Mail", Some("Inbox")),
        window("Mail", None),
        window("Notes", Some("Inbox")),
    ];
    let whole = form(&class_field_text("Mail"));
    assert_eq!(
        whole.matching_titles(&windows, "(none)"),
        ["Inbox", "(none)"]
    );
    let titled = RuleForm {
        match_by: RuleMatch::TitleContains,
        title: "nbo".into(),
        ..whole
    };
    assert_eq!(titled.matching_titles(&windows, "(none)"), ["Inbox"]);
    assert!(
        RuleForm::default()
            .matching_titles(&windows, "(none)")
            .is_empty()
    );
}

#[test]
fn the_preview_does_not_match_an_instance_the_daemon_does_not_match() {
    let mut row = window("Mail", Some("Inbox"));
    row.instance = "Mail".into();
    row.identity = ApplicationIdentity::new();
    assert!(
        matching_titles(
            &class_field_text("Mail"),
            &RuleCondition::App,
            &[row],
            "(none)",
        )
        .is_empty()
    );
}

#[test]
fn a_card_says_which_windows_and_what_the_rule_does() {
    let localizer = Localizer::with_locale("en");
    let model = PreferencesModel::new(&localizer);
    let rule = RuleRow {
        app: "Mail".into(),
        condition: RuleCondition::TitleContains("inbox".into()),
        effect: RuleEffect::Both(tessera_core::rules::RuleDestination::named(
            tessera_core::model::WorkspaceId::new(1),
        )),
        source: RuleSource::Floating { index: 0 },
        monitor_choices: Vec::new(),
        enabled: true,
        open_in_main: false,
        sticky: false,
        open_fullscreen: false,
        float_placement: None,
    };
    assert_eq!(
        card_detail(&localizer, &rule),
        "Mail \u{b7} title contains \u{201c}inbox\u{201d}"
    );
    assert_eq!(card_badges(&localizer, &model, &rule).len(), 2);
    let all = RuleRow {
        condition: RuleCondition::App,
        effect: RuleEffect::Float,
        ..rule
    };
    assert_eq!(card_detail(&localizer, &all), "All windows of Mail");
    assert_eq!(card_badges(&localizer, &model, &all), ["Float"]);
}

#[test]
fn a_picked_window_names_its_class_and_title() {
    let form = RuleForm::from_window(&window("Mail", Some("Inbox")));
    assert_eq!(form.app, class_field_text("Mail"));
    assert_eq!(form.title, "Inbox");
    assert_eq!(form.match_by, RuleMatch::App);
}

fn model_with_rules() -> PreferencesModel {
    let mut model = PreferencesModel::new(&tessera_i18n::Localizer::with_locale("en"));
    model.workspace_assignment_rows = vec![
        WorkspaceAssignmentRow {
            id: "Chat".into(),
            window_titles: vec!["a".into(), "b".into()],
            destination: tessera_core::rules::RuleDestination::named(
                tessera_core::model::WorkspaceId::new(1),
            ),
            enabled: true,
        },
        WorkspaceAssignmentRow {
            id: "Mail".into(),
            window_titles: Vec::new(),
            destination: tessera_core::rules::RuleDestination::named(
                tessera_core::model::WorkspaceId::new(0),
            ),
            enabled: true,
        },
    ];
    model
}

#[test]
fn removing_one_title_of_many_keeps_the_rule_and_undoes_to_the_old_titles() {
    let model = model_with_rules();
    let (change, undo) = removal(&model, 0).expect("a first row");
    let PreferencesChange::SetWorkspaceAssignments(rows) = change else {
        panic!("a title removal sets the rows");
    };
    assert_eq!(rows[0].window_titles.len(), 1);
    assert_eq!(
        undo,
        RuleUndo::Titles(
            RuleSource::Assignment { index: 0 },
            vec!["a".into(), "b".into()]
        )
    );
    let PreferencesChange::SetWorkspaceAssignments(back) = undo.restore(&model) else {
        panic!("the undo sets the rows");
    };
    assert_eq!(back[0].window_titles, ["a", "b"]);
}

#[test]
fn removing_a_rule_of_one_row_removes_it_whole_and_undoes_it_in_place() {
    let model = model_with_rules();
    let (change, undo) = removal(&model, 2).expect("the last row");
    assert_eq!(
        change,
        PreferencesChange::RemoveWorkspaceAssignment { index: 1 }
    );
    assert_eq!(
        undo.restore(&model),
        PreferencesChange::RestoreWorkspaceAssignment {
            index: 1,
            row: model.workspace_assignment_rows[1].clone(),
        }
    );
    assert!(removal(&model, 9).is_none());
}

#[test]
fn apply_existing_is_off_everywhere_and_not_part_of_the_saved_rule() {
    assert!(!RuleForm::default().apply_existing);
    let row = RuleRow {
        app: "Mail".into(),
        condition: RuleCondition::App,
        effect: RuleEffect::Float,
        source: RuleSource::Floating { index: 0 },
        monitor_choices: Vec::new(),
        enabled: true,
        open_in_main: false,
        sticky: false,
        open_fullscreen: false,
        float_placement: None,
    };
    assert!(!RuleForm::from_rule(&row).apply_existing);
    assert!(!RuleForm::from_window(&window("Mail", None)).apply_existing);

    let form = form("Mail");
    let on = RuleForm {
        apply_existing: true,
        ..form.clone()
    };
    assert_eq!(
        on.save_change(RuleTarget::New),
        form.save_change(RuleTarget::New)
    );
}

#[test]
fn extended_rule_fields_round_trip_through_rule_form() {
    let placement = tessera_core::rules::FloatPlacement {
        x_percent: 10,
        y_percent: 15,
        width_percent: 60,
        height_percent: 70,
    };
    let row = RuleRow {
        app: "Notes".into(),
        condition: RuleCondition::App,
        effect: RuleEffect::Float,
        source: RuleSource::Floating { index: 0 },
        monitor_choices: Vec::new(),
        enabled: true,
        open_in_main: true,
        sticky: true,
        open_fullscreen: true,
        float_placement: Some(placement),
    };
    let form = RuleForm::from_rule(&row);
    assert!(form.open_in_main);
    assert!(form.sticky);
    assert!(form.open_fullscreen);
    assert_eq!(form.float_placement, Some(placement));
    assert_eq!(
        form.save_change(RuleTarget::New),
        Some(PreferencesChange::AddRule {
            app: "Notes".into(),
            condition: RuleCondition::App,
            effect: RuleEffect::Float,
            open_in_main: true,
            sticky: true,
            open_fullscreen: true,
            float_placement: Some(placement),
        })
    );
}
