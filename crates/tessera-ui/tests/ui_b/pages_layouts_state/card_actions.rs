// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

use rstest::rstest;
use tessera_ui::preferences::pages::dialogs::DialogRequest;
use tessera_ui::toolkit::layout::{Axis, Compact, Weight};
use tessera_ui_test_support::assert_eq;

#[test]
fn return_and_focus_loss_submit_the_same_typed_main_count_once() {
    let session = Session::new();
    let mut page = session.state().page;
    let count_id = count_row().child("control");
    let mut submitted = Vec::new();

    // Return and focus loss can both report the text while its first answer is pending.
    for _ in 0..2 {
        submitted.extend(
            page.on_event(&count_id, Edit::Text("3".to_owned()))
                .into_iter()
                .filter_map(|effect| match effect {
                    PageEffect::Submit(change) => Some(change),
                    _ => None,
                }),
        );
    }

    assert_eq!(submitted.len(), 1, "the same commit is sent only once");
    let count = match &submitted[0] {
        PreferencesChange::SetMainPaneCount(count) => *count,
        PreferencesChange::OnOutput { change, .. } => match change.as_ref() {
            PreferencesChange::SetMainPaneCount(count) => *count,
            other => panic!("expected a main-pane count, got {other:?}"),
        },
        other => panic!("expected a main-pane count, got {other:?}"),
    };
    assert_eq!(count, 3);
    assert_eq!(
        session.model().main_pane_count,
        1,
        "the session has not answered"
    );
    let NodeState::Number(number) = &node(&page, &count_id).expect("the count field").state else {
        panic!("the main-pane count is a number field");
    };
    assert_eq!(number.value, 1);
    assert_eq!(number.draft.as_deref(), Some("3"));
}

#[test]
fn layout_in_use_line_marks_success_in_the_ink_of_the_accent() {
    let session = Session::new();
    let state = session.state();
    let line = node(&state, &card(LayoutId::Tall).child("copy").child("in-use"))
        .expect("the active layout says where it is used");
    assert_eq!(line.level, tessera_ui::toolkit::component::Level::Success);
    assert_eq!(
        line.layout.ink,
        Some(tessera_ui::toolkit::names::Color::Accent)
    );
    assert_eq!(line.look.ink(), None);
}

#[test]
fn a_press_on_a_card_shows_it_and_asks_the_session_nothing() {
    let session = Session::new();
    let mut state = session.state();
    assert_eq!(
        node(&state, &card(LayoutId::Wide)).expect("a card").state,
        NodeState::Checked(false)
    );
    assert!(node(&state, &use_button()).is_none());
    assert_eq!(
        node(&state, &card(LayoutId::Tall)).expect("a row").state,
        NodeState::Checked(true)
    );

    assert!(shown_errors(&state.on_event(&card(LayoutId::Wide), Edit::Press)).is_empty());

    assert_eq!(
        node(&state, &card(LayoutId::Wide)).expect("a card").state,
        NodeState::Checked(true)
    );
    assert_eq!(
        node(&state, &card(LayoutId::Tall)).expect("a card").state,
        NodeState::Checked(false)
    );
    assert!(
        node(&state, &use_button()).is_some(),
        "the layout shown is not in use"
    );
    assert!(session.sent().is_empty());
}

#[test]
fn the_use_button_puts_the_layout_shown_in_use_and_says_where() {
    let session = Session::new();
    let mut state = session.state();
    state.on_event(&card(LayoutId::Wide), Edit::Press);

    let used = use_button();
    assert!(shown_errors(&state.on_event(&used, Edit::Press)).is_empty());

    assert_eq!(
        session.sent(),
        vec![PreferencesChange::SelectLayout(LayoutId::Wide)]
    );
    assert!(node(&state, &used).is_none(), "the layout is in use now");
    assert_eq!(
        state.announcement(),
        Some(
            &TextRef::new(tessera_i18n::ids::UI_LAYOUTS_USED_NOTICE)
                .arg("layout", name(LayoutId::Wide))
                .arg("place", TextArg::Data("Work".to_owned()))
        )
    );
    assert_eq!(state.focus_return(), Some(&card(LayoutId::Wide)));
}

#[test]
fn a_refused_use_leaves_the_layout_and_says_why() {
    let session = Session::new();
    let mut state = session.state();
    state.on_event(&card(LayoutId::Wide), Edit::Press);
    session.refuse_with(ChangeFailure::Rejected("no".to_owned()));

    assert!(shown_errors(&state.on_event(&use_button(), Edit::Press)).is_empty());

    assert!(node(&state, &use_button()).is_some());
    assert_eq!(refusal(&state, &page().child("error")), Some(refused("no")));
    assert_eq!(state.announcement(), None);
}

