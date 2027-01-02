// SPDX-License-Identifier: GPL-3.0-or-later

use super::super::{PaneEvent, Shared, State, update};
use super::*;
use crate::surface_draw::{Item, Semantics, Style};
use tessera_ui::toolkit::component::{NumberState, Role};
use tessera_ui::toolkit::id::Surface;
use tessera_ui_test_support::assert_eq;

fn count() -> NodeId {
    NodeId::root(Surface::Preferences).child("count")
}

fn stepper(value: u32) -> Item {
    let number = NumberState {
        value,
        low: 1,
        high: 4,
        step: 1,
        draft: None,
    };
    Item {
        id: count(),
        frame: (0, 0, 136, 30),
        widget: Widget::Stepper {
            text: number.shown_text(),
            number,
        },
        enabled: true,
        style: Style::default(),
        semantics: Semantics {
            role: Some(Role::SpinButton),
            ..Semantics::default()
        },
    }
}

/// A window that shows a stepper at 2, and what it reports after `messages`.
fn after(messages: impl FnOnce(window::Id) -> Vec<Message>) -> (State, window::Id, Vec<PaneEvent>) {
    let shared = Shared::new();
    let mut state = State::default();
    let size = iced::Size::new(400.0, 300.0);
    state.panes.show(1, None, size, false, vec![stepper(2)]);
    let window = window::Id::unique();
    state.panes.opened(1, window);
    for message in messages(window) {
        let _ = update(&mut state, message, &shared);
    }
    let events = shared.take_events().into_iter().collect();
    (state, window, events)
}

fn shown(state: &State) -> &str {
    state.panes.scenes[&1]
        .typed_in(&count())
        .expect("the stepper")
}

fn typing(text: &str) -> impl FnOnce(window::Id) -> Vec<Message> {
    move |window| vec![Message::Typing(window, count(), text.to_owned())]
}

#[test]
fn a_text_in_the_box_does_not_count_and_survives_a_repaint() {
    let (mut state, _, events) = after(typing("3"));
    assert!(events.is_empty(), "nothing reaches the core: {events:?}");
    assert_eq!(shown(&state), "3");
    let size = iced::Size::new(400.0, 300.0);
    state.panes.show(1, None, size, true, vec![stepper(2)]);
    assert_eq!(shown(&state), "3", "a repaint keeps the text");
}

#[test]
fn escape_brings_the_number_in_use_back_and_the_page_does_not_hear_it() {
    let (state, _, events) = after(|window| {
        let mut messages = typing("3")(window);
        messages.push(Message::Escape);
        messages
    });
    assert!(events.is_empty(), "{events:?}");
    assert_eq!(shown(&state), "2");
    let (_, _, events) = after(|_| vec![Message::Escape]);
    assert!(
        matches!(events.as_slice(), [PaneEvent::Escape]),
        "with nothing typed Escape is the page's: {events:?}"
    );
}

#[test]
fn a_step_starts_from_the_text_and_ends_where_the_core_says() {
    for (text, by, starts) in [("3", -1, true), ("4", 1, false), ("1", -1, false)] {
        let (state, _, _) = after(typing(text));
        let msg = state.panes.scenes[&1].step_box(&count(), by);
        let step = IcedInput::Step {
            by,
            typed: text.to_owned(),
        };
        assert_eq!(
            msg,
            starts.then(|| Msg(count(), step)),
            "{by} from {text:?}"
        );
    }
}

#[test]
fn a_change_that_counts_empties_the_box_before_the_focus_leaves_it() {
    let step = IcedInput::Step {
        by: -1,
        typed: "3".to_owned(),
    };
    let (state, _, events) = after(|window| {
        let mut messages = typing("3")(window);
        messages.push(Message::Control(window, Msg(count(), step.clone())));
        messages.push(Message::EntryFocus(window, None));
        messages
    });
    assert!(
        matches!(events.as_slice(), [PaneEvent::Control(Msg(_, sent))] if *sent == step),
        "one change, not two: {events:?}"
    );
    assert_eq!(
        shown(&state),
        "2",
        "the number in use until the core answers"
    );
    assert!(state.panes.scenes[&1].typed.is_none());
}

#[test]
fn a_typed_field_commit_reaches_the_core_once_before_focus_loss() {
    let typed = IcedInput::Text("3".to_owned());
    let (state, _, events) = after(|window| {
        let mut messages = typing("3")(window);
        messages.push(Message::Control(window, Msg(count(), typed.clone())));
        messages.push(Message::EntryFocus(window, None));
        messages
    });
    assert!(
        matches!(events.as_slice(), [PaneEvent::Control(Msg(id, sent))] if *id == count() && *sent == typed),
        "submit plus focus loss forwards one typed value: {events:?}"
    );
    assert!(state.panes.scenes[&1].typed.is_none());
    assert_eq!(
        shown(&state),
        "2",
        "the in-use number remains until answered"
    );
}
