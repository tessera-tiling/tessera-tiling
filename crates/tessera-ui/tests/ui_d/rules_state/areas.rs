// SPDX-License-Identifier: GPL-3.0-or-later
//! The areas of the rules page: the groups it shows, the empty texts it says and the
//! switch every workspace assignment carries.

use std::rc::Rc;

use tessera_i18n::Localizer;
use tessera_ui::preferences::edit::{ASSIGNMENTS, Edit, change_for};
use tessera_ui::preferences::{
    PreferencesChange, PreferencesModel, RulesState, Segment, WorkspaceAssignmentRow,
};

use crate::rules_state::rules::{assignment, model_of, rules_over};

/// A rules state over a model with one area rule and two assignments.
fn areas_over(unsupported: bool) -> (RulesState, Rc<Localizer>) {
    let mut model = model_of(&[("firefox", &[])]);
    model.workspace_assignment_rows = vec![
        assignment("mail", &[], 1, true),
        assignment("chat", &[], 2, true),
    ];
    if unsupported {
        model.general.workspace_assignments_unsupported = Some("no areas".to_owned());
    }
    rules_over(model, Vec::new())
}

/// The assignments the table holds after the user typed `text`.
fn edited_switches(old: Vec<WorkspaceAssignmentRow>, text: &str) -> Vec<(String, bool)> {
    let mut model = PreferencesModel::new(&Localizer::with_locale("en"));
    model.workspace_assignment_rows = old;
    let change = change_for(
        ASSIGNMENTS,
        Edit::Text(text.into()),
        &model,
        &Localizer::with_locale("en"),
    )
    .expect("editable")
    .expect("valid text");
    let PreferencesChange::SetWorkspaceAssignments(rows) = change else {
        panic!("expected the assignments change");
    };
    rows.into_iter().map(|row| (row.id, row.enabled)).collect()
}

#[test]
fn the_page_groups_area_rules_before_exceptions_with_their_move_offers() {
    let (state, localizer) = areas_over(false);
    let groups = state.groups();

    assert_eq!(groups.len(), 2);
    assert_eq!(groups[0].title, localizer.text("ui-rules-area-title"));
    assert_eq!(groups[1].title, localizer.text("ui-rules-exceptions-title"));
    assert_eq!(groups[1].hint, state.exceptions_hint());
    assert!(groups.iter().all(|group| group.empty.is_none()));
    let areas = &groups[0].rows;
    assert_eq!(areas.len(), 2);
    let rows = state.area_rows();
    assert_eq!(
        areas[0]
            .order
            .as_ref()
            .map(|o| (o[0].enabled, o[1].enabled)),
        Some((false, true))
    );
    assert_eq!(
        areas[1]
            .order
            .as_ref()
            .map(|o| (o[0].enabled, o[1].enabled)),
        Some((true, false))
    );
    assert_eq!(
        areas[0].order.as_ref().unwrap()[0].label,
        state.move_label(&rows[0], true)
    );
    assert_eq!(
        areas[0].order.as_ref().unwrap()[1].label,
        state.move_label(&rows[0], false)
    );
    assert_eq!(areas[0].switch, state.switch_label(&rows[0]));
    assert!(
        groups[1].rows[0].order.is_none(),
        "an exception has no order"
    );
    assert_eq!(
        (groups[0].rows[0].position, groups[1].rows[0].position),
        (1, 0),
        "the position counts all the rules, exceptions first"
    );
}

#[test]
fn an_empty_list_says_so_and_only_the_exceptions_offer_the_first_rule() {
    let state = rules_over(model_of(&[]), Vec::new()).0;
    let groups = state.groups();

    let (title, hint) = state.area_empty_text();
    let area = groups[0].empty.as_ref().expect("empty areas");
    assert_eq!(
        (&area.title, &area.hint, &area.action),
        (&title, &hint, &None)
    );
    let exceptions = groups[1].empty.as_ref().expect("empty exceptions");
    assert_eq!(
        (exceptions.title.clone(), exceptions.hint.clone()),
        state.exceptions_empty_text()
    );
    assert!(exceptions.action.is_some());
}

