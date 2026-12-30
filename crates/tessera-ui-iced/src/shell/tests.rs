// SPDX-License-Identifier: GPL-3.0-or-later
use super::events::theme_change;
use super::*;

use tessera_ui::toolkit::component::Level;

#[cfg(test)]
pub(crate) mod conformance;
mod swap_playback;

#[test]
fn card_motion_tracks_each_show() {
    let mut state = State::default();
    crate::runtime::check_card_motion(
        tessera_ui::hud::HudPlacement::WindowManager(tessera_ui::hud::UNOPENED_WINDOW),
        |shared| {
            for queued in shared.take_queue() {
                if let Queued::Cmd(command) = queued {
                    let _ = apply(&mut state, command);
                }
            }
            let slot = state.slots.values().next().expect("one card");
            (slot.view.clone(), slot.deadline.expect("the card expires"))
        },
    );
}

fn pane_window() -> window::Id {
    window::Id::unique()
}

fn size(width: f32, height: f32) -> iced::Size {
    iced::Size::new(width, height)
}

/// A theme change without a preference, as an X11 window reports on opening, keeps the
/// scheme the system already gave.
#[test]
fn a_theme_change_without_a_preference_keeps_the_scheme() {
    assert!(matches!(
        theme_change(iced::theme::Mode::Dark),
        Some(Message::Dark(true))
    ));
    assert!(matches!(
        theme_change(iced::theme::Mode::Light),
        Some(Message::Dark(false))
    ));
    assert!(theme_change(iced::theme::Mode::None).is_none());
}

/// A pane window takes the scheme of its scene, so the window behind the page is dark
/// with it; a window that is no pane keeps the daemon's own theme.
#[test]
fn a_pane_window_takes_the_theme_of_its_scene() {
    let mut state = State::default();
    state.panes.show(1, None, size(1.0, 1.0), true, vec![]);
    let window = pane_window();
    state.panes.opened(1, window);
    let theme = window_theme(&state, window).expect("a pane has a theme");
    assert_eq!(
        theme.palette().background,
        surface_draw::theme(true).palette().background
    );
    assert!(window_theme(&state, pane_window()).is_none());
}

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

/// Task 3.3: the HUD window is frameless, see-through and on top.
#[test]
fn hud_window_is_frameless_on_top_and_see_through() {
    let origin = iced::Point::new(10.0, 20.0);
    let size = iced::Size::new(300.0, 120.0);
    let settings = card_window::hud_window_settings(origin, size);
    assert!(!settings.decorations, "the HUD draws its own card");
    assert!(settings.transparent, "only the card's pixels show");
    assert!(
        matches!(settings.level, window::Level::AlwaysOnTop),
        "the HUD floats above the windows it announces"
    );
    assert!(
        matches!(settings.position, window::Position::Specific(p) if p == origin),
        "the card opens at the frame the layout solved"
    );
    assert_eq!(settings.size, size);
}

/// The Windows accessibility adapter ends the program when its window was ever visible, so the
/// card opens hidden, and nothing that runs before the adapter is attached may show it.
#[test]
fn a_card_shows_only_after_its_accessibility_adapter_is_attached() {
    use tessera_ui::hud::{Hud, HudNotice};
    let settings = card_window::hud_window_settings(iced::Point::ORIGIN, size(300.0, 120.0));
    assert!(!settings.visible, "the card opens hidden");

    let (runtime, hud) = hud_of_the_shell(Duration::from_secs(8));
    hud.show(&Hud::tree(&HudNotice::told(Level::Info, "Work")));
    let mut state = State::default();
    let _ = update(&mut state, Message::Tick(Instant::now()), &runtime.shared);
    let window = state.slots.values().next().and_then(|slot| slot.window);
    let window = window.expect("the card opens a window");
    // `None` is a turn of the timer, due when it is handled.
    for early in [
        None,
        Some(Message::Resized(window, size(300.0, 120.0))),
        Some(Message::Opened(window)),
        None,
    ] {
        let early = early.unwrap_or_else(|| Message::Tick(Instant::now()));
        let step = format!("{early:?}");
        let _ = update(&mut state, early, &runtime.shared);
        assert!(!state.may_dress() && !state.dressed, "{step}");
    }
    let _ = update(&mut state, Message::Attached(window), &runtime.shared);
    assert!(state.may_dress(), "the card may show now");
}

