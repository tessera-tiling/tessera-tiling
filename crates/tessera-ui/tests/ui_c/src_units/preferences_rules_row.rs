// SPDX-License-Identifier: GPL-3.0-or-later
use std::rc::Rc;
use tessera_i18n::FluentArgs;

use tessera_core::model::ApplicationIdentity;
use tessera_i18n::Localizer;
use tessera_settings::FloatingBundle;

use tessera_ui::preferences::*;

fn state_over(
    model: PreferencesModel,
    localizer: &Rc<Localizer>,
    windows: Vec<OpenWindowRow>,
) -> RulesState {
    RulesState::new(
        model,
        Rc::clone(localizer),
        Rc::new(move || OpenWindows::Listed(windows.clone())),
        None,
    )
}

fn firefox() -> OpenWindowRow {
    OpenWindowRow {
        identity: ApplicationIdentity::from_wm_class("org.mozilla.firefox"),
        app_name: None,
        size: None,
        app: "org.mozilla.firefox".to_owned(),
        instance: "navigator".to_owned(),
        title: Some("Mozilla Firefox".to_owned()),
        placement: None,
        workspace: None,
    }
}

/// Two area rules (Firefox, Slack) and one exception (Calculator), with areas available.
fn model(localizer: &Localizer) -> PreferencesModel {
    let mut model = PreferencesModel::new(localizer);
    model.floating.applications = vec![FloatingBundle {
        bundle_id: "org.gnome.Calculator".to_owned(),
        window_titles: Vec::new(),
        enabled: true,
        open_in_main: false,
        sticky: false,
        open_fullscreen: false,
        float_placement: None,
    }];
    model.workspace_assignment_rows = ["org.mozilla.firefox", "org.slack.Slack"]
        .iter()
        .enumerate()
        .map(|(index, id)| WorkspaceAssignmentRow {
            id: (*id).to_owned(),
            window_titles: Vec::new(),
            destination: tessera_core::rules::RuleDestination::named(
                tessera_core::model::WorkspaceId::new(u32::try_from(index).unwrap_or(0)),
            ),
            enabled: true,
        })
        .collect();
    model.general.workspace_assignments_unsupported = None;
    model
}

fn names(group: &RuleGroup) -> Vec<String> {
    group.rows.iter().map(|row| row.name.clone()).collect()
}

fn english() -> Rc<Localizer> {
    Rc::new(Localizer::with_locale("en"))
}

#[test]
fn rules_state_alt_arrow_shortcuts_match_move_order() {
    assert_eq!(OrderArrow::Up.shortcut_sequence(), "Alt+Up");
    assert_eq!(OrderArrow::Down.shortcut_sequence(), "Alt+Down");
    assert!(OrderArrow::Up.moves_earlier());
    assert!(!OrderArrow::Down.moves_earlier());
}

#[test]
fn rules_state_lists_one_group_per_kind_of_rule() {
    let localizer = english();
    let state = state_over(model(&localizer), &localizer, Vec::new());
    let groups = state.groups();
    assert_eq!(groups.len(), 2);
    assert_eq!(groups[0].title, localizer.text("ui-rules-area-title"));
    assert_eq!(
        names(&groups[0]),
        state
            .area_rows()
            .iter()
            .map(|row| state.row_label(row))
            .collect::<Vec<_>>()
    );
    assert_eq!(groups[1].title, localizer.text("ui-rules-exceptions-title"));
    assert_eq!(
        names(&groups[1]),
        state
            .exception_rows()
            .iter()
            .map(|row| state.row_label(row))
            .collect::<Vec<_>>()
    );
    // The hint of the exceptions says what the exception is today.
    let plain = localizer.text("ui-rules-exceptions-hint");
    assert_eq!(groups[1].hint, state.exceptions_hint());
    assert!(groups[1].hint.starts_with(&plain));
    assert_ne!(
        groups[1].hint, plain,
        "the hint says more than what an exception is"
    );
}

