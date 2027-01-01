// SPDX-License-Identifier: GPL-3.0-or-later
//! Alt and an arrow on a rule: which rule moves, where to, and what assistive technology hears.

use super::*;
use rstest::rstest;
use tessera_ui::Platform;
use tessera_ui::preferences::OrderArrow;
use tessera_ui::preferences::pages::driver::PreferencesPage;
use tessera_ui::toolkit::event::reorder::ordered_rows;
use tessera_ui_test_support::test_support::platform_session::apply_platform_session;

/// Presses Alt and `arrow` on `node` as the window does; whether the page took the keys.
pub(super) fn press_order(
    state: &mut Rig<RulesPageState>,
    node: &NodeId,
    arrow: OrderArrow,
) -> bool {
    let Some((from, to)) = PreferencesPage::reorder(&state.page, node, arrow) else {
        return false;
    };
    let effects = PreferencesPage::move_item_by_key(&mut state.page, from, to);
    state.settle(effects);
    true
}

pub(super) fn heard(state: &Rig<RulesPageState>) -> Option<String> {
    PreferencesPage::announcement(&state.page)
        .map(|text| text.resolve(&Localizer::with_locale("en")))
}

#[test]
fn alt_and_an_arrow_move_an_area_rule_and_tell_its_new_place() {
    let (mut state, asked) = page_state();
    let areas = rows(&state, "areas");

    assert!(press_order(&mut state, &areas[0], OrderArrow::Down));
    let said = heard(&state).expect("the new place is heard");
    assert!(said.ends_with("is now workspace rule 2."), "{said}");
    assert_eq!(state.focus_return(), Some(&areas[1]), "the rule keeps it");

    assert!(press_order(&mut state, &areas[1], OrderArrow::Up));
    let said = heard(&state).expect("the new place is heard");
    assert!(said.ends_with("is now workspace rule 1."), "{said}");
    assert_eq!(state.focus_return(), Some(&areas[0]));
    assert_eq!(
        asked.borrow().as_slice(),
        [
            PreferencesChange::MoveWorkspaceAssignment { index: 0, to: 1 },
            PreferencesChange::MoveWorkspaceAssignment { index: 1, to: 0 },
        ]
    );
}

#[test]
fn only_the_rows_of_the_area_rules_take_the_order_keys() {
    let (state, _) = page_state();
    let ordered: Vec<_> = ordered_rows(state.tree())
        .map(|row| row.id.clone())
        .collect();
    assert_eq!(ordered, rows(&state, "areas"));
}

#[test]
fn the_keys_move_the_rule_whose_control_has_the_focus() {
    let (mut state, asked) = page_state();
    let edit = rules::control_id(&rows(&state, "areas")[0], "edit");

    assert!(press_order(&mut state, &edit, OrderArrow::Down));

    assert_eq!(
        asked.borrow().as_slice(),
        [PreferencesChange::MoveWorkspaceAssignment { index: 0, to: 1 }]
    );
}

#[test]
fn a_rule_at_the_edge_stays_and_says_why() {
    let (mut state, asked) = page_state();
    let areas = rows(&state, "areas");
    for (row, arrow, reason) in [
        (&areas[0], OrderArrow::Up, "Already the first rule."),
        (&areas[1], OrderArrow::Down, "Already the last rule."),
    ] {
        assert!(press_order(&mut state, row, arrow));
        assert_eq!(heard(&state).as_deref(), Some(reason));
        assert_eq!(state.focus_return(), None, "the focus stays where it is");
    }

    let mut alone = model();
    alone.workspace_assignment_rows.truncate(1);
    let (mut state, asked_alone) = Session::default().page_over(alone);
    let only = rows(&state, "areas").remove(0);
    for arrow in [OrderArrow::Up, OrderArrow::Down] {
        assert!(press_order(&mut state, &only, arrow));
        assert_eq!(heard(&state).as_deref(), Some("This is the only rule."));
    }
    assert!(asked.borrow().is_empty() && asked_alone.borrow().is_empty());
}