/// The library runs what a task has ready in the same turn as the update. On Windows an exit in
/// that turn waits for a further message, which never comes while no window is open.
#[test]
fn the_request_to_quit_waits_for_a_turn_of_its_own() {
    use iced::futures::{FutureExt, StreamExt, executor::block_on};
    let (runtime, _hud) = hud_of_the_shell(Duration::from_secs(8));
    runtime.shared.request_quit();
    let task = update(
        &mut State::default(),
        Message::Tick(Instant::now()),
        &runtime.shared,
    );
    let mut actions = iced_runtime::task::into_stream(task).expect("a task");
    assert!(
        actions.next().now_or_never().is_none(),
        "nothing is ready in the turn of the update"
    );
    assert!(matches!(
        block_on(actions.next()),
        Some(iced_runtime::Action::Exit)
    ));
}
/// The library queues a tick every period, however long the last one took. A timer callback
/// slower than the period would put them in front of the message that shows a new card.
#[test]
fn a_tick_that_came_due_while_the_last_one_ran_does_no_work() {
    let shared = Shared::new();
    let runs = std::rc::Rc::new(std::cell::Cell::new(0));
    let ran = std::rc::Rc::clone(&runs);
    shared.every(
        Duration::ZERO,
        Box::new(move || {
            ran.set(ran.get() + 1);
            true
        }),
    );
    let mut state = State::default();
    let due = Instant::now();
    let _ = update(&mut state, Message::Tick(due), &shared);
    let _ = update(&mut state, Message::Tick(due), &shared);
    assert_eq!(
        runs.get(),
        1,
        "the second was due before the first was done"
    );
    let _ = update(&mut state, Message::Tick(Instant::now()), &shared);
    assert_eq!(runs.get(), 2);
}
/// The dress finds the cards by their title, so it waits for the last one that opens.
#[test]
fn two_cards_of_one_turn_show_together() {
    use tessera_ui::HudHost;
    use tessera_ui::hud::{Hud, HudNotice};
    let (runtime, first) = hud_of_the_shell(Duration::from_secs(8));
    let second = runtime.create_hud(
        Duration::from_secs(8),
        Arc::new(tessera_i18n::Localizer::with_locale("en")),
        tessera_ui::toolkit::drawn::DrawnValues::DEFAULT,
    );
    second.place_within(Rect::new(0, 0, 1024, 768).expect("a work area"));
    for hud in [&first, &second] {
        hud.show(&Hud::tree(&HudNotice::told(Level::Info, "Work")));
    }
    let mut state = State::default();
    let _ = update(&mut state, Message::Tick(Instant::now()), &runtime.shared);
    let windows: Vec<_> = state
        .slots
        .values()
        .filter_map(|slot| slot.window)
        .collect();
    assert_eq!(windows.len(), 2, "each card opens a window");
    let _ = update(&mut state, Message::Attached(windows[0]), &runtime.shared);
    assert!(!state.may_dress(), "the other card is not ready");
    let _ = update(&mut state, Message::Attached(windows[1]), &runtime.shared);
    assert!(state.may_dress(), "both cards may show now");
}

#[test]
fn undo_is_local_to_any_focused_entry_even_when_empty() {
    assert!(matches!(undo_target(&[false, true]), Message::Sink));
    assert!(matches!(undo_target(&[true, false]), Message::Sink));
    assert!(matches!(undo_target(&[false, false]), Message::Undo));
    assert!(matches!(undo_target(&[]), Message::Undo));
}

/// The HUD surface of a runtime, and the shell state its commands reach.
fn hud_of_the_shell(timeout: Duration) -> (crate::IcedRuntime, Box<dyn tessera_ui::HudSurface>) {
    hud_of_the_shell_in(timeout, "en")
}

fn hud_of_the_shell_in(
    timeout: Duration,
    locale: &str,
) -> (crate::IcedRuntime, Box<dyn tessera_ui::HudSurface>) {
    use tessera_ui::HudHost;
    let runtime = crate::IcedRuntime::new(
        crate::runtime::IcedRenderer::Software,
        // Of a system whose session says nothing.
        tessera_ui::hud::session_placement(&tessera_ui::UiSessionFacts::new(
            if cfg!(target_os = "linux") {
                tessera_ui::Platform::Linux
            } else if cfg!(target_os = "macos") {
                tessera_ui::Platform::MacOs
            } else {
                tessera_ui::Platform::Windows
            },
        )),
    );
    let hud = runtime.create_hud(
        timeout,
        Arc::new(tessera_i18n::Localizer::with_locale(locale)),
        tessera_ui::toolkit::drawn::DrawnValues::DEFAULT,
    );
    hud.place_within(Rect::new(0, 0, 1024, 768).expect("a work area"));
    (runtime, hud)
}

/// The shared check of the press on a notice card, with the message its window sends.
#[test]
fn notice_press() {
    check_notice_press(false);
}