#[test]
fn rules_state_keeps_an_empty_list_in_place_with_its_own_words() {
    let localizer = english();
    let mut model = model(&localizer);
    model.floating.applications.clear();
    model.workspace_assignment_rows.clear();
    let state = state_over(model, &localizer, Vec::new());
    let groups = state.groups();
    // Both lists stay, each with the words of its own empty state; only the exceptions
    // lead to the first rule.
    assert_eq!(groups.len(), 2);
    assert!(groups.iter().all(|group| group.rows.is_empty()));
    let empties: Vec<RuleEmpty> = groups.iter().filter_map(|g| g.empty.clone()).collect();
    assert_eq!(empties.len(), 2);
    assert_eq!(
        (empties[0].title.clone(), empties[0].hint.clone()),
        state.area_empty_text()
    );
    assert_eq!(
        (empties[1].title.clone(), empties[1].hint.clone()),
        state.exceptions_empty_text()
    );
    assert_eq!(
        [empties[0].action.is_some(), empties[1].action.is_some()],
        [false, true]
    );
    assert_ne!(empties[0], empties[1]);
}

#[test]
fn rules_state_names_a_disabled_rule_and_its_switch() {
    let localizer = english();
    let mut model = model(&localizer);
    model.floating.applications[0].enabled = false;
    model.workspace_assignment_rows[1].enabled = false;
    let state = state_over(model, &localizer, Vec::new());
    let mut checked = 0;
    for (group, rows) in state
        .groups()
        .iter()
        .zip([state.area_rows(), state.exception_rows()])
    {
        for (line, row) in group.rows.iter().zip(rows) {
            checked += 1;
            let mut args = FluentArgs::new();
            args.set("app", row.app.as_str());
            let id = if row.enabled {
                "ui-rules-enabled-for"
            } else {
                "ui-rules-disabled-for"
            };
            let name = localizer.text_with_pairs(
                "ui-rules-row-name",
                &[
                    ("app", state.app_display_name(&row.app)),
                    ("condition", state.condition_label(&row.condition)),
                    ("effect", state.effect_label(row.effect)),
                ],
            );
            let expected = if row.enabled {
                name
            } else {
                localizer.text_with_pairs(
                    "ui-rules-row-disabled",
                    &[
                        ("sentence", name),
                        ("disabled", localizer.text("ui-rules-card-disabled")),
                    ],
                )
            };
            assert_eq!(line.name, expected);
            assert_eq!(line.switch, localizer.text_with(id, &args));
        }
    }
    assert_eq!(checked, 3);
}

#[test]
fn rules_state_offers_moves_for_area_rules_and_none_for_exceptions() {
    let localizer = english();
    let state = state_over(model(&localizer), &localizer, Vec::new());
    let groups = state.groups();
    let areas = state.area_rows();
    let expected = |position: usize, earlier_on: bool, later_on: bool| {
        Some([
            MoveOffer {
                label: state.move_label(&areas[position], true),
                enabled: earlier_on,
            },
            MoveOffer {
                label: state.move_label(&areas[position], false),
                enabled: later_on,
            },
        ])
    };
    assert_eq!(groups[0].rows[0].order, expected(0, false, true));
    assert_eq!(groups[0].rows[1].order, expected(1, true, false));
    assert!(!groups[1].rows.is_empty(), "the exceptions are listed");
    assert!(groups[1].rows.iter().all(|row| row.order.is_none()));
}

#[test]
fn rules_state_without_areas_drops_the_area_list_and_the_area_effect() {
    let localizer = english();
    let mut model = model(&localizer);
    model.general.workspace_assignments_unsupported = Some("x".into());
    let state = state_over(model, &localizer, Vec::new());
    let groups = state.groups();
    assert!(
        groups
            .iter()
            .all(|group| group.title != localizer.text("ui-rules-area-title"))
    );
    let plan = state.editor_plan(&state.new_rule_form(Some("a")));
    assert_eq!(plan.area_label, None);
    assert_eq!(state.verdict_lines(&firefox(), false).len(), 1);
}
