// SPDX-License-Identifier: GPL-3.0-or-later
//! A request for Preferences while they are open.

use std::rc::Rc;

use iced::futures::StreamExt;
use iced_runtime::Action;
use iced_runtime::window::Action as Asked;
use tessera_ui::{ActionBus, PreferencesHost};

use super::*;
use crate::runtime::PREFERENCES_PANE;

const DIALOG: u64 = PREFERENCES_PANE + 1;

/// What the system is asked to do with a window.
#[derive(Debug, PartialEq)]
enum Did {
    Open(window::Id),
    Close(window::Id),
    Restore(window::Id),
    Focus(window::Id),
}

/// Runs the turn that is asked for, on a system that answers `minimized`.
fn turn(state: &mut State, shared: &Arc<Shared>, minimized: Option<bool>) -> Vec<Did> {
    let mut did = Vec::new();
    let mut messages = vec![Message::Tick];
    while let Some(message) = messages.pop() {
        let task = update(state, message, shared);
        let Some(mut actions) = iced_runtime::task::into_stream(task) else {
            continue;
        };
        iced::futures::executor::block_on(async {
            while let Some(action) = actions.next().await {
                match action {
                    Action::Output(message) => messages.push(message),
                    Action::Window(Asked::GetMinimized(_, reply)) => {
                        let _ = reply.send(minimized);
                    }
                    Action::Window(Asked::Open(id, ..)) => did.push(Did::Open(id)),
                    Action::Window(Asked::Close(id)) => did.push(Did::Close(id)),
                    Action::Window(Asked::Minimize(id, false)) => did.push(Did::Restore(id)),
                    Action::Window(Asked::GainFocus(id)) => did.push(Did::Focus(id)),
                    _ => {}
                }
            }
        });
    }
    did
}

/// Preferences, open and without the focus.
fn preferences() -> (crate::IcedRuntime, State, window::Id) {
    let model = || tessera_ui::PreferencesModel::new(&tessera_i18n::Localizer::with_locale("en"));
    let runtime = crate::IcedRuntime::new(
        crate::runtime::IcedRenderer::Software,
        tessera_ui::hud::HudPlacement::Unsupported,
    );
    runtime.configure_preferences(
        model(),
        Rc::new(model),
        Rc::new(|| tessera_ui::preferences::OpenWindows::Unsupported),
        None,
        Rc::new(|_| Ok(())),
    );
    let mut state = State::default();
    let did = ask(&runtime, &mut state, None);
    let window = window_of(&state, PREFERENCES_PANE);
    assert_eq!(did, [Did::Open(window)], "a first request opens one window");
    (runtime, state, window)
}

fn ask(runtime: &crate::IcedRuntime, state: &mut State, minimized: Option<bool>) -> Vec<Did> {
    runtime.activate_action(tessera_ui::PREFERENCES_ACTION);
    turn(state, &runtime.shared, minimized)
}

fn window_of(state: &State, key: u64) -> window::Id {
    state.panes.scenes[&key].window.expect("the window is open")
}

fn open_dialog(state: &mut State) -> window::Id {
    let window = pane_window();
    let panes = &mut state.panes;
    panes.show(
        DIALOG,
        Some(PREFERENCES_PANE),
        size(300., 200.),
        false,
        vec![],
    );
    panes.opened(DIALOG, window);
    window
}

#[test]
fn a_request_restores_the_open_window_and_gives_it_the_focus() {
    let (runtime, mut state, window) = preferences();
    let raised = [Did::Restore(window), Did::Focus(window)];
    for minimized in [true, false] {
        assert_eq!(ask(&runtime, &mut state, Some(minimized)), raised);
    }
    let dialog = open_dialog(&mut state);
    let both = raised
        .into_iter()
        .chain([Did::Restore(dialog), Did::Focus(dialog)]);
    assert_eq!(
        ask(&runtime, &mut state, Some(true)),
        both.collect::<Vec<_>>(),
        "the dialog comes last, on top"
    );
}

/// Wayland restores no window for a program, so the reader gets the same page in a new one.
#[test]
fn a_request_on_wayland_shows_a_window_without_the_focus_again() {
    let (runtime, mut state, window) = preferences();
    let _ = update(
        &mut state,
        Message::Resized(window, size(900., 700.)),
        &runtime.shared,
    );
    let _ = update(&mut state, Message::Focused(window), &runtime.shared);
    assert_eq!(
        ask(&runtime, &mut state, None),
        [],
        "it is in front already"
    );

    let _ = update(&mut state, Message::Blur(window), &runtime.shared);
    let dialog = open_dialog(&mut state);
    let did = ask(&runtime, &mut state, None);
    let (page, over) = (
        window_of(&state, PREFERENCES_PANE),
        window_of(&state, DIALOG),
    );
    assert_ne!((page, over), (window, dialog));
    for expected in [
        Did::Open(page),
        Did::Close(window),
        Did::Open(over),
        Did::Close(dialog),
    ] {
        assert!(did.contains(&expected), "{expected:?} in {did:?}");
    }
    assert_eq!(did.len(), 4, "{did:?}");
    assert_eq!(state.panes.windows.len(), 2);
    let scene = &state.panes.scenes[&PREFERENCES_PANE];
    assert_eq!(scene.size, size(900., 700.), "the reader's size stays");

    // The end of the old window is not the reader closing Preferences.
    let _ = update(&mut state, Message::Closed(window), &runtime.shared);
    assert_eq!(state.panes.windows.len(), 2);
    let _ = update(&mut state, Message::Focused(over), &runtime.shared);
    assert_eq!(
        ask(&runtime, &mut state, None),
        [],
        "the dialog is in front"
    );
}