#[test]
fn screen_reader_press_closes_the_card() {
    check_notice_press(true);
}

fn check_notice_press(screen_reader: bool) {
    let (runtime, hud) = hud_of_the_shell(Duration::from_secs(8));
    let state = std::cell::RefCell::new(State::default());
    let shared = &runtime.shared;
    tessera_ui_test_support::conformance::assert_notice_press_with_title(
        &*hud,
        || {
            let _ = update(
                &mut state.borrow_mut(),
                Message::Tick(Instant::now()),
                shared,
            );
        },
        |label, button| {
            if screen_reader {
                {
                    let state = state.borrow();
                    let slot = state.slots.values().next().expect("card");
                    let tree = slot.view.accessibility(None);
                    let target = tree
                        .nodes
                        .iter()
                        .find(|(_, node)| {
                            let role = if !button {
                                accesskit::Role::Window
                            } else {
                                accesskit::Role::Button
                            };
                            // The window says the whole announcement, not the title alone.
                            node.role() == role && (!button || node.label() == Some(label))
                        })
                        .expect("named card element")
                        .0;
                    shared.send_action(
                        slot.window.unwrap(),
                        accesskit::ActionRequest {
                            action: accesskit::Action::Click,
                            target_tree: accesskit::TreeId::ROOT,
                            target_node: target,
                            data: None,
                        },
                    );
                }
                return;
            }
            let messages = click_card(&state.borrow(), label, button);
            for message in messages {
                let _ = update(&mut state.borrow_mut(), message, shared);
            }
        },
        || !state.borrow().windows.is_empty(),
    );
}

/// The part of the card whose `count` children stand one below the other. A picture beside them
/// puts them one level deeper.
fn stacked(
    layout: iced::advanced::layout::Layout<'_>,
    count: usize,
) -> Option<iced::advanced::layout::Layout<'_>> {
    let places: Vec<_> = layout.children().map(|part| part.bounds()).collect();
    let below = |pair: &[iced::Rectangle]| pair[0].x == pair[1].x && pair[0].y < pair[1].y;
    if places.len() == count && places.windows(2).all(below) {
        return Some(layout);
    }
    layout.children().find_map(|part| stacked(part, count))
}

fn click_card(state: &State, label: &str, button: bool) -> Vec<Message> {
    use iced::advanced::{
        Shell, clipboard,
        layout::{self, Layout},
        renderer::Headless as _,
        widget::Tree,
    };
    use iced::{Size, mouse};
    use tessera_ui::toolkit::{layout::TranslationTable, names::Measure};

    let slot = state.slots.values().next().expect("card");
    let (_, size) = card_window::frame(slot).expect("fits");
    let renderer = iced::futures::executor::block_on(iced::Renderer::new(
        crate::surface_draw::FONT,
        iced::Pixels(16.0),
        Some("tiny-skia"),
    ))
    .expect("headless renderer");
    let mut card = view(state, slot.window.expect("window"));
    let mut tree = Tree::new(&card);
    let node =
        card.as_widget_mut()
            .layout(&mut tree, &renderer, &layout::Limits::new(Size::ZERO, size));
    let layout = Layout::new(&node);
    let frame = layout.bounds();
    let lines = stacked(layout, 1 + slot.view.labels.len()).expect("the text and the buttons");
    let at = if !button {
        assert_eq!(label, slot.view.title);
        lines.child(0).child(0).bounds().center()
    } else {
        let index = slot
            .view
            .labels
            .iter()
            .position(|text| text == label)
            .expect("button");
        let bounds = lines.child(index + 1).bounds();
        let least = tessera_ui_tables::iced::IcedTable.metric(Measure::MinTarget) as f32;
        assert!(
            bounds.width >= least && bounds.height >= least,
            "{label}: {bounds:?}"
        );
        assert!(bounds.is_within(&frame), "{label}: {bounds:?} in {frame:?}");
        bounds.center()
    };
    let mut messages = Vec::new();
    for event in [
        mouse::Event::ButtonPressed(mouse::Button::Left),
        mouse::Event::ButtonReleased(mouse::Button::Left),
    ] {
        card.as_widget_mut().update(
            &mut tree,
            &iced::Event::Mouse(event),
            layout,
            mouse::Cursor::Available(at),
            &renderer,
            &mut clipboard::Null,
            &mut Shell::new(&mut messages),
            &frame,
        );
    }
    messages
}