#[test]
fn moving_a_card_asks_for_the_new_order_announces_the_place_and_keeps_the_focus_on_it() {
    let session = Session::new();
    let mut state = session.state();

    let later = move_choice(&state, "later");
    assert!(shown_errors(&state.on_event(&action("move"), later)).is_empty());

    let moved = [LayoutId::Wide, LayoutId::Tall, LayoutId::Maximized];
    assert_eq!(session.sent(), vec![cycle_sent(&moved)]);
    assert_eq!(
        state.announcement(),
        Some(
            &TextRef::new(tessera_i18n::ids::UI_LAYOUTS_POSITION_CHANGED)
                .arg("layout", name(LayoutId::Tall))
                .arg("position", TextArg::Count(2))
                .arg("count", TextArg::Count(3))
        )
    );
    assert_eq!(state.focus_return(), Some(&card(LayoutId::Tall)));
    assert_eq!(rows_of(&state), vec!["wide", "tall", "maximized"]);

    // The next input replaces what was said and where the focus goes.
    state.on_event(&card(LayoutId::Wide), Edit::Press);
    assert_eq!(state.announcement(), None);
    assert_eq!(state.focus_return(), None);
}

#[test]
fn a_dropped_card_asks_for_one_new_order_and_announces_where_it_landed() {
    let session = Session::new();
    let mut state = session.state();
    let gallery = node(&state, &layouts::gallery_id(&page())).expect("the cycle");
    assert!(
        gallery.reorderable,
        "the reader drags a card onto another place"
    );

    let effects = state.page.move_layout(0, 2);
    assert!(shown_errors(&state.settle(effects)).is_empty());

    let moved = [LayoutId::Wide, LayoutId::Maximized, LayoutId::Tall];
    assert_eq!(session.sent(), vec![cycle_sent(&moved)]);
    assert_eq!(
        state.announcement(),
        Some(
            &TextRef::new(tessera_i18n::ids::UI_LAYOUTS_POSITION_CHANGED)
                .arg("layout", name(LayoutId::Tall))
                .arg("position", TextArg::Count(3))
                .arg("count", TextArg::Count(3))
        )
    );
    assert_eq!(rows_of(&state), vec!["wide", "maximized", "tall"]);
}

#[test]
fn a_move_the_session_rejects_keeps_the_order_and_puts_the_reason_under_the_gallery() {
    let session = Session::new();
    let mut state = session.state();
    session.refuse_with(ChangeFailure::Rejected("busy".to_owned()));

    let later = move_choice(&state, "later");
    assert!(shown_errors(&state.on_event(&action("move"), later)).is_empty());

    assert_eq!(
        refusal(&state, &page().child("error")),
        Some(refused("busy"))
    );
    assert_eq!(state.announcement(), None);
    assert_eq!(state.focus_return(), Some(&card(LayoutId::Tall)));
    assert_eq!(rows_of(&state), vec!["tall", "wide", "maximized"]);

    // The next accepted edit takes the line away.
    *session.refuse.borrow_mut() = None;
    let later = move_choice(&state, "later");
    state.on_event(&action("move"), later);
    assert!(node(&state, &page().child("error")).is_none());
}

#[test]
fn a_write_failure_has_no_line_and_comes_back_for_the_window() {
    let session = Session::new();
    let mut state = session.state();
    let failure = ChangeFailure::NotSaved {
        message: "disk".to_owned(),
        detail: "EIO".to_owned(),
    };
    session.refuse_with(failure.clone());

    let later = move_choice(&state, "later");
    state.on_event(&action("move"), later);
    assert_eq!(state.refusals(), [failure]);
    assert!(node(&state, &page().child("error")).is_none());
}

#[test]
fn removing_a_card_asks_for_the_cycle_without_it_and_the_next_card_takes_the_focus() {
    let session = Session::new();
    let mut state = session.state();
    state.on_event(&card(LayoutId::Wide), Edit::Press);

    assert!(shown_errors(&state.on_event(&action("remove"), Edit::Press)).is_empty());

    assert_eq!(
        session.sent(),
        vec![cycle_sent(&[LayoutId::Tall, LayoutId::Maximized])]
    );
    assert!(node(&state, &card(LayoutId::Wide)).is_none());
    assert_eq!(
        state.announcement(),
        Some(
            &TextRef::new(tessera_i18n::ids::UI_LAYOUTS_REMOVED)
                .arg("layout", name(LayoutId::Wide))
        )
    );
    assert_eq!(state.focus_return(), Some(&card(LayoutId::Maximized)));
}

#[test]
fn the_move_menu_offers_only_the_moves_that_change_the_place() {
    let session = Session::new();
    let mut state = session.state();
    assert_eq!(moves_offered(&state), ["later", "end"]);
    state.on_event(&card(LayoutId::Wide), Edit::Press);
    assert_eq!(moves_offered(&state), ["start", "earlier", "later", "end"]);
    state.on_event(&card(LayoutId::Maximized), Edit::Press);
    assert_eq!(moves_offered(&state), ["start", "earlier"]);
    assert!(
        node(&state, &action("move-earlier")).is_none()
            && node(&state, &action("move-later")).is_none(),
        "the Move menu replaces the earlier and later buttons"
    );
}

