// SPDX-License-Identifier: GPL-3.0-or-later
use crate::preferences::{ShortcutAction, WorkspaceAssignmentRow};
use crate::view_model::UiModel;

use super::*;

pub(super) fn en() -> Localizer {
    Localizer::with_locale("en")
}

pub(super) fn prefs() -> PreferencesModel {
    UiModel::for_locale("en").preferences
}

pub(super) fn change(id: &str, edit: Edit) -> Option<Result<PreferencesChange, FieldError>> {
    change_for(id, edit, &prefs(), &en())
}

#[test]
fn window_decorations_index_selects_the_offered_choice() {
    // `Keep` is the current value, so choosing it reports nothing.
    let last = WINDOW_DECORATIONS_CHOICES.len() - 1;
    assert_eq!(
        change("spacing.look", Edit::Choice(last)),
        Some(Ok(PreferencesChange::SetWindowDecorations(
            WINDOW_DECORATIONS_CHOICES[last]
        )))
    );
}

#[test]
fn toggles_dispatch_the_change_the_linux_window_sends() {
    assert_eq!(
        change("general.focus-follows-mouse", Edit::Toggle(true)),
        Some(Ok(PreferencesChange::SetFocusFollowsMouse(true)))
    );
    assert_eq!(
        change("tiling.outer-margins", Edit::Toggle(false)),
        Some(Ok(PreferencesChange::SetWindowMargins(false)))
    );
    assert_eq!(
        change("workspaces.per-workspace-layouts", Edit::Toggle(true)),
        Some(Ok(PreferencesChange::SetPerWorkspaceLayouts(true)))
    );
    assert_eq!(
        change("session.return-monitor", Edit::Toggle(false)),
        Some(Ok(PreferencesChange::SetReturnMonitor(false)))
    );
    assert_eq!(
        change("workspaces.auto-back-and-forth", Edit::Toggle(true)),
        Some(Ok(PreferencesChange::SetWorkspaceAutoBackAndForth(true)))
    );
}

#[test]
fn choices_index_the_same_lists_they_were_rendered_from() {
    let localizer = en();
    assert_eq!(
        choices("tiling.layout", &prefs(), &localizer).len(),
        LayoutId::ALL.len()
    );
    assert_eq!(
        change("tiling.layout", Edit::Choice(1)),
        Some(Ok(PreferencesChange::SelectLayout(LayoutId::ALL[1])))
    );
    assert_eq!(change("tiling.layout", Edit::Choice(999)), None);
    assert_eq!(
        change("application.language", Edit::Choice(0)),
        Some(Ok(PreferencesChange::SetLanguage(None)))
    );
    let locales = shipped_locales();
    assert_eq!(
        choices("application.language", &prefs(), &localizer).len(),
        locales.len() + 1
    );
    assert_eq!(
        change("application.language", Edit::Choice(1)),
        Some(Ok(PreferencesChange::SetLanguage(Some(locales[0]))))
    );
    assert_eq!(choices("application.theme", &prefs(), &localizer).len(), 3);
    assert_eq!(
        change("application.theme", Edit::Choice(2)),
        Some(Ok(PreferencesChange::SetTheme(
            tessera_settings::ThemePreference::Dark
        )))
    );
    assert_eq!(change("application.theme", Edit::Choice(3)), None);
    assert_eq!(
        change("workspaces.row.2", Edit::Choice(0)),
        Some(Ok(PreferencesChange::SetWorkspaceLayout {
            workspace: 2,
            layout: LayoutId::ALL[0],
        }))
    );
    assert_eq!(change("workspaces.row.x", Edit::Choice(0)), None);
}