#[test]
fn an_exception_and_the_rest_of_the_page_have_no_order() {
    let (mut state, asked) = page_state();
    let mut nodes = rows(&state, "exceptions");
    nodes.push(rules::new_id(&page()));
    nodes.push(page());
    for node in &nodes {
        for arrow in [OrderArrow::Up, OrderArrow::Down] {
            assert!(!press_order(&mut state, node, arrow), "{node}");
        }
    }
    assert!(asked.borrow().is_empty());
    assert_eq!(heard(&state), None);
}

#[test]
fn a_second_press_before_the_answer_moves_the_same_rule_again() {
    let mut three = model();
    let mut last = three.workspace_assignment_rows[1].clone();
    last.id = "c.C".to_owned();
    three.workspace_assignment_rows.push(last);
    let (mut state, asked) = Session::default().page_over(three);
    let first_row = rows(&state, "areas").remove(0);

    let (from, to) = PreferencesPage::reorder(&state.page, &first_row, OrderArrow::Down)
        .expect("an area rule moves");
    let first = PreferencesPage::move_item_by_key(&mut state.page, from, to);
    let second = PreferencesPage::move_item_by_key(&mut state.page, from, to);
    assert!(second.is_empty(), "{second:?}");
    state.settle(first);

    assert_eq!(
        asked.borrow().as_slice(),
        [
            PreferencesChange::MoveWorkspaceAssignment { index: 0, to: 1 },
            PreferencesChange::MoveWorkspaceAssignment { index: 1, to: 2 },
        ]
    );
}

#[test]
fn the_opposite_key_before_the_answer_takes_the_rule_back() {
    for (place, there, back) in [
        (0, OrderArrow::Down, OrderArrow::Up),
        (1, OrderArrow::Up, OrderArrow::Down),
    ] {
        let (mut state, asked) = page_state();
        let row = rows(&state, "areas").remove(place);
        let mut press = |arrow| {
            let (from, to) = PreferencesPage::reorder(&state.page, &row, arrow).expect("a rule");
            PreferencesPage::move_item_by_key(&mut state.page, from, to)
        };
        let first = press(there);
        let second = press(back);
        assert!(second.is_empty(), "{second:?}");
        state.settle(first);

        let other = 1 - place;
        assert_eq!(
            asked.borrow().as_slice(),
            [
                PreferencesChange::MoveWorkspaceAssignment {
                    index: place,
                    to: other
                },
                PreferencesChange::MoveWorkspaceAssignment {
                    index: other,
                    to: place
                },
            ]
        );
        assert_eq!(state.focus_return(), Some(&row));
    }
}

/// The sentence about the keys stands over the list of the rules that move and nowhere else. A
/// system that sends no window to a workspace has that list only while it holds a rule.
#[rstest]
#[case::linux(Platform::Linux, true, true)]
#[case::linux_without_rules(Platform::Linux, false, true)]
#[case::macos(Platform::MacOs, true, true)]
#[case::macos_without_rules(Platform::MacOs, false, false)]
#[case::windows(Platform::Windows, true, true)]
#[case::windows_without_rules(Platform::Windows, false, false)]
fn the_page_names_the_order_keys_only_over_rules_that_move(
    #[case] platform: Platform,
    #[case] rules: bool,
    #[case] listed: bool,
) {
    let mut model = model();
    if !rules {
        model.workspace_assignment_rows.clear();
    }
    apply_platform_session(&mut model, &Localizer::with_locale("en"), platform);
    let (state, _) = Session::default().page_over(model);

    let named: Vec<_> = state
        .tree()
        .nodes()
        .filter(|node| {
            node.text
                .as_ref()
                .is_some_and(|text| text.id == "ui-rules-order-keys")
        })
        .map(|node| node.id.clone())
        .collect();

    let over_the_areas = page().child("areas").child("hint").child("more");
    assert_eq!(named, Vec::from_iter(listed.then_some(over_the_areas)));
    assert_eq!(ordered_rows(state.tree()).count() > 0, rules);
}
