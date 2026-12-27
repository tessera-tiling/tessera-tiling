// SPDX-License-Identifier: GPL-3.0-or-later
//! The list of rules the page shows and the edits it takes: a rule with no title applies
//! to the whole application, a title keeps the text it came from, and the switch of a
//! rule says whether it applies.

use tessera_core::rules::{exact_title_pattern, literal_title_pattern};
use tessera_i18n::Localizer;
use tessera_ui::SectionId;
use tessera_ui::preferences::edit::{ControlId, Edit, change_for};
use tessera_ui::preferences::rule_form::{RuleEditorTexts, RuleForm};
use tessera_ui::preferences::{
    PreferencesChange, PreferencesModel, RuleCondition, RuleEffect, RuleRow, RuleSource,
    RulesPaneModel,
};
use tessera_ui::view_model::{PreferencesDraft, UiModel};

use crate::rules_state::rules::{
    assignment, bundle, floating, model_of, model_with_disabled_rules, rules_over, window,
};

#[test]
fn a_rule_without_titles_applies_to_the_whole_application() {
    let rules = RulesPaneModel::from_parts(
        &floating(vec![bundle("firefox", &[], true)]),
        &[assignment("slack", &[], 2, true)],
        &[],
    );

    assert_eq!(
        rules.rows,
        vec![
            RuleRow {
                enabled: true,
                app: "firefox".to_owned(),
                condition: RuleCondition::App,
                effect: RuleEffect::Float,
                source: RuleSource::Floating { index: 0 },
                monitor_choices: Vec::new(),
                open_in_main: false,
                sticky: false,
                open_fullscreen: false,
                float_placement: None,
            },
            RuleRow {
                enabled: true,
                app: "slack".to_owned(),
                condition: RuleCondition::App,
                effect: RuleEffect::Workspace(tessera_core::rules::RuleDestination::named(
                    tessera_core::model::WorkspaceId::new(2)
                )),
                source: RuleSource::Assignment { index: 0 },
                monitor_choices: Vec::new(),
                open_in_main: false,
                sticky: false,
                open_fullscreen: false,
                float_placement: None,
            },
        ]
    );
}

#[test]
fn a_title_the_editor_wrote_is_shown_as_the_text_it_came_from() {
    let contains = literal_title_pattern("Inbox (3)");
    let exact = exact_title_pattern("Notes, today");
    let rules = RulesPaneModel::from_parts(
        &floating(vec![bundle("mail", std::slice::from_ref(&contains), true)]),
        &[assignment("editor", std::slice::from_ref(&exact), 1, true)],
        &[],
    );

    assert_eq!(
        rules
            .rows
            .iter()
            .map(|row| row.condition.clone())
            .collect::<Vec<_>>(),
        vec![
            RuleCondition::TitleContains("Inbox (3)".to_owned()),
            RuleCondition::TitleExact("Notes, today".to_owned()),
        ]
    );
}

#[test]
fn a_hand_written_pattern_is_kept_as_a_regex() {
    let rules = RulesPaneModel::from_parts(
        &floating(vec![bundle("mail", &["^Inbox.*$".to_owned()], true)]),
        &[],
        &[],
    );

    assert_eq!(
        rules.rows[0].condition,
        RuleCondition::Regex("^Inbox.*$".to_owned())
    );
}

#[test]
fn every_title_of_a_rule_is_a_row_of_the_same_source() {
    let titles = [literal_title_pattern("A"), literal_title_pattern("B")];
    let rules = RulesPaneModel::from_parts(
        &floating(vec![bundle("one", &[], true), bundle("two", &titles, true)]),
        &[],
        &[],
    );

    assert_eq!(rules.rows.len(), 3);
    assert_eq!(rules.rows[1].source, RuleSource::Floating { index: 1 });
    assert_eq!(rules.rows[2].source, RuleSource::Floating { index: 1 });
    assert_eq!(
        rules.rows[2].condition,
        RuleCondition::TitleContains("B".to_owned())
    );
}

#[test]
fn the_model_reads_its_rules_from_the_two_lists_it_holds() {
    let localizer = Localizer::with_locale("en");
    let mut model = PreferencesModel::new(&localizer);
    assert!(model.rules().rows.is_empty());

    model.floating.add_application("firefox");
    model.workspace_assignment_rows = vec![assignment("slack", &[], 3, true)];

    let rules = model.rules();
    assert_eq!(rules.rows.len(), 2);
    assert_eq!(rules.rows[0].app, "firefox");
    assert_eq!(
        rules.rows[1].effect,
        RuleEffect::Workspace(tessera_core::rules::RuleDestination::named(
            tessera_core::model::WorkspaceId::new(3)
        ))
    );
}