#[test]
fn the_accent_rows_edit_follow_and_a_picked_hex_colour() {
    assert_eq!(
        change("application.accent-follow", Edit::Toggle(false)),
        Some(Ok(PreferencesChange::SetAccentFollow(false)))
    );
    assert_eq!(
        change("application.accent-color", Edit::Text("#336699".into())),
        Some(Ok(PreferencesChange::SetAccentColor("#336699".into())))
    );
    // A picker reports any case; the stored spelling is lowercase.
    assert_eq!(
        change("application.accent-color", Edit::Text("#ABCDEF".into())),
        Some(Ok(PreferencesChange::SetAccentColor("#abcdef".into())))
    );
    assert_eq!(
        change("application.accent-color", Edit::Text("blue".into())),
        Some(Err(FieldError::new(
            tessera_i18n::ids::ERROR_UI_ACCENT_COLOR_INVALID
        )))
    );
}

#[test]
fn rejected_text_carries_the_localized_reason_and_never_a_change() {
    assert_eq!(
        change("tiling.padding", Edit::Text("abc".into())),
        Some(Err(NumericField::Padding.error()))
    );
    let shortcut = describe_shortcuts(&en()).remove(0).key;
    assert_eq!(
        change(&shortcut, Edit::Text("nope".into())),
        Some(Err(FieldError::new(
            tessera_i18n::ids::ERROR_UI_SHORTCUT_ACCELERATOR_INVALID
        )))
    );
}

#[test]
fn the_screen_padding_is_one_value_for_the_four_sides() {
    let model = prefs();
    assert_eq!(
        change_for("tiling.padding", Edit::Text("5".into()), &model, &en()),
        Some(Ok(PreferencesChange::SetPadding(5)))
    );
    assert_eq!(
        change_for("tiling.padding", Edit::Text("-1".into()), &model, &en()),
        Some(Err(NumericField::Padding.error()))
    );
}

#[test]
fn an_empty_shortcut_disables_the_command() {
    let row = describe_shortcuts(&en())
        .into_iter()
        .next()
        .expect("at least one shortcut");
    let action: ShortcutAction = row.action;
    assert_eq!(
        change(&row.key, Edit::Text("  ".into())),
        Some(Ok(PreferencesChange::SetShortcut {
            shortcut: action,
            accelerator: String::new(),
        }))
    );
}

#[test]
fn assignments_round_trip_add_edit_and_remove_rows() {
    let rows = vec![
        WorkspaceAssignmentRow {
            enabled: true,
            id: "Browser".into(),
            window_titles: vec!["Invoice *".into(), "Mail".into()],
            destination: tessera_core::rules::RuleDestination::named(
                tessera_core::model::WorkspaceId::new(1),
            ),
        },
        WorkspaceAssignmentRow {
            enabled: true,
            id: "Chat".into(),
            window_titles: vec![],
            destination: tessera_core::rules::RuleDestination::named(
                tessera_core::model::WorkspaceId::new(3),
            ),
        },
    ];
    let text = assignments_text(&rows);
    assert_eq!(text, "Browser | Invoice *, Mail | 1; Chat |  | 3");
    let apply = |text: &str| change(ASSIGNMENTS, Edit::Text(text.into()));
    // Unedited text reproduces the rows; deleting one row removes it; a new one is added.
    assert_eq!(
        apply(&text),
        Some(Ok(PreferencesChange::SetWorkspaceAssignments(rows.clone())))
    );
    assert_eq!(
        apply("Chat |  | 3"),
        Some(Ok(PreferencesChange::SetWorkspaceAssignments(
            rows[1..].to_vec()
        )))
    );
    assert_eq!(
        apply(&format!("{text}; Term | | 2")),
        Some(Ok(PreferencesChange::SetWorkspaceAssignments(
            [
                rows.clone(),
                vec![WorkspaceAssignmentRow {
                    enabled: true,
                    id: "Term".into(),
                    window_titles: vec![],
                    destination: tessera_core::rules::RuleDestination::named(
                        tessera_core::model::WorkspaceId::new(2)
                    ),
                }]
            ]
            .concat()
        )))
    );
    assert_eq!(
        apply(""),
        Some(Ok(PreferencesChange::SetWorkspaceAssignments(vec![])))
    );
}