#[test]
fn the_move_menu_sends_the_card_to_either_end() {
    let session = Session::new();
    let mut state = session.state();
    let end = move_choice(&state, "end");
    state.on_event(&action("move"), end);
    assert_eq!(
        session.sent(),
        vec![cycle_sent(&[
            LayoutId::Wide,
            LayoutId::Maximized,
            LayoutId::Tall
        ])]
    );
    let start = move_choice(&state, "start");
    state.on_event(&action("move"), start);
    assert_eq!(rows_of(&state), vec!["tall", "wide", "maximized"]);
    assert_eq!(state.focus_return(), Some(&card(LayoutId::Tall)));
}

#[test]
fn a_dropped_row_moves_to_its_new_place_and_a_stale_place_asks_nothing() {
    let session = Session::new();
    let mut state = session.state();

    let dropped = state.move_layout(2, 0);
    assert!(shown_errors(&state.settle(dropped)).is_empty());
    assert_eq!(
        session.sent(),
        vec![cycle_sent(&[
            LayoutId::Maximized,
            LayoutId::Tall,
            LayoutId::Wide
        ])]
    );
    assert_eq!(
        state.announcement(),
        Some(
            &TextRef::new(tessera_i18n::ids::UI_LAYOUTS_POSITION_CHANGED)
                .arg("layout", name(LayoutId::Maximized))
                .arg("position", TextArg::Count(1))
                .arg("count", TextArg::Count(3))
        )
    );
    assert_eq!(state.focus_return(), Some(&card(LayoutId::Maximized)));

    for (from, to) in [(1, 1), (3, 0), (0, 7)] {
        let effects = state.move_layout(from, to);
        state.settle(effects);
    }
    assert_eq!(session.sent().len(), 1, "no move asks for a cycle");
    assert_eq!(rows_of(&state), vec!["maximized", "tall", "wide"]);
}

#[rstest]
#[case::menu(false)]
#[case::keyboard(true)]
fn a_second_layout_move_waits_for_the_first_answer(#[case] keyboard: bool) {
    use tessera_ui::preferences::pages::driver::PreferencesPage;

    let session = Session::new();
    let mut state = session.state();
    let later = move_choice(&state, "later");
    let press = |page: &mut LayoutsPageState<Plain>| {
        if keyboard {
            page.move_item_by_key(0, 1)
        } else {
            page.on_event(&action("move"), later.clone())
        }
    };
    let first = press(&mut state.page);
    let second = press(&mut state.page);
    assert!(
        !second
            .iter()
            .any(|effect| matches!(effect, PageEffect::Submit(_))),
        "{second:?}"
    );
    assert!(shown_errors(&state.settle(first)).is_empty());
    assert_eq!(
        session.sent(),
        vec![
            cycle_sent(&[LayoutId::Wide, LayoutId::Tall, LayoutId::Maximized]),
            cycle_sent(&[LayoutId::Wide, LayoutId::Maximized, LayoutId::Tall]),
        ]
    );
    assert_eq!(state.focus_return(), Some(&card(LayoutId::Tall)));
}

#[test]
fn the_opposite_key_before_the_answer_takes_the_layout_back() {
    use tessera_ui::preferences::OrderArrow;
    use tessera_ui::preferences::pages::driver::PreferencesPage;

    let session = Session::new();
    let mut state = session.state();
    let first = card(LayoutId::Tall);
    assert_eq!(state.page.reorder(&first, OrderArrow::Up), None);
    let mut press = |arrow| {
        let (from, to) = state.page.reorder(&first, arrow).expect("a layout");
        state.page.move_item_by_key(from, to)
    };
    let there = press(OrderArrow::Down);
    let back = press(OrderArrow::Up);
    assert!(
        !back
            .iter()
            .any(|effect| matches!(effect, PageEffect::Submit(_))),
        "{back:?}"
    );
    assert!(shown_errors(&state.settle(there)).is_empty());
    assert_eq!(
        session.sent(),
        vec![
            cycle_sent(&[LayoutId::Wide, LayoutId::Tall, LayoutId::Maximized]),
            cycle_sent(&[LayoutId::Tall, LayoutId::Wide, LayoutId::Maximized]),
        ]
    );
}

#[test]
fn a_control_the_tree_does_not_offer_asks_nothing() {
    let session = Session::new();
    let mut state = session.state();
    assert!(shown_errors(&state.on_event(&page().child("nowhere"), Edit::Press)).is_empty());
    assert!(shown_errors(&state.on_event(&action("move"), Edit::Choice(9))).is_empty());
    assert!(session.sent().is_empty());
}