#[test]
fn without_areas_on_the_system_the_area_group_is_there_only_with_rules() {
    let (state, localizer) = areas_over(true);
    assert!(!state.lists_areas());
    let groups = state.groups();
    assert_eq!(groups.len(), 2);
    assert_eq!(groups[0].title, localizer.text("ui-rules-monitor-title"));
    assert_eq!(groups[0].hint, localizer.text("ui-rules-monitor-hint"));
    assert_eq!(groups[0].rows.len(), 2);
    assert_eq!(state.order_hint()[0], Segment::Text(groups[0].hint.clone()));

    let mut model = model_of(&[("firefox", &[])]);
    model.general.workspace_assignments_unsupported = Some("no areas".to_owned());
    assert_eq!(rules_over(model, Vec::new()).0.groups().len(), 1);
    assert!(areas_over(false).0.lists_areas());
}

#[test]
fn the_order_hint_is_text_and_keys_in_reading_order() {
    let (state, localizer) = areas_over(false);
    let text = |s: String| Segment::Text(s);
    let key = |s: &str| Segment::Key(s.to_owned());

    let hint = state.order_hint();
    assert!(matches!(
        hint.as_slice(),
        [
            Segment::Text(_),
            Segment::Text(_),
            Segment::Key(_),
            Segment::Text(_),
            Segment::Key(_),
            Segment::Text(_),
            Segment::Key(_),
            Segment::Text(_),
        ]
    ));
    assert_eq!(hint[0], text(localizer.text("ui-rules-area-hint")));
    assert_eq!(hint[2], key(&localizer.text("ui-key-alt")));
    assert_eq!(hint[3], text("+".to_owned()));
    assert_eq!(hint[5], text(" or ".to_owned()));
    assert_eq!(hint[7], text(" while focused.".to_owned()));
}

/// The order hint names the Alt key the way the session names its modifiers: the Option glyph
/// on a Mac, "Alt" elsewhere.
#[test]
fn the_order_hint_names_alt_the_way_the_session_does() {
    use tessera_ui::preferences::ModifierNames;
    for (names, alt) in [
        (ModifierNames::Glyphs, "\u{2325}"),
        (ModifierNames::Win, "Alt"),
        (ModifierNames::Super, "Alt"),
    ] {
        let mut model = model_of(&[("firefox", &[])]);
        model.general.terms.modifier_names = names;
        let (state, _) = rules_over(model, Vec::new());
        assert_eq!(
            state.order_hint()[2],
            Segment::Key(alt.to_owned()),
            "{names:?}"
        );
    }
}

#[test]
fn the_exceptions_hint_says_what_the_exception_says_today() {
    let (rules, localizer) = rules_over(model_of(&[("firefox", &[])]), Vec::new());
    let plain = localizer.text("ui-rules-exceptions-hint");
    let hint = rules.exceptions_hint();
    assert!(hint.starts_with(&plain));
    assert_ne!(hint, plain);
}

#[test]
fn deleting_a_row_above_keeps_a_disabled_assignment_disabled() {
    let old = vec![
        assignment("a", &[], 1, true),
        assignment("b", &[], 2, false),
    ];
    assert_eq!(edited_switches(old, "b||2"), [("b".to_owned(), false)]);
}

#[test]
fn inserting_a_row_above_keeps_a_disabled_assignment_disabled() {
    let old = vec![assignment("b", &[], 2, false)];
    assert_eq!(
        edited_switches(old, "new||1;b||2"),
        [("new".to_owned(), true), ("b".to_owned(), false)]
    );
}

#[test]
fn duplicate_assignments_keep_their_own_switch_in_order() {
    let old = vec![
        assignment("a", &["x".to_owned()], 1, false),
        assignment("a", &["x".to_owned()], 2, true),
    ];
    assert_eq!(
        edited_switches(old, "a|x|2;a|x|1"),
        [("a".to_owned(), true), ("a".to_owned(), false)]
    );
}

#[test]
fn editing_only_the_titles_of_a_disabled_assignment_keeps_it_disabled() {
    let old = vec![
        assignment("a", &[], 1, true),
        assignment("b", &["x".to_owned()], 2, false),
    ];
    assert_eq!(
        edited_switches(old, "a||1;b|x, y|2"),
        [("a".to_owned(), true), ("b".to_owned(), false)]
    );
}