#[test]
fn replacing_one_title_of_a_rule_keeps_the_others_in_place() {
    let localizer = Localizer::with_locale("en");
    let mut model = PreferencesModel::new(&localizer);
    model.floating.applications = vec![bundle(
        "mail",
        &[
            literal_title_pattern("Inbox"),
            literal_title_pattern("Sent"),
        ],
        true,
    )];

    model.replace_rule(
        RuleSource::Floating { index: 0 },
        1,
        "mail",
        &RuleCondition::TitleContains("Drafts".to_owned()),
        RuleEffect::Float,
        Default::default(),
    );

    assert_eq!(
        model.floating.applications,
        [bundle(
            "mail",
            &[
                literal_title_pattern("Inbox"),
                literal_title_pattern("Drafts")
            ],
            true
        )]
    );
}

#[test]
fn replacing_the_app_of_a_sole_row_saves_it_in_place() {
    let localizer = Localizer::with_locale("en");
    let mut model = PreferencesModel::new(&localizer);
    model.floating.applications = vec![bundle("mail", &[literal_title_pattern("Inbox")], true)];

    model.replace_rule(
        RuleSource::Floating { index: 0 },
        0,
        "chat",
        &RuleCondition::TitleContains("Inbox".to_owned()),
        RuleEffect::Float,
        Default::default(),
    );

    assert_eq!(
        model.floating.applications,
        [bundle("chat", &[literal_title_pattern("Inbox")], true)]
    );
}

#[test]
fn replacing_a_row_with_the_other_effect_moves_only_that_row() {
    let localizer = Localizer::with_locale("en");
    let mut model = PreferencesModel::new(&localizer);
    model.floating.applications = vec![bundle(
        "mail",
        &[
            literal_title_pattern("Inbox"),
            literal_title_pattern("Sent"),
        ],
        true,
    )];

    model.replace_rule(
        RuleSource::Floating { index: 0 },
        0,
        "mail",
        &RuleCondition::TitleExact("Inbox".to_owned()),
        RuleEffect::Workspace(tessera_core::rules::RuleDestination::named(
            tessera_core::model::WorkspaceId::new(1),
        )),
        Default::default(),
    );

    assert_eq!(
        model.floating.applications,
        [bundle("mail", &[literal_title_pattern("Sent")], true)],
        "the other title stays a floating rule"
    );
    assert_eq!(
        model.workspace_assignment_rows,
        [assignment("mail", &[exact_title_pattern("Inbox")], 1, true)],
        "the edited row joins the assignments"
    );
}

#[test]
fn the_row_of_a_rule_shows_its_parts() {
    let (rules, localizer) = rules_over(
        model_of(&[
            ("firefox", &[]),
            ("mail", &["inbox"]),
            ("editor", &["^Invoice.*"]),
        ]),
        Vec::new(),
    );
    let rows = rules.rows();

    let row_condition = |condition: String| {
        localizer.text_with_pairs("ui-rules-row-condition", &[("condition", condition)])
    };
    let by_app = rules.row_parts(&rows[0]);
    assert_eq!(by_app.app, rules.app_display_name(&rows[0].app));
    assert_eq!(
        by_app.condition,
        row_condition(localizer.text("ui-rules-condition-app"))
    );
    assert_eq!(by_app.regex_tag, None);
    assert_eq!(by_app.effect, localizer.text("ui-rules-effect-float"));

    let by_title = rules.row_parts(&rows[1]);
    assert_eq!(
        by_title.condition,
        row_condition(localizer.text_with_pairs(
            "ui-rules-condition-title-contains",
            &[("title", "inbox".to_owned())]
        ))
    );
    assert_eq!(by_title.regex_tag, None);

    let by_regex = rules.row_parts(&rows[2]);
    assert_eq!(
        by_regex.condition,
        row_condition(localizer.text_with_pairs(
            "ui-rules-condition-regex",
            &[("pattern", "^Invoice.*".to_owned())]
        ))
    );
    assert_eq!(
        by_regex.regex_tag.as_deref(),
        Some(localizer.text("ui-rules-regex-tag").as_str()),
        "the row says the condition is a regular expression"
    );
}

#[test]
fn the_editor_says_what_the_application_field_takes() {
    let localizer = Localizer::with_locale("en");
    let texts = RuleEditorTexts::new(&localizer);

    assert_eq!(texts.app_help, localizer.text("ui-rule-editor-app-help"));
    assert_eq!(
        texts.app_placeholder,
        localizer.text("ui-rule-editor-app-placeholder")
    );
}

