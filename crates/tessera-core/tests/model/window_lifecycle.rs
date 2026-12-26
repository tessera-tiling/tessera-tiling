// SPDX-License-Identifier: GPL-3.0-or-later
use crate::model::windows::window;

use crate::model::commands_support::apply_and_confirm as apply_command;
use tessera_core::commands::{Command, CoreError, Effect};
use tessera_core::geometry::Rect;
use tessera_core::layout::WindowId;
use tessera_core::model::{OutputId, Session};

fn state() -> Session {
    let mut state = Session::default();
    state.set_work_area(OutputId::new(0), Rect::new(0, 0, 800, 600).unwrap());
    state
}

#[test]
fn add_window_registers_and_retiles_its_output() {
    let mut state = state();
    let effects = apply_command(&mut state, Command::AddWindow(Box::new(window(1)))).unwrap();
    assert!(state.window(WindowId::new(1)).is_some());
    assert!(
        matches!(effects.as_slice(), [Effect::ApplyFrames { output, placements }] if *output == OutputId::new(0) && placements.len() == 1)
    );
}

#[test]
fn remove_window_clears_active_and_retiles_output() {
    let mut state = state();
    state.windows.insert(WindowId::new(1), window(1));
    state
        .record_focus(Some(WindowId::new(1)))
        .expect("focus a known window");
    let effects = apply_command(&mut state, Command::RemoveWindow(WindowId::new(1))).unwrap();
    assert!(state.windows.is_empty());
    assert_eq!(state.active_window(), None);
    assert!(
        matches!(effects.as_slice(), [Effect::ApplyFrames { output, placements }] if *output == OutputId::new(0) && placements.is_empty())
    );
}

#[test]
fn remove_unknown_window_is_atomic() {
    let mut state = state();
    let before = state.clone();
    assert_eq!(
        apply_command(&mut state, Command::RemoveWindow(WindowId::new(42))),
        Err(CoreError::UnknownWindow(WindowId::new(42)))
    );
    assert_eq!(state, before);
}

#[test]
fn set_active_window_validates_and_emits_focus() {
    let mut state = state();
    state.windows.insert(WindowId::new(1), window(1));
    assert_eq!(
        apply_command(&mut state, Command::SetActiveWindow(Some(WindowId::new(1)))).unwrap(),
        vec![Effect::FocusWindow {
            window: WindowId::new(1)
        }]
    );
    assert_eq!(state.active_window(), Some(WindowId::new(1)));
    assert_eq!(
        apply_command(&mut state, Command::SetActiveWindow(None)).unwrap(),
        Vec::<Effect>::new()
    );
    assert_eq!(state.active_window(), None);
}