#[test]
fn the_add_row_asks_the_window_for_the_sheet_and_the_layout_it_answers_joins_the_cycle() {
    let session = Session::new();
    let mut state = session.state();
    let outside = LAYOUT_ENTRIES
        .iter()
        .map(|entry| entry.id)
        .find(|id| !CYCLE.contains(id))
        .expect("a layout outside the cycle");

    assert!(shown_errors(&state.on_event(&layouts::add_id(&page()), Edit::Press)).is_empty());

    let Some(DialogRequest::AddToCycle {
        outside: offered, ..
    }) = state.dialog_request()
    else {
        panic!("the sheet is asked for");
    };
    assert_eq!(offered.len(), LAYOUT_ENTRIES.len() - CYCLE.len());
    assert!(offered.contains(&outside) && offered.iter().all(|id| !CYCLE.contains(id)));
    assert!(
        session.sent().is_empty(),
        "nothing changes until a card is pressed"
    );

    let effects = state.add_layout(outside);
    assert!(shown_errors(&state.settle(effects)).is_empty());

    let mut grown = CYCLE.to_vec();
    grown.push(outside);
    assert_eq!(session.sent(), vec![cycle_sent(&grown)]);
    assert_eq!(
        state.announcement(),
        Some(&TextRef::new(tessera_i18n::ids::UI_LAYOUTS_ADDED).arg("name", name(outside)))
    );
    assert_eq!(state.focus_return(), Some(&card(outside)));
    assert!(node(&state, &card(outside)).is_some());
    assert_eq!(state.dialog_request(), None);
}

#[test]
fn a_cell_of_the_table_sets_the_layout_of_its_area_on_its_monitor() {
    let session = Session::new();
    let mut state = session.state();
    let table = layouts::table_id(&page().child("where"));
    let cell = layouts::cell_id(&table, "workspaces.row.1", Some("Right"));
    let index = option_of(&state, &cell, LayoutId::Maximized);

    assert!(shown_errors(&state.on_event(&cell, Edit::Choice(index))).is_empty());

    assert_eq!(
        session.sent(),
        vec![PreferencesChange::SetWorkspaceOutputLayout {
            workspace: 1,
            output: "Right".to_owned(),
            layout: LayoutId::Maximized,
        }]
    );
    assert_eq!(node(&state, &cell).expect("the cell").selected, Some(index));
    let other = layouts::cell_id(&table, "workspaces.row.1", Some("Left"));
    assert_ne!(
        node(&state, &other).expect("the cell").selected,
        Some(index),
        "only that monitor changed"
    );
}

#[test]
fn a_cell_without_areas_or_monitors_selects_the_layout_in_use() {
    let session = Session::new();
    session.edit(|model| {
        model.per_workspace_layouts = false;
        model.arrangement = ArrangementChoice::Shared;
    });
    let mut state = session.state();
    let table = layouts::table_id(&page().child("where"));
    let cell = layouts::cell_id(&table, ControlId::TilingLayout.id(), None);
    let index = option_of(&state, &cell, LayoutId::Wide);

    assert!(shown_errors(&state.on_event(&cell, Edit::Choice(index))).is_empty());

    assert_eq!(
        session.sent(),
        vec![PreferencesChange::SelectLayout(LayoutId::Wide)]
    );
}

#[test]
fn a_rejected_cell_puts_the_reason_under_the_table_and_not_the_gallery() {
    let session = Session::new();
    let mut state = session.state();
    let table = layouts::table_id(&page().child("where"));
    let cell = layouts::cell_id(&table, "workspaces.row.0", Some("Left"));
    let index = option_of(&state, &cell, LayoutId::Maximized);
    session.refuse_with(ChangeFailure::NeedsPermission("allow it".to_owned()));

    assert!(shown_errors(&state.on_event(&cell, Edit::Choice(index))).is_empty());

    assert_eq!(
        refusal(&state, &page().child("where").child("error")),
        Some(refused("allow it"))
    );
    assert!(node(&state, &page().child("error")).is_none());
}

#[test]
fn the_two_switches_of_where_to_use_change_the_memory_and_the_arrangement() {
    let session = Session::new();
    let mut state = session.state();
    let switch = |control: ControlId| {
        page()
            .child("where")
            .child("form")
            .keyed("row", control.id())
            .child("control")
    };

    assert!(
        shown_errors(&state.on_event(&switch(ControlId::Arrangement), Edit::Toggle(false)))
            .is_empty()
    );
    assert!(
        shown_errors(&state.on_event(&switch(ControlId::PerWorkspaceLayouts), Edit::Toggle(false)))
            .is_empty()
    );

    assert_eq!(
        session.sent(),
        vec![
            PreferencesChange::SetArrangement(ArrangementChoice::Shared),
            PreferencesChange::SetPerWorkspaceLayouts(false),
        ]
    );
    let table = layouts::table_id(&page().child("where"));
    let rows = node(&state, &table).expect("the table").children.len();
    assert_eq!(rows, 1, "one row for every area once areas share a layout");
}

