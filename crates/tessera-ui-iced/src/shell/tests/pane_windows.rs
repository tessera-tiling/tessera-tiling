// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

/// Showing a key again repaints its window; closing or shutting down leaves none.
#[test]
fn panes_never_leak_windows() {
    let mut panes = Panes::default();
    assert!(panes.show(1, None, size(1.0, 1.0), false, vec![]).is_none());
    panes.opened(1, pane_window());
    assert!(
        panes.show(1, None, size(1.0, 1.0), true, vec![]).is_some(),
        "a repaint reuses the window"
    );
    assert!(panes.show(2, None, size(1.0, 1.0), false, vec![]).is_none());
    panes.opened(2, pane_window());
    assert_eq!(panes.windows.len(), 2);
    assert!(panes.close(1).is_some());
    assert!(panes.close(1).is_none(), "a second close is a no-op");
    assert_eq!(panes.close_all().len(), 1);
    assert!(panes.scenes.is_empty() && panes.windows.is_empty());
}

/// A dialog opens centred over its parent's last known frame, and on the screen's centre
/// while that frame is unknown; a window without a parent always opens on the centre.
#[test]
fn a_dialog_opens_centred_over_its_parent() {
    let mut panes = Panes::default();
    panes.show(1, None, size(1120.0, 800.0), false, vec![]);
    let parent = pane_window();
    panes.opened(1, parent);
    panes.show(2, Some(1), size(520.0, 420.0), false, vec![]);
    assert_eq!(
        panes.origin_for(2),
        None,
        "the parent has not reported where it is"
    );
    panes.moved(parent, iced::Point::new(100.0, 50.0));
    assert_eq!(panes.origin_for(2), Some(iced::Point::new(400.0, 240.0)));
    panes.resized(parent, size(920.0, 600.0));
    assert_eq!(panes.origin_for(2), Some(iced::Point::new(300.0, 140.0)));
    assert_eq!(panes.origin_for(1), None);
}

/// While a dialog is open its parent takes no input; the dialog's own window does, and
/// closing the dialog gives the parent its input back.
#[test]
fn an_open_dialog_blocks_its_parent() {
    let mut panes = Panes::default();
    panes.show(1, None, size(1120.0, 800.0), false, vec![]);
    let parent = pane_window();
    panes.opened(1, parent);
    assert_eq!(panes.modal_over(parent), None);
    panes.show(2, Some(1), size(520.0, 420.0), false, vec![]);
    assert_eq!(
        panes.modal_over(parent),
        None,
        "a dialog not open yet blocks nothing"
    );
    let dialog = pane_window();
    panes.opened(2, dialog);
    assert_eq!(panes.modal_over(parent), Some(dialog));
    assert_eq!(panes.modal_over(dialog), None);
    panes.close(2);
    assert_eq!(panes.modal_over(parent), None);
}

/// An assistive-technology press reaches the page as a pointer press does; on a window
/// under an open dialog it does not act, and the dialog comes forward instead.
#[test]
fn an_action_on_a_parent_under_a_dialog_focuses_the_dialog() {
    use tessera_ui::toolkit::component::Role;
    use tessera_ui::toolkit::id::{NodeId, Surface};

    use crate::input::IcedInput;
    use crate::surface_draw::{Semantics, Style, Widget};

    let reset = NodeId::root(Surface::Preferences).child("reset");
    let button = Item {
        id: reset.clone(),
        frame: (0, 0, 80, 32),
        widget: Widget::Button("Reset".into()),
        enabled: true,
        style: Style::default(),
        semantics: Semantics {
            order: None,
            expanded: None,
            selected: None,
            role: Some(Role::Button),
            name: "Reset".into(),
            value: None,
            description: None,
            live: None,
        },
    };
    let click = accesskit::ActionRequest {
        action: accesskit::Action::Click,
        target_tree: accesskit::TreeId::ROOT,
        target_node: crate::a11y::node_id(&reset),
        data: None,
    };
    let shared = Shared::new();
    let mut state = State::default();
    state
        .panes
        .show(1, None, size(1120.0, 800.0), false, vec![button]);
    let parent = pane_window();
    state.panes.opened(1, parent);

    shared.send_action(parent, click.clone());
    let _ = update(&mut state, Message::Sink, &shared);
    let events = shared.take_events();
    assert!(
        matches!(
            events.iter().collect::<Vec<_>>().as_slice(),
            [PaneEvent::Control(Msg(id, IcedInput::Press))] if *id == reset
        ),
        "the press reaches the page: {events:?}"
    );

    state
        .panes
        .show(2, Some(1), size(520.0, 420.0), false, vec![]);
    let dialog = pane_window();
    state.panes.opened(2, dialog);
    shared.send_action(parent, click);
    let _ = update(&mut state, Message::Sink, &shared);
    let events = shared.take_events();
    assert!(events.is_empty(), "the parent does not act: {events:?}");
    assert_eq!(state.panes.modal_over(parent), Some(dialog));
}