#[test]
fn malformed_assignments_are_refused_with_a_localized_reason() {
    for text in ["Browser", "Browser | a | 1 | x"] {
        assert_eq!(
            change(ASSIGNMENTS, Edit::Text(text.into())),
            Some(Err(FieldError::new(tessera_i18n::ids::ERROR_UI_RULE_EMPTY)))
        );
    }
    assert_eq!(
        change(ASSIGNMENTS, Edit::Text("Browser | a | one".into())),
        Some(Err(FieldError::new(
            tessera_i18n::ids::ERROR_UI_PREFERENCE_NUMBER
        )))
    );
}

#[test]
fn separators_inside_titles_survive_the_edit_boxes() {
    let rows = vec![WorkspaceAssignmentRow {
        enabled: true,
        id: "Browser".into(),
        window_titles: vec!["a;b".into(), "x|y".into(), "1,2".into(), r"C:\d".into()],
        destination: tessera_core::rules::RuleDestination::named(
            tessera_core::model::WorkspaceId::new(1),
        ),
    }];
    let text = assignments_text(&rows);
    assert_eq!(
        change(ASSIGNMENTS, Edit::Text(text)),
        Some(Ok(PreferencesChange::SetWorkspaceAssignments(rows)))
    );
}

#[test]
fn titles_edit_targets_the_selected_rule_and_refuses_blank_input() {
    let mut model = prefs();
    model.floating.add_application("Mail");
    model.floating.add_application("Chat");
    model.floating.select_app(1);
    let shown = titles_text(&["a;b".to_owned(), "c".to_owned()]);
    assert_eq!(
        change_for(TITLES, Edit::Text(shown), &model, &en()),
        Some(Ok(PreferencesChange::SetFloatingRuleTitles {
            index: 1,
            titles: vec!["a;b".into(), "c".into()],
        }))
    );
    // Clearing the box empties the titles (the rule then matches every window).
    assert_eq!(
        change_for(TITLES, Edit::Text(String::new()), &model, &en()),
        Some(Ok(PreferencesChange::SetFloatingRuleTitles {
            index: 1,
            titles: vec![],
        }))
    );
}

#[test]
fn read_only_and_mismatched_inputs_change_nothing() {
    assert_eq!(change(ASSIGNMENTS, Edit::Toggle(true)), None);
    // No floating rule is selected in the default model: nothing to attach titles to.
    assert_eq!(change(TITLES, Edit::Text("x".into())), None);
    assert_eq!(change("tiling.gap", Edit::Toggle(true)), None);
    assert_eq!(
        slider_bounds("session.main-pane-ratio"),
        Some(tessera_settings::limits::MAIN_PANE_RATIO_BOUNDS)
    );
    assert_eq!(slider_bounds("application.language"), None);
}

#[test]
fn choice_options_list_what_choices_lists_with_the_one_chosen() {
    let localizer = en();
    let mut model = prefs();
    model.general.language = Some(shipped_locales()[1]);
    model.general.theme = tessera_settings::ThemePreference::Dark;
    model.workspace_layout_rows = vec![crate::preferences::WorkspaceLayoutRow {
        workspace: 2,
        name: String::new(),
        layout: LayoutId::ALL[3],
    }];
    model.selected_layout = LayoutId::ALL[1];
    let cases = [
        ("application.language", Some(2)),
        ("application.theme", Some(2)),
        ("tiling.layout", Some(1)),
        ("workspaces.row.2", Some(3)),
        (
            ControlId::OverflowPolicy.id(),
            OVERFLOW_POLICY_OPTIONS
                .iter()
                .position(|policy| *policy == model.general.overflow_policy),
        ),
    ];
    for (id, chosen) in cases {
        let (options, selected) = choice_options(id, &model).expect(id);
        let texts: Vec<String> = options
            .iter()
            .map(|option| option.text.resolve(&localizer))
            .collect();
        assert_eq!(texts, choices(id, &model, &localizer), "{id}");
        assert_eq!(selected, chosen, "{id}");
    }
    assert_eq!(choice_options("workspaces.row.9", &model), None);
    assert_eq!(choice_options("general.focus-follows-mouse", &model), None);
}