#[test]
fn a_main_pane_value_goes_to_the_session_and_one_out_of_range_says_why_in_its_row() {
    let session = Session::new();
    let mut state = session.state();
    let count = count_row().child("control");

    assert!(shown_errors(&state.on_event(&count, Edit::Number(3))).is_empty());
    assert_eq!(session.sent(), vec![PreferencesChange::SetMainPaneCount(3)]);
    let NodeState::Number(number) = &node(&state, &count).expect("the count").state else {
        panic!("a number");
    };
    assert_eq!(number.value, 3);

    assert!(shown_errors(&state.on_event(&count, Edit::Number(0))).is_empty());
    assert_eq!(session.sent().len(), 1, "the session is not asked");
    let line = count_row().child("reason");
    let reason = why(&state).expect("the reason");
    assert!(reason.id.starts_with("error-ui-"), "{reason:?}");
    let described = |state: &LayoutsPageState<Plain>| {
        node(state, &count).expect("the count").described_by.clone()
    };
    assert_eq!(described(&state), std::slice::from_ref(&line));

    state.on_event(&count, Edit::Number(2));
    assert_eq!(why(&state), None, "the next number ends it");
}

#[test]
fn a_number_of_main_windows_without_room_names_the_monitor_only_among_several() {
    let count = count_row().child("control");
    let said = |monitors: &[&str]| {
        let session = Session::new();
        session.edit(|model| {
            model.layout_suggestions = monitors
                .iter()
                .map(|name| tessera_ui::preferences::LayoutSuggestionRow {
                    output: (*name).to_owned(),
                    name: (*name).to_owned(),
                    class: tessera_core::layout::OutputClass::Standard,
                    width_mm: 600,
                    measured: true,
                    layout: None,
                })
                .collect();
        });
        let mut state = session.state();
        session.refuse_with(ChangeFailure::NoRoom {
            message: "no room".to_owned(),
            output: "DP-2".to_owned(),
        });
        let effects = state.on_event(&count, Edit::Number(2));
        assert!(effects.contains(&PageEffect::RefreshControl(count.clone())));
        let field = node(&state, &count).expect("the count field");
        let NodeState::Number(number) = &field.state else {
            panic!("the count is a number");
        };
        assert_eq!(number.value, 1, "a refusal restores the count in use");
        assert_eq!(number.shown_text(), "1", "the box shows the restored count");
        let reason = count_row().child("reason");
        assert_eq!(field.described_by, std::slice::from_ref(&reason));
        assert!(
            node(&state, &page().child("error")).is_none(),
            "said once, in the row"
        );
        why(&state).expect("the reason")
    };

    assert_eq!(
        said(&["DP-1", "DP-2"]),
        TextRef::new(tessera_i18n::ids::UI_LAYOUTS_COUNT_NO_ROOM_ON)
            .arg("count", TextArg::Count(2))
            .arg("output", TextArg::Data("DP-2".to_owned()))
    );
    assert_eq!(
        said(&["DP-2"]),
        TextRef::new(tessera_i18n::ids::UI_LAYOUTS_COUNT_NO_ROOM).arg("count", TextArg::Count(2))
    );
}

#[test]
fn the_main_area_controls_sit_in_the_detail_card() {
    let session = Session::new();
    let state = session.state();
    let card = detail();
    for control in [ControlId::MainPaneCount, ControlId::MainPaneRatio] {
        let id = card.child("main-area").keyed("row", control.id());
        let found = node(&state, &id).expect("the main-area control");
        assert!(found.id.is_under(&card), "{control:?} is in the card shown");
    }
}

