// SPDX-License-Identifier: GPL-3.0-or-later
//! A control in a card of the page keeps the value the session could not write.

use tessera_ui::preferences::pages::state::Escape;

use super::*;

fn unwritable() -> Session {
    let session = Session::new();
    session.refuse_with(ChangeFailure::NotSaved {
        message: "not saved".to_owned(),
        detail: "disk full".to_owned(),
    });
    session
}

fn number(control: ControlId) -> NodeId {
    detail().child("main-area").keyed("row", control.id())
}

fn switch(control: ControlId) -> NodeId {
    page()
        .child("where")
        .child("form")
        .keyed("row", control.id())
        .child("control")
}

fn cell(output: &str) -> NodeId {
    let table = layouts::table_id(&page().child("where"));
    layouts::cell_id(&table, "workspaces.row.1", Some(output))
}

fn value_of(state: &LayoutsPageState<Plain>, id: &NodeId) -> u32 {
    let NodeState::Number(number) = &node(state, id).expect("the number").state else {
        panic!("a number");
    };
    number.value
}

/// The layout the choice `id` shows, by the key of its option.
fn picked(state: &LayoutsPageState<Plain>, id: &NodeId) -> String {
    let choice = node(state, id).expect("the choice");
    choice.options[choice.selected.expect("a choice made")]
        .key
        .clone()
}

fn key_of(layout: LayoutId) -> &'static str {
    let entry = LAYOUT_ENTRIES.iter().find(|entry| entry.id == layout);
    entry.expect("a known layout").action
}

fn pick(state: &mut Rig<LayoutsPageState<Plain>>, id: &NodeId, layout: LayoutId) {
    let index = option_of(state, id, layout);
    state.on_event(id, Edit::Choice(index));
}

#[test]
fn an_unsaved_number_of_the_main_area_stays() {
    let mut state = unwritable().state();
    for control in [ControlId::MainPaneCount, ControlId::MainPaneRatio] {
        let id = number(control);
        let asked = value_of(&state, &id) + 1;

        state.on_event(&id, Edit::Number(asked));

        assert_eq!(value_of(&state, &id), asked, "{control:?}");
        state.session_changed();
        assert_eq!(value_of(&state, &id), asked, "{control:?}");
    }
}

#[test]
fn an_unsaved_preset_stays_on_the_control_of_the_size() {
    let mut state = unwritable().state();
    let preset = detail()
        .child("main-area")
        .child("ratio-presets")
        .keyed("chip", "33");

    state.on_event(&preset, Edit::Press);

    assert_eq!(value_of(&state, &number(ControlId::MainPaneRatio)), 33);
}

#[test]
fn an_unsaved_switch_of_where_to_use_stays() {
    let mut state = unwritable().state();
    for control in [ControlId::Arrangement, ControlId::PerWorkspaceLayouts] {
        let id = switch(control);
        assert_eq!(
            node(&state, &id).expect("on").state,
            NodeState::Checked(true)
        );

        state.on_event(&id, Edit::Toggle(false));

        let shown = &node(&state, &id).expect("the switch").state;
        assert_eq!(*shown, NodeState::Checked(false), "{control:?}");
    }
    assert!(
        node(&state, &cell("Left")).is_none(),
        "the table follows the switches the page shows"
    );
}

#[test]
fn two_unsaved_cells_of_one_area_keep_their_own_layout() {
    let mut state = unwritable().state();

    pick(&mut state, &cell("Left"), LayoutId::Tall);
    pick(&mut state, &cell("Right"), LayoutId::Maximized);

    assert_eq!(picked(&state, &cell("Left")), key_of(LayoutId::Tall));
    assert_eq!(picked(&state, &cell("Right")), key_of(LayoutId::Maximized));
}

#[test]
fn an_unsaved_cell_keeps_its_layout_when_the_cycle_changes_its_options() {
    let session = unwritable();
    let mut state = session.state();
    pick(&mut state, &cell("Right"), LayoutId::Maximized);

    session.edit(|model| model.layouts.active_cycle.reverse());
    state.session_changed();

    assert_eq!(picked(&state, &cell("Right")), key_of(LayoutId::Maximized));
}

#[test]
fn an_unsaved_cell_gives_way_only_to_a_change_of_that_cell() {
    let session = unwritable();
    let mut state = session.state();
    pick(&mut state, &cell("Left"), LayoutId::Tall);
    pick(&mut state, &cell("Right"), LayoutId::Tall);

    session.edit(|model| {
        let elsewhere = (1, "Right".to_owned(), LayoutId::Maximized);
        model.workspace_output_layouts.push(elsewhere);
    });
    state.session_changed();

    assert_eq!(picked(&state, &cell("Right")), key_of(LayoutId::Maximized));
    assert_eq!(picked(&state, &cell("Left")), key_of(LayoutId::Tall));
}

#[test]
fn an_unsaved_number_shows_only_on_the_card_that_can_change_it() {
    let mut state = unwritable().state();
    let count = number(ControlId::MainPaneCount);
    let saved = value_of(&state, &count);
    state.on_event(&count, Edit::Number(saved + 1));

    state.on_event(&card(LayoutId::Wide), Edit::Press);
    assert_eq!(value_of(&state, &count), saved, "disabled on another card");

    state.on_event(&card(LayoutId::Tall), Edit::Press);
    assert_eq!(value_of(&state, &count), saved + 1);
}

#[test]
fn a_retry_that_succeeds_shows_the_saved_value_and_keeps_no_input() {
    let session = unwritable();
    let mut state = session.state();
    let count = number(ControlId::MainPaneCount);
    let asked = value_of(&state, &count) + 1;
    state.on_event(&count, Edit::Number(asked));
    let change = PreferencesChange::SetMainPaneCount(asked);

    session.edit(|model| model.main_pane_count = asked);
    assert_eq!(
        state.change_answered(&change, &Ok(())),
        [PageEffect::Realize]
    );
    assert_eq!(value_of(&state, &count), asked);

    session.edit(|model| model.main_pane_count = asked + 1);
    state.session_changed();
    assert_eq!(
        value_of(&state, &count),
        asked + 1,
        "the kept input is gone"
    );
    assert_eq!(state.on_escape(), Escape::Pass);
}

#[test]
fn escape_drops_the_latest_input_whichever_part_of_the_page_holds_it() {
    let mut state = unwritable().state();
    let count = number(ControlId::MainPaneCount);
    let saved = value_of(&state, &count);
    let width = width_node(&state).id;
    let steps = [
        (count.clone(), Edit::Number(saved + 1)),
        (width.clone(), Edit::Text("zz".to_owned())),
        (switch(ControlId::Arrangement), Edit::Toggle(false)),
    ];
    for (id, input) in &steps {
        state.on_event(id, input.clone());
    }

    for (id, _) in steps.iter().rev() {
        assert_eq!(state.on_escape(), Escape::Refresh(id.clone()));
    }

    assert_eq!(state.on_escape(), Escape::Pass);
    assert_eq!(value_of(&state, &count), saved);
    assert_eq!(
        node(&state, &switch(ControlId::Arrangement))
            .expect("the switch")
            .state,
        NodeState::Checked(true)
    );
}