#[test]
fn a_new_rule_is_born_leaving_the_windows_it_reaches_floating() {
    let form = RuleForm::default();

    assert!(form.floats, "the editor opens with “leave floating” marked");
    assert_eq!(
        form.effect(),
        Some(RuleEffect::Float),
        "a new rule already has an effect"
    );
    assert!(
        !form.can_save(),
        "a rule that names no application still waits for one"
    );

    let mut firefox = window("firefox", Some("Docs"));
    firefox.app_name = Some("Firefox".to_owned());
    let picked = RuleForm::from_window(&firefox);
    assert!(
        picked.floats,
        "a rule that names a window is born floating too"
    );
    assert_eq!(
        picked.app, "firefox",
        "the field of the editor takes the id of the application"
    );
}

/// The "other windows" group lists the small-window switch and its limit before the default
/// mode, and the limit (with its unit) is editable only while the switch is on.
#[test]
fn the_small_window_limit_follows_its_switch_and_comes_before_the_default_mode() {
    for on in [true, false] {
        let mut model = UiModel::for_locale("en");
        model.preferences.floating.float_small_windows = on;
        let controls = PreferencesDraft::from_model(model).section_controls(SectionId::Rules);
        let position = |id: &str| {
            controls
                .iter()
                .position(|control| control.id == id)
                .unwrap_or_else(|| panic!("{id} is on the Rules page"))
        };
        let switch = position(ControlId::RuleSmallWindows.id());
        let limit = position(ControlId::RuleSmallThreshold.id());
        let mode = position(ControlId::RuleBlacklist.id());
        assert_eq!(limit, switch + 1, "the limit follows its switch");
        assert!(limit < mode, "the default mode closes the group");
        assert_eq!(controls[limit].enabled, on, "limit enabled = switch ({on})");
        assert!(
            controls[limit].unit_message.is_some(),
            "the limit names its unit"
        );
    }
}

/// The default mode explains each option under it and says what the choice does to the
/// exceptions; without exceptions there is nothing to say.
#[test]
fn the_default_mode_row_shows_the_hints_and_the_count() {
    use tessera_i18n::FluentArgs;
    use tessera_ui::preferences::edit::ControlId;
    use tessera_ui::preferences::rule_effect_label;

    let localizer = Localizer::with_locale("en");
    let default_row = |exceptions: usize| {
        let mut model = UiModel::for_locale("en");
        model.preferences.floating = floating(
            (0..exceptions)
                .map(|n| bundle(&format!("app.{n}"), &[], true))
                .collect(),
        );
        let is_blacklist = model.preferences.floating.is_blacklist;
        let row = PreferencesDraft::from_model(model)
            .section_controls(SectionId::Rules)
            .into_iter()
            .find(|control| control.id == ControlId::RuleBlacklist.id())
            .expect("the default mode is on the Rules page");
        (row, is_blacklist)
    };

    let (row, is_blacklist) = default_row(2);
    let hints: Vec<_> = row
        .options
        .iter()
        .map(|option| option.description.as_str())
        .collect();
    assert_eq!(
        hints,
        [
            localizer.text("ui-rules-mode-tile-unlisted-hint"),
            localizer.text("ui-rules-mode-float-unlisted-hint"),
        ]
    );
    let mut args = FluentArgs::new();
    args.set("count", 2usize);
    args.set(
        "effect",
        rule_effect_label(&localizer, RuleEffect::Float, is_blacklist, |_| {
            String::new()
        }),
    );
    assert_eq!(
        row.description,
        localizer.text_with("ui-rules-default-flips", &args)
    );

    let (row, _) = default_row(0);
    assert_eq!(row.description, "");
    assert_eq!(row.description_id, None);
}

#[test]
fn rows_carry_the_switch_of_their_rule() {
    let rows = model_with_disabled_rules().rules().rows;
    assert_eq!(
        rows.iter().map(|row| row.enabled).collect::<Vec<_>>(),
        [true, false, false, true],
        "a rule with two titles is two rows that share one switch"
    );
}

#[test]
fn setting_the_switch_reports_one_change_and_nothing_when_unchanged() {
    let mut model = model_with_disabled_rules();
    let source = RuleSource::Floating { index: 1 };
    assert_eq!(
        model.set_rule_enabled(source, true),
        Some(PreferencesChange::SetRuleEnabled {
            source,
            enabled: true
        })
    );
    assert!(model.floating.applications[1].enabled);
    assert_eq!(model.set_rule_enabled(source, true), None);

    let assignment = RuleSource::Assignment { index: 0 };
    assert!(model.set_rule_enabled(assignment, false).is_some());
    assert!(!model.workspace_assignment_rows[0].enabled);
    assert_eq!(
        model.set_rule_enabled(RuleSource::Assignment { index: 9 }, false),
        None
    );
}

