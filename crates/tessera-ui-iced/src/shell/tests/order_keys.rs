// SPDX-License-Identifier: GPL-3.0-or-later
//! Alt and an arrow in the window: the control with the keyboard asks the core for the move, and
//! what the page says of it reaches the reader.

use super::super::events::order_key;
use super::*;
use crate::preferences::{content_id, tests::host_of};
use iced::keyboard::{Modifiers, key::Named};
use std::{cell::RefCell, rc::Rc};
use tessera_ui::SectionId;
use tessera_ui::preferences::pages::rules;
use tessera_ui::preferences::{PreferencesModel, WorkspaceAssignmentRow};
use tessera_ui::toolkit::component::Role;
use tessera_ui::toolkit::event::UiEvent;

const PANE: u64 = 1;

#[test]
fn alt_and_an_arrow_move_the_rule_that_holds_the_keyboard() {
    assert_eq!(
        order_key(Named::ArrowDown, Modifiers::ALT),
        Some(OrderArrow::Down)
    );
    assert_eq!(order_key(Named::ArrowUp, Modifiers::empty()), None);
    assert_eq!(order_key(Named::Tab, Modifiers::ALT), None);

    let mut model = PreferencesModel::new(&tessera_i18n::Localizer::with_locale("en"));
    model.workspace_assignment_rows = ["firefox", "code"]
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
    let items = Rc::new(RefCell::new(Vec::new()));
    let mut host = host_of(model, Rc::clone(&items));
    host.open(SectionId::Rules);
    let areas = rules::page_id(&content_id()).child("areas").child("list");
    let first = items
        .borrow()
        .iter()
        .find(|item| item.semantics.role == Some(Role::ListItem) && item.id.is_under(&areas))
        .map(|item| item.id.clone())
        .expect("an area rule");

    let shared = Shared::new();
    let mut state = State::default();
    let window = pane_window();
    state.panes.show(
        PANE,
        None,
        size(1120., 1200.),
        false,
        items.borrow().clone(),
    );
    state.panes.opened(PANE, window);
    shared.send_pane(PaneCommand::Focus(PANE, first.clone()));
    let _ = update(&mut state, Message::Sink, &shared);
    let held = state.panes.scenes[&PANE].focus.clone();
    assert!(
        held.as_ref().is_some_and(|held| held.is_under(&first)),
        "a control of the row takes the keyboard: {held:?}"
    );

    let _ = update(&mut state, Message::Order(window, OrderArrow::Up), &shared);
    let events = shared.take_events();
    let Some(PaneEvent::Order { node, arrow }) = events.front().cloned() else {
        panic!("the keys ask for a move: {events:?}");
    };
    assert_eq!(Some(&node), held.as_ref());
    host.event(UiEvent::Reorder { node, arrow });
    let items = items.borrow();
    let said = items.iter().find(|item| {
        item.semantics.name == "Already the first rule." && item.semantics.live.is_some()
    });
    assert!(said.is_some(), "the reader hears why the rule stays");
}
