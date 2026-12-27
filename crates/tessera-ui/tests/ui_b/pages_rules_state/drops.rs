// SPDX-License-Identifier: GPL-3.0-or-later
//! The page hooks the window controller drives for the order of the area rules.

use super::*;
use tessera_ui::preferences::Segment;
use tessera_ui::preferences::pages::driver::{PageEffect, PreferencesPage};

/// What the rows of the area list show, in order (their ids are positions, not rules).
fn areas(state: &RulesPageState) -> Vec<String> {
    rows(state, "areas")
        .iter()
        .map(|id| format!("{:?}", node(state.tree(), id)))
        .collect()
}

#[test]
fn a_drop_moves_the_rule_says_where_it_landed_and_keeps_its_focus() {
    let (mut state, asked) = page_state();
    let before = areas(&state);
    let list = node(state.tree(), &page().child("areas").child("list"));
    assert!(
        list.reorderable,
        "the reader drags an area rule onto another place"
    );

    let effects = PreferencesPage::move_item(&mut state.page, 0, 1);
    let effects = state.settle(effects);

    assert_eq!(effects, vec![PageEffect::Realize]);
    assert_eq!(asked.borrow().len(), 1);
    assert_ne!(areas(&state), before);
    assert!(PreferencesPage::announcement(&state.page).is_some());
    let focus = PreferencesPage::focus_return(&state.page).expect("the moved row takes the focus");
    assert!(focus.to_string().contains("assignment-1"), "{focus}");
}

#[test]
fn a_refused_drop_moves_nothing_and_shows_the_refusal() {
    let (mut state, _) = Session {
        refusal: Some("no room"),
        ..Session::default()
    }
    .page();
    let before = areas(&state);

    let effects = PreferencesPage::move_item(&mut state.page, 0, 1);
    let effects = state.settle(effects);

    assert_eq!(effects, vec![PageEffect::Realize]);
    assert_eq!(
        state.refusals(),
        [ChangeFailure::Rejected("no room".to_owned())],
        "the window says why"
    );
    assert_eq!(areas(&state), before);
    assert_eq!(PreferencesPage::announcement(&state.page), None);
}

#[test]
fn a_drop_that_goes_nowhere_or_names_no_area_rule_does_nothing() {
    let (mut state, asked) = page_state();
    let before = areas(&state);

    assert!(PreferencesPage::move_item(&mut state.page, 0, 0).is_empty());
    assert!(PreferencesPage::move_item(&mut state.page, 9, 0).is_empty());

    assert!(asked.borrow().is_empty());
    assert_eq!(areas(&state), before);
    assert_eq!(PreferencesPage::announcement(&state.page), None);
}

#[test]
fn a_refusal_after_some_steps_shows_the_rules_that_did_move() {
    let mut start = model();
    start.workspace_assignment_rows = ["a.A", "b.B", "c.C"]
        .iter()
        .zip(0u32..)
        .map(|(id, workspace)| WorkspaceAssignmentRow {
            id: (*id).to_owned(),
            window_titles: Vec::new(),
            destination: tessera_core::rules::RuleDestination::named(
                tessera_core::model::WorkspaceId::new(workspace),
            ),
            enabled: true,
        })
        .collect();
    let session = Rc::new(RefCell::new(start.clone()));
    let held = Rc::clone(&session);
    let sent = Rc::new(Cell::new(0));
    let count = Rc::clone(&sent);
    let state = RulesState::new(
        start,
        Rc::new(Localizer::with_locale("en")),
        Rc::new(|| OpenWindows::Listed(Vec::new())),
        None,
    );
    let state = RulesPageState::new(window(), state, Box::new(move || held.borrow().clone()));
    let mut state = Rig::new(state, move |_| {
        sent.set(sent.get() + 1);
        if sent.get() > 1 {
            Err(ChangeFailure::Rejected("no".to_owned()))
        } else {
            Ok(())
        }
    });
    let before = areas(&state);

    let effects = PreferencesPage::move_item(&mut state.page, 0, 2);
    let effects = state.settle(effects);

    assert_eq!(effects, vec![PageEffect::Realize]);
    assert_eq!(
        state.refusals(),
        [ChangeFailure::Rejected("no".to_owned())],
        "the window says why"
    );
    assert_eq!(count.get(), 2, "the second step was refused");
    assert_ne!(areas(&state), before, "the first step shows");
}

#[test]
fn a_second_area_rule_drop_waits_for_the_first_answer() {
    let (mut state, asked) = page_state();
    let first = PreferencesPage::move_item(&mut state.page, 0, 1);
    let second = PreferencesPage::move_item(&mut state.page, 1, 0);
    assert!(
        !second
            .iter()
            .any(|effect| matches!(effect, PageEffect::Submit(_))),
        "{second:?}"
    );
    state.settle(first);
    assert_eq!(
        asked.borrow().as_slice(),
        [PreferencesChange::MoveWorkspaceAssignment { index: 0, to: 1 }]
    );
}

#[test]
fn a_second_rule_move_moves_the_same_rule_again() {
    let mut model = model();
    model
        .workspace_assignment_rows
        .push(WorkspaceAssignmentRow {
            id: "c.C".into(),
            window_titles: vec![],
            destination: tessera_core::RuleDestination::named(tessera_core::WorkspaceId::new(2)),
            enabled: true,
        });
    let (mut state, asked) = Session::default().page_over(model);
    let first_row = rows(&state, "areas").remove(0);
    let later = rules::control_id(&first_row, "move-later");
    let first = state.page.on_event(&later, Edit::Press);
    let second = state.page.on_event(&later, Edit::Press);
    assert!(
        !second
            .iter()
            .any(|effect| matches!(effect, PageEffect::Submit(_))),
        "{second:?}"
    );
    state.settle(first);
    assert_eq!(
        asked.borrow().as_slice(),
        [
            PreferencesChange::MoveWorkspaceAssignment { index: 0, to: 1 },
            PreferencesChange::MoveWorkspaceAssignment { index: 1, to: 2 },
        ]
    );
    let focus = state.focus_return().expect("the moved row keeps the focus");
    assert_eq!(focus, &rows(&state, "areas")[2]);
}

#[test]
fn the_order_hint_is_the_one_the_rules_state_offers() {
    let (state, _) = page_state();
    let hint = PreferencesPage::order_hint(&state.page);

    assert!(!hint.is_empty());
    assert_eq!(hint, state.order_hint());
    assert!(hint.contains(&Segment::Key("↑".to_owned())));
}