#[test]
fn an_edit_that_moves_a_rule_keeps_its_switch() {
    let mut model = model_with_disabled_rules();
    model.replace_rule(
        RuleSource::Floating { index: 1 },
        0,
        "mail",
        &RuleCondition::App,
        RuleEffect::Workspace(tessera_core::rules::RuleDestination::named(
            tessera_core::model::WorkspaceId::new(2),
        )),
        Default::default(),
    );
    let moved = model
        .workspace_assignment_rows
        .iter()
        .find(|row| row.id == "mail")
        .expect("the rule joined the assignments");
    assert!(
        !moved.enabled,
        "a disabled rule stays disabled when it moves"
    );
}

#[test]
fn the_descriptor_page_has_one_switch_per_rule() {
    use tessera_ui::view_model::ControlKind;

    let mut draft = PreferencesDraft::for_locale("en");
    draft.model.preferences = model_with_disabled_rules();
    let controls = draft.section_controls(SectionId::Rules);
    let switches: Vec<_> = controls
        .iter()
        .filter(|control| control.kind == ControlKind::Toggle && control.id.ends_with(".enabled"))
        .map(|control| (control.id.as_str(), control.value.as_str()))
        .collect();
    assert_eq!(
        switches,
        [
            ("rules.assignment-0.enabled", "true"),
            ("rules.floating-0.enabled", "true"),
            ("rules.floating-1.enabled", "false"),
        ]
    );
    let table = controls
        .iter()
        .find(|control| control.id == "rules.list")
        .expect("the rules table");
    let disabled = Localizer::with_locale("en").text("ui-rules-card-disabled");
    assert!(
        table.value.contains(&disabled),
        "the table marks the disabled rule: {}",
        table.value
    );
}

#[test]
fn a_switch_is_named_by_the_state_of_its_rule() {
    let mut draft = PreferencesDraft::for_locale("en");
    draft.model.preferences = model_with_disabled_rules();
    let controls = draft.section_controls(SectionId::Rules);
    let label = |id: &str| {
        controls
            .iter()
            .find(|control| control.id == id)
            .map(|control| control.label.as_str())
    };
    let localizer = Localizer::with_locale("en");
    let active = localizer.text_with_pairs("ui-rules-enabled-for", &[("app", "firefox".into())]);
    let disabled = localizer.text_with_pairs("ui-rules-disabled-for", &[("app", "mail".into())]);
    assert_eq!(label("rules.floating-0.enabled"), Some(active.as_str()));
    assert_eq!(label("rules.floating-1.enabled"), Some(disabled.as_str()));
}

#[test]
fn a_native_toggle_becomes_the_change_and_ids_round_trip() {
    let model = model_with_disabled_rules();
    let localizer = Localizer::with_locale("en");
    let change = change_for(
        "rules.floating-0.enabled",
        Edit::Toggle(false),
        &model,
        &localizer,
    );
    assert_eq!(
        change,
        Some(Ok(PreferencesChange::SetRuleEnabled {
            source: RuleSource::Floating { index: 0 },
            enabled: false,
        }))
    );
    // Setting what the rule already has reports nothing.
    assert_eq!(
        change_for(
            "rules.floating-0.enabled",
            Edit::Toggle(true),
            &model,
            &localizer
        ),
        None
    );
    for source in [
        RuleSource::Floating { index: 3 },
        RuleSource::Assignment { index: 12 },
    ] {
        assert_eq!(
            RuleSource::from_enabled_control_id(&source.enabled_control_id()),
            Some(source)
        );
    }
    assert_eq!(RuleSource::from_enabled_control_id("rules.list"), None);
}

#[test]
fn a_row_reads_as_one_sentence_in_the_words_of_the_catalog() {
    let (rules, localizer) = rules_over(
        model_of(&[("firefox", &[]), ("mail", &["inbox"])]),
        Vec::new(),
    );
    let rows = rules.rows();

    let sentence = |row: &RuleRow| {
        localizer.text_with_pairs(
            "ui-rules-row-sentence",
            &[
                ("app", rules.app_display_name(&row.app)),
                ("condition", rules.condition_label(&row.condition)),
                ("effect", rules.effect_label(row.effect.clone())),
            ],
        )
    };
    assert_eq!(rules.row_sentence(&rows[0]), sentence(&rows[0]));
    assert_eq!(rules.row_sentence(&rows[1]), sentence(&rows[1]));
}

#[test]
fn the_default_names_the_words_of_the_exception_and_its_help() {
    for (blacklist, exception, help) in [
        (
            true,
            "ui-rules-effect-float",
            "ui-rule-editor-effect-float-help",
        ),
        (
            false,
            "ui-rules-effect-tile",
            "ui-rule-editor-effect-tile-help",
        ),
    ] {
        let mut model = model_of(&[]);
        model.floating.is_blacklist = blacklist;
        let (rules, _) = rules_over(model, Vec::new());

        assert_eq!(rules.is_blacklist(), blacklist);
        assert_eq!(rules.exception_text().id, exception);
        assert_eq!(rules.effect_help_text().id, help);
    }
}