/// The slider of the size stops at its steps. A key goes to the next step that way, whether its
/// library adds one (`WinUI`) or a whole step to the value. A knob that did not move changes
/// nothing, so a size between or outside the steps is not rounded.
#[rstest]
#[case::a_drag_to_a_step(50, 60, Some(60))]
#[case::a_drag_past_a_step(57, 70, Some(70))]
#[case::a_key_adds_one(50, 51, Some(60))]
#[case::a_key_takes_one(50, 49, Some(40))]
#[case::between_two_a_key_adds_one(57, 58, Some(60))]
#[case::between_two_a_key_takes_one(57, 56, Some(50))]
#[case::between_two_a_key_adds_a_step(57, 67, Some(60))]
#[case::between_two_a_key_takes_a_step(57, 47, Some(50))]
#[case::low_between_two_a_key_adds_a_step(53, 63, Some(60))]
#[case::low_between_two_a_key_takes_a_step(53, 43, Some(50))]
#[case::half_way_a_key_adds_a_step(55, 65, Some(60))]
#[case::a_click_far_away_below_a_step(57, 38, Some(40))]
#[case::a_click_far_away_above_a_step(57, 43, Some(40))]
#[case::at_its_own(50, 50, None)]
#[case::an_own_size_stays(57, 57, None)]
#[case::past_the_track_a_key_takes_one(80, 69, Some(70))]
#[case::past_the_track_a_drag(80, 60, Some(60))]
#[case::the_knob_rests_at_the_end(80, 70, None)]
#[case::before_the_track_a_key_adds_one(20, 31, Some(30))]
#[case::before_the_track(20, 40, Some(40))]
#[case::the_knob_rests_at_the_start(20, 30, None)]
fn the_size_of_the_main_pane_stops_at_its_steps(
    #[case] now: u32,
    #[case] knob: u32,
    #[case] asked: Option<u32>,
) {
    let session = Session::new();
    session.edit(|model| model.main_pane_ratio_percent = now);
    let mut state = session.state();
    let id = detail()
        .child("main-area")
        .keyed("row", ControlId::MainPaneRatio.id());

    let effects = state.on_event(&id, Edit::Number(knob));

    let sizes: Vec<_> = session
        .sent()
        .iter()
        .filter_map(|change| match change {
            PreferencesChange::SetMainPaneRatio(size) => Some(*size),
            PreferencesChange::OnOutput { change, .. } => match **change {
                PreferencesChange::SetMainPaneRatio(size) => Some(size),
                _ => None,
            },
            _ => None,
        })
        .collect();
    assert_eq!(sizes, Vec::from_iter(asked));
    assert_eq!(
        effects.contains(&PageEffect::RefreshControl(id)),
        asked.is_none()
    );
}

/// The slider shows the size as it is and says it to a screen reader, on a step or not. One of the
/// numbers under it stands out when the size is that step.
#[rstest]
#[case::on_a_step(50, Some("50"))]
#[case::between_two(57, None)]
#[case::past_the_track(80, None)]
fn the_slider_of_the_size_shows_and_says_the_exact_value(
    #[case] size: u32,
    #[case] strong: Option<&str>,
) {
    let session = Session::new();
    session.edit(|model| model.main_pane_ratio_percent = size);
    let state = session.state();
    let id = detail()
        .child("main-area")
        .keyed("row", ControlId::MainPaneRatio.id());
    let slider = node(&state, &id).expect("the size");
    let NodeState::Number(number) = &slider.state else {
        panic!("the size is a number: {:?}", slider.state)
    };

    assert_eq!(number.shown_text(), size.to_string());
    assert_eq!((number.low, number.high, number.step), (30, 70, 10));
    let localizer = tessera_i18n::Localizer::with_locale("en");
    let value = slider.value_text.as_ref().expect("a value to say");
    let plain: String = value
        .resolve(&localizer)
        .chars()
        .filter(|c| !matches!(c, '\u{2068}' | '\u{2069}'))
        .collect();
    assert_eq!(plain, format!("{size} %"));

    let steps = node(
        &state,
        &detail().child("main-area").child("main-pane-steps"),
    )
    .expect("the numbers under the slider");
    let text = |step: &TreeNode| step.text.as_ref().expect("a number").resolve(&localizer);
    assert_eq!(
        steps.children.iter().map(text).collect::<Vec<_>>(),
        layouts::MAIN_PANE_SIZES.map(|step| step.to_string())
    );
    let bold: Vec<_> = steps
        .children
        .iter()
        .filter(|step| step.layout.weight == Weight::Semibold)
        .map(text)
        .collect();
    assert_eq!(bold, Vec::from_iter(strong.map(str::to_owned)));
}

/// The resize step is a number field beside its title, as the prototype draws it (`number()`
/// in `.list.form`): a box alone with its unit, the row kept on one line.
#[test]
fn the_resize_step_is_a_number_field_beside_its_title_in_the_detail_card() {
    let session = Session::new();
    let state = session.state();
    let row = detail()
        .child("main-area")
        .child("step")
        .keyed("row", ControlId::ResizeInterval.id());
    let found = node(&state, &row).expect("the resize step row");
    assert_eq!(
        (found.layout.axis, found.layout.wrap, found.layout.compact),
        (Axis::Horizontal, false, Compact::Keep)
    );
    let field = node(&state, &row.child("control")).expect("the resize step field");
    assert_eq!(field.kind, NodeKind::Number);
    assert!(field.box_only, "the step shows its box alone");
    let NodeState::Number(number) = &field.state else {
        panic!("the step holds a number: {:?}", field.state)
    };
    assert_eq!((number.value, number.low, number.high), (5, 1, 100));
}

