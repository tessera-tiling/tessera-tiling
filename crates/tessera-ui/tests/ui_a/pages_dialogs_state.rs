// SPDX-License-Identifier: GPL-3.0-or-later
//! The state of the secondary surfaces of the Preferences window: which one is open, what each
//! event does to it and what it hands back, one test per transition.

use tessera_core::layout::LayoutId;
use tessera_ui::integration::{
    FlowRefusal, IntegrationAction, IntegrationKind, IntegrationState, IntegrationStatus,
};
use tessera_ui::preferences::edit::Edit;
use tessera_ui::preferences::pages::cards;
use tessera_ui::preferences::pages::dialogs::{
    DialogRefusal, DialogRequest, DialogResult, DialogsState, question_id, sheet_id, window_id,
};
use tessera_ui::preferences::{PreferencesChange, layout_entry};
use tessera_ui::toolkit::component::NodeKind;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::id::NodeId;

fn dialogs() -> DialogsState {
    DialogsState::new()
}
fn status(state: IntegrationState) -> IntegrationStatus {
    IntegrationStatus {
        kind: IntegrationKind::new(
            tessera_i18n::ids::UI_INTEGRATION_GNOME_TITLE,
            tessera_i18n::ids::UI_INTEGRATION_GNOME_DESCRIPTION,
            tessera_i18n::ids::UI_SECTION_INTEGRATION,
        ),
        state,
        location: "/home/reader/.local/share/gnome-shell/extensions/tessera".to_owned(),
    }
}

fn consent(action: IntegrationAction, state: IntegrationState) -> DialogRequest {
    DialogRequest::Consent {
        action,
        status: status(state),
    }
}

fn add() -> DialogRequest {
    DialogRequest::AddToCycle {
        custom: false,
        outside: vec![LayoutId::Grid, LayoutId::Bsp],
        drawn: Box::new(DrawnValues::DEFAULT),
    }
}

fn reset_id() -> NodeId {
    question_id(&window_id(), "reset-layouts")
}

fn consent_id() -> NodeId {
    question_id(&window_id(), "consent")
}

fn add_id() -> NodeId {
    sheet_id(&window_id(), "add-to-cycle")
}

fn root_of(state: &DialogsState) -> Option<NodeId> {
    state.tree().map(|tree| tree.root().id.clone())
}

fn press(state: &mut DialogsState, node: &NodeId) -> DialogResult {
    state.on_event(node, Edit::Press)
}

#[test]
fn nothing_is_open_at_first() {
    let state = dialogs();
    assert!(!state.is_open());
    assert!(state.tree().is_none());
}

#[test]
fn opening_a_request_shows_its_node_and_is_open() {
    let mut state = dialogs();
    state.open(DialogRequest::ResetLayouts).expect("opens");
    assert!(state.is_open());
    assert_eq!(root_of(&state), Some(reset_id()));
    assert_eq!(state.tree().unwrap().root().kind, NodeKind::Question);

    let mut state = dialogs();
    state.open(add()).expect("opens");
    assert_eq!(root_of(&state), Some(add_id()));
    assert_eq!(state.tree().unwrap().root().kind, NodeKind::Sheet);
}

#[test]
fn a_second_open_is_refused_and_changes_nothing() {
    let mut state = dialogs();
    state.open(DialogRequest::ResetLayouts).expect("opens");

    let refused = state.open(add());

    assert_eq!(refused, Err(DialogRefusal::Busy));
    assert_eq!(root_of(&state), Some(reset_id()), "the first stays open");
}

#[test]
fn a_refused_open_leaves_every_flow_idle() {
    let mut state = dialogs();
    state.open(DialogRequest::ResetLayouts).expect("opens");
    assert_eq!(
        state.open(consent(
            IntegrationAction::Install,
            IntegrationState::Absent
        )),
        Err(DialogRefusal::Busy)
    );
    press(&mut state, &reset_id().child("cancel"));
    state
        .open(consent(
            IntegrationAction::Install,
            IntegrationState::Absent,
        ))
        .expect("the flow was not left asking by the refused open");
    assert_eq!(root_of(&state), Some(consent_id()));
}

#[test]
fn cancel_closes_the_question_and_changes_nothing() {
    let mut state = dialogs();
    state.open(DialogRequest::ResetLayouts).expect("opens");

    let result = press(&mut state, &reset_id().child("cancel"));

    assert!(matches!(result, DialogResult::Closed));
    assert!(!state.is_open());
    assert!(state.tree().is_none());
}

#[test]
fn close_closes_the_sheet_and_adds_nothing() {
    let mut state = dialogs();
    state.open(add()).expect("opens");

    let result = press(&mut state, &add_id().child("close"));

    assert!(matches!(result, DialogResult::Closed));
    assert!(!state.is_open());
}

#[test]
fn confirming_the_restore_applies_the_change_once() {
    let mut state = dialogs();
    state.open(DialogRequest::ResetLayouts).expect("opens");

    let first = press(&mut state, &reset_id().child("confirm"));
    assert!(matches!(
        first,
        DialogResult::Submit(PreferencesChange::ResetLayouts)
    ));
    assert!(!state.is_open());

    let again = press(&mut state, &reset_id().child("confirm"));
    assert!(matches!(again, DialogResult::Unchanged));
}