#[test]
fn a_persistent_card_clears_the_previous_deadline() {
    use tessera_ui::hud::{Hud, HudNotice};
    let (runtime, hud) = hud_of_the_shell(Duration::from_secs(8));
    hud.show(&Hud::tree(&HudNotice::told(Level::Info, "Work")));
    let mut state = State::default();
    for queued in runtime.shared.take_queue() {
        if let Queued::Cmd(command) = queued {
            let _ = apply(&mut state, command);
        }
    }
    let (&id, slot) = state.slots.iter().next().unwrap();
    assert!(slot.deadline.is_some());
    let _ = apply(&mut state, HudCommand::SetTimeout(id, Duration::MAX));
    assert!(state.slots[&id].deadline.is_none());
}

/// The root places the card and gives its time before it shows it, so both reach a card whose
/// window is not open yet.
#[test]
fn the_first_card_opens_in_the_place_and_for_the_time_given_before_it() {
    use tessera_ui::hud::{Hud, HudNotice};

    let (runtime, hud) = hud_of_the_shell(Duration::from_secs(1));
    hud.set_timeout(Duration::from_secs(8));
    hud.show(&Hud::tree(&HudNotice::told(Level::Info, "Problem")));

    let mut state = State::default();
    let before = Instant::now();
    for queued in runtime.shared.take_queue() {
        if let Queued::Cmd(command) = queued {
            let _ = apply(&mut state, command);
        }
    }
    let slot = state.slots.values().next().expect("one card");
    assert!(
        slot.deadline.expect("the card goes away") >= before + Duration::from_secs(8),
        "the card stays for its own time"
    );
    assert!(slot.window.is_some(), "the card opens a window");
}

#[test]
fn reader_and_tab_publish_the_same_pane_focus_without_repainting() {
    use crate::surface_draw::{Semantics, Style, Widget};
    use tessera_ui::toolkit::{component::Role, id::Surface};
    let root = NodeId::root(Surface::Preferences);
    let first = root.child("first");
    let second = root.child("second");
    let button = |id: &NodeId, enabled| Item {
        id: id.clone(),
        frame: (0, 0, 80, 32),
        widget: Widget::Button(id.to_string()),
        enabled,
        style: Style::default(),
        semantics: Semantics {
            role: Some(Role::Button),
            ..Semantics::default()
        },
    };
    let shared = Shared::new();
    let mut state = State::default();
    let window = pane_window();
    let items = vec![
        button(&first, true),
        button(&root.child("off"), false),
        button(&second, true),
    ];
    state
        .panes
        .show(1, None, size(800., 600.), false, items.clone());
    state.panes.opened(1, window);
    a11y::adapter::expect(window, state.panes.scenes[&1].tree());
    let read = || a11y::adapter::initial_tree(window).unwrap().focus;
    assert_eq!(read(), a11y::ROOT);
    for target in [&second, &root.child("off"), &root.child("missing")] {
        shared.send_pane(PaneCommand::Focus(1, target.clone()));
        let _ = update(&mut state, Message::Sink, &shared);
        assert_eq!(read(), a11y::node_id(&second));
    }
    let request = |state: &mut State, target: &NodeId| {
        shared.send_action(
            window,
            accesskit::ActionRequest {
                action: accesskit::Action::Focus,
                target_tree: accesskit::TreeId::ROOT,
                target_node: a11y::node_id(target),
                data: None,
            },
        );
        let _ = update(state, Message::Sink, &shared);
    };
    request(&mut state, &first);
    assert_eq!(read(), a11y::node_id(&first));
    for id in [root.child("off"), root.child("missing")] {
        request(&mut state, &id);
        assert_eq!(read(), a11y::node_id(&first));
    }
    let _ = update(
        &mut state,
        Message::PaneKey(window, iced::keyboard::key::Named::Tab, false),
        &shared,
    );
    assert_eq!(read(), a11y::node_id(&second));
    assert!(shared.take_events().is_empty());
    state.panes.show(1, None, size(800., 600.), false, items);
    assert_eq!(state.panes.scenes[&1].tree().focus, read());
    // The closed sheet returns focus to the page control named by the core.
    shared.send_pane(PaneCommand::Focus(1, first.clone()));
    let _ = update(&mut state, Message::Sink, &shared);
    assert_eq!(read(), a11y::node_id(&first));
    request(&mut state, &second);
    state
        .panes
        .show(2, Some(1), size(400., 300.), false, vec![]);
    state.panes.opened(2, pane_window());
    request(&mut state, &first);
    assert_eq!(read(), a11y::node_id(&second));
    state.panes.show(
        1,
        None,
        size(800., 600.),
        false,
        vec![button(&second, false)],
    );
    assert_eq!(state.panes.scenes[&1].tree().focus, a11y::ROOT);
    a11y::adapter::detach(window);
}