/// The card of the resize step is a card of rows: the row pads itself (`.row`), and the card
/// adds no padding of its own around it, which would widen the detail card past its column.
#[test]
fn the_resize_step_card_leaves_the_padding_to_its_row() {
    let session = Session::new();
    let state = session.state();
    let card = detail().child("main-area").child("step");
    let layout = node(&state, &card).expect("the resize step card").layout;
    assert_eq!((layout.pad, layout.gap), (None, None));
}

/// The resize step is a card of its own under the controls of the main pane, in the card shown;
/// the page holds no main-pane group of its own.
#[test]
fn the_resize_step_sits_under_the_main_area_controls_of_the_detail_card() {
    let session = Session::new();
    let state = session.state();
    let knobs = detail().child("main-area");
    let step = knobs.child("step");
    let row = step.keyed("row", ControlId::ResizeInterval.id());
    assert!(node(&state, &row).is_some(), "the resize step row");
    let main_area = node(&state, &knobs).expect("the main-area controls");
    assert_eq!(
        main_area.children.last().map(|child| child.id.clone()),
        Some(step.clone()),
        "the step card ends the main-area controls"
    );
    assert_eq!(
        node(&state, &step).expect("the step card").kind,
        NodeKind::Card
    );
    assert!(
        node(&state, &page().child("main-pane")).is_none(),
        "no main-pane group on the page"
    );
}

#[test]
fn escape_drops_the_text_typed_in_a_box_of_the_section_and_asks_the_session_nothing() {
    let session = Session::new();
    let mut state = session.state();
    let width = state
        .tree()
        .nodes()
        .find(|node| node.kind == NodeKind::Number && node.id.key("row") == Some(WIDTH))
        .expect("the page holds the settings of the section")
        .id
        .clone();
    let draft = |state: &LayoutsPageState<_>| {
        let NodeState::Number(number) = &node(state, &width).expect("the box").state else {
            panic!("a number");
        };
        number.draft.clone()
    };

    assert!(shown_errors(&state.on_event(&width, Edit::Text("zz".into()))).is_empty());
    assert_eq!(
        draft(&state).as_deref(),
        Some("zz"),
        "the box keeps what was typed"
    );

    assert_eq!(
        state.on_escape(),
        tessera_ui::preferences::pages::state::Escape::Refresh(width.clone())
    );
    assert_eq!(
        draft(&state),
        None,
        "the box shows the confirmed value again"
    );
    assert!(session.sent().is_empty());
    assert_eq!(
        state.on_escape(),
        tessera_ui::preferences::pages::state::Escape::Pass,
        "no draft, nothing to refresh"
    );
}

#[test]
fn a_setting_of_the_section_lands_in_the_generic_rows() {
    let session = Session::new();
    let mut state = session.state();
    let width = state
        .tree()
        .nodes()
        .find(|node| node.kind == NodeKind::Number && node.id.key("row") == Some(WIDTH))
        .expect("the page holds the settings of the section")
        .clone();
    let NodeState::Number(number) = &width.state else {
        panic!("a number");
    };

    assert!(shown_errors(&state.on_event(&width.id, Edit::Number(number.value + 1))).is_empty());

    assert_eq!(
        session.sent(),
        vec![PreferencesChange::SetWindowMinimumWidth(number.value + 1)]
    );
}

#[test]
fn the_session_changing_on_its_own_redraws_and_keeps_the_card_shown() {
    let session = Session::new();
    let mut state = session.state();
    state.on_event(&card(LayoutId::Wide), Edit::Press);

    session.edit(|model| model.selected_layout = LayoutId::Wide);
    state.session_changed();

    assert!(node(&state, &use_button()).is_none());
    assert_eq!(
        node(&state, &card(LayoutId::Wide)).expect("a card").state,
        NodeState::Checked(true)
    );
}

#[test]
fn a_new_language_keeps_the_cycle_the_card_shown_and_the_refusal() {
    let session = Session::new();
    let mut state = session.state();
    state.on_event(&card(LayoutId::Wide), Edit::Press);
    session.refuse_with(ChangeFailure::Rejected("no".to_owned()));
    let earlier = move_choice(&state, "earlier");
    state.on_event(&action("move"), earlier);
    let in_use = |state: &LayoutsPageState<Plain>| {
        node(state, &card(LayoutId::Tall).child("copy").child("in-use"))
            .and_then(|line| line.text.clone())
    };
    assert_eq!(
        in_use(&state),
        CycleState::new(&session.model(), &Localizer::with_locale("en"))
            .in_use_text(LayoutId::Tall),
        "an area and its monitor name where a layout is in use"
    );
    let before = state.tree().clone();

    state.set_localizer(Rc::new(Localizer::with_locale("pt-BR")));

    assert_eq!(
        node(&state, &card(LayoutId::Wide)).expect("a row").state,
        NodeState::Checked(true),
        "the card shown stays"
    );
    assert_eq!(
        node(&state, &page().child("error")),
        before.get(&page().child("error")),
        "the refusal stays"
    );
    assert_eq!(rows_of(&state), ["tall", "wide", "maximized"]);
    assert_eq!(session.model().layouts.active_cycle, CYCLE.to_vec());
    let wide = card(LayoutId::Wide).child("copy").child("in-use");
    assert_eq!(
        node(&state, &wide).and_then(|line| line.text.clone()),
        CycleState::new(&session.model(), &Localizer::with_locale("pt-BR"))
            .in_use_text(LayoutId::Wide),
        "the places the page names are in the new language"
    );
}