#[test]
fn a_confirmed_restore_is_handed_back_and_the_dialog_is_closed_whatever_the_session_says() {
    // The window sends the change and hears the session; the dialog is already gone, since
    // the user had answered, so a refusal leaves it closed and the restore can be asked again.
    let mut state = dialogs();
    state.open(DialogRequest::ResetLayouts).expect("opens");

    let result = press(&mut state, &reset_id().child("confirm"));

    assert!(matches!(
        result,
        DialogResult::Submit(PreferencesChange::ResetLayouts)
    ));
    assert!(!state.is_open());
    state
        .open(DialogRequest::ResetLayouts)
        .expect("the restore can be asked again");
}

#[test]
fn confirming_the_consent_hands_back_one_confirmed_change() {
    let mut state = dialogs();
    state
        .open(consent(
            IntegrationAction::Remove,
            IntegrationState::Installed,
        ))
        .expect("opens");

    let first = press(&mut state, &consent_id().child("confirm"));
    let DialogResult::Run(confirmed) = first else {
        panic!("the confirm runs the change: {first:?}");
    };
    assert_eq!(confirmed.action(), IntegrationAction::Remove);
    assert!(!state.is_open());

    let again = press(&mut state, &consent_id().child("confirm"));
    assert!(matches!(again, DialogResult::Unchanged));
    state
        .open(consent(
            IntegrationAction::Remove,
            IntegrationState::Installed,
        ))
        .expect("the flow is idle again");
}

#[test]
fn cancelling_the_consent_runs_nothing_and_lets_it_open_again() {
    let mut state = dialogs();
    state
        .open(consent(
            IntegrationAction::Install,
            IntegrationState::Absent,
        ))
        .expect("opens");

    let result = press(&mut state, &consent_id().child("cancel"));

    assert!(matches!(result, DialogResult::Closed));
    assert!(!state.is_open());
    state
        .open(consent(
            IntegrationAction::Install,
            IntegrationState::Absent,
        ))
        .expect("opens again");
}

#[test]
fn a_consent_the_state_does_not_offer_opens_nothing() {
    let mut state = dialogs();

    let refused = state.open(consent(IntegrationAction::Remove, IntegrationState::Absent));

    assert_eq!(refused, Err(DialogRefusal::Flow(FlowRefusal::NotOffered)));
    assert!(!state.is_open());
}

#[test]
fn pressing_a_card_hands_back_its_layout_and_closes() {
    let mut state = dialogs();
    state.open(add()).expect("opens");
    let card = cards::card_id(
        &add_id()
            .child("catalog")
            .keyed("family", "spiral-flow")
            .child("cards"),
        layout_entry(LayoutId::Bsp).action,
    );

    let result = press(&mut state, &card);

    assert!(matches!(result, DialogResult::Add(LayoutId::Bsp)));
    assert!(!state.is_open());
}

#[test]
fn an_unknown_node_or_a_text_edit_changes_nothing() {
    let mut state = dialogs();
    state.open(add()).expect("opens");
    let tree = state.tree().unwrap().clone();

    // A card of a layout that is not offered, a node of another dialog, a node the sheet
    // does not have (a question's confirm), and an edit that is no press.
    let not_offered = cards::card_id(
        &add_id()
            .child("catalog")
            .keyed("family", "main-stack")
            .child("cards"),
        layout_entry(LayoutId::Wide).action,
    );
    for node in [
        not_offered,
        reset_id().child("cancel"),
        add_id().child("confirm"),
    ] {
        let result = press(&mut state, &node);
        assert!(matches!(result, DialogResult::Unchanged), "{node}");
        assert!(state.is_open(), "{node}");
    }
    let card = cards::card_id(
        &add_id()
            .child("catalog")
            .keyed("family", "grid-columns")
            .child("cards"),
        layout_entry(LayoutId::Grid).action,
    );
    let typed = state.on_event(&card, Edit::Text("x".to_owned()));
    assert!(matches!(typed, DialogResult::Unchanged));
    assert!(state.is_open());
    assert_eq!(state.tree(), Some(&tree));
}

#[test]
fn an_event_with_nothing_open_changes_nothing() {
    let mut state = dialogs();

    let result = press(&mut state, &reset_id().child("confirm"));

    assert!(matches!(result, DialogResult::Unchanged));
}

#[test]
fn is_open_follows_every_step() {
    let mut state = dialogs();
    let mut seen = vec![state.is_open()];
    state.open(DialogRequest::ResetLayouts).expect("opens");
    seen.push(state.is_open());
    let _ = state.open(add());
    seen.push(state.is_open());
    press(&mut state, &reset_id().child("cancel"));
    seen.push(state.is_open());
    state.open(add()).expect("opens");
    seen.push(state.is_open());
    press(&mut state, &add_id().child("close"));
    seen.push(state.is_open());
    assert_eq!(seen, [false, true, true, false, true, false]);
}