#[test]
fn a_cycle_the_session_changed_from_outside_shows_after_a_refresh() {
    let session = Session::new();
    let mut state = session.state();
    state.on_event(&card(LayoutId::Wide), Edit::Press);

    session.edit(|model| model.layouts.active_cycle = vec![LayoutId::Tall, LayoutId::Maximized]);
    state.session_changed();

    assert!(
        node(&state, &card(LayoutId::Wide)).is_none(),
        "left with the cycle"
    );
    assert!(node(&state, &card(LayoutId::Maximized)).is_some());
    let shown: Vec<_> = state
        .tree()
        .nodes()
        .filter(|node| node.id.key("card").is_some() && node.state == NodeState::Checked(true))
        .collect();
    assert_eq!(shown.len(), 1, "a card of the new cycle is the one shown");
}

#[test]
fn the_pill_follows_the_card_shown() {
    let session = Session::new();
    let mut state = session.state();
    let pill = |state: &LayoutsPageState<Plain>| {
        node(
            state,
            &detail().child("head").child("heading").child("badge"),
        )
        .and_then(|pill| pill.text.clone())
    };
    assert_eq!(
        pill(&state),
        Some(
            TextRef::new(tessera_i18n::ids::UI_LAYOUTS_IN_USE_IN)
                .arg("areas", TextArg::Data("Work".to_owned()))
        )
    );

    state.on_event(&card(LayoutId::Wide), Edit::Press);

    assert_eq!(
        pill(&state),
        None,
        "Wide is used in the other area, not the one the reader is in"
    );
}

/// Every enabled control under `node`, in the order of the tree.
fn controls<'a>(node: &'a TreeNode, out: &mut Vec<&'a TreeNode>) {
    let acts = matches!(
        node.kind,
        NodeKind::Button
            | NodeKind::Chip
            | NodeKind::Switch
            | NodeKind::Radio
            | NodeKind::Choice
            | NodeKind::Number
            | NodeKind::Link
    ) || (node.kind == NodeKind::ListRow && node.id.key("card").is_some());
    if acts && node.enabled {
        out.push(node);
    }
    for child in &node.children {
        controls(child, out);
    }
}

/// A control the page declares and `dispatch` does not handle is dropped in silence, so each one
/// is used here on a fresh page: it changes the page, asks the session or opens something.
#[rstest::rstest]
#[case::with_pro(true)]
#[case::without_pro(false)]
fn no_enabled_control_of_the_page_is_without_an_effect(#[case] custom_layouts: bool) {
    let fresh = || {
        let session = Session::new();
        session.edit(|model| {
            model.features = custom_layouts
                .then_some(tessera_ui::extension::Feature::CUSTOM_LAYOUTS)
                .into_iter()
                .collect()
        });
        session
    };
    let root = fresh().state();
    let mut declared = Vec::new();
    controls(node(&root, &page()).expect("the page"), &mut declared);
    assert!(declared.len() > 10, "{}", declared.len());

    let mut dead = Vec::new();
    for control in declared {
        let input = match (&control.state, control.kind) {
            (NodeState::Number(number), _) if number.value < number.high => {
                Edit::Number(number.value + 1)
            }
            (NodeState::Number(number), _) => Edit::Number(number.low),
            (NodeState::Checked(on), NodeKind::Switch) => Edit::Toggle(!on),
            // What is chosen already changes nothing.
            (NodeState::Checked(true), _) => continue,
            (_, NodeKind::Radio) => Edit::Toggle(true),
            (_, NodeKind::Choice) => Edit::Choice(usize::from(control.selected == Some(0))),
            _ => Edit::Press,
        };
        let session = fresh();
        let mut state = session.state();
        let before = format!("{:?}", state.tree());
        let opened = state
            .on_event(&control.id, input)
            .iter()
            .any(|effect| matches!(effect, PageEffect::Navigate(_)));
        if !opened
            && session.sent().is_empty()
            && state.dialog_request().is_none()
            && state.copy_request().is_none()
            && format!("{:?}", state.tree()) == before
        {
            dead.push(control.id.to_string());
        }
    }
    assert_eq!(dead, Vec::<String>::new());
}
