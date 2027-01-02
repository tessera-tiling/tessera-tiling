// SPDX-License-Identifier: GPL-3.0-or-later
//! Shared fixtures for the command test targets.
#![allow(dead_code)]

use tessera_core::commands::{Command, CoreError, Effect, apply_command};
use tessera_core::geometry::Rect;
use tessera_core::layout::WindowId;
use tessera_core::model::{OutputId, Session, WorkspaceId};
use tessera_core::observed::Observed;

/// The `apply_command` atomicity contract: a failing command returns exactly
/// `expected` and leaves the state as it was.
pub fn assert_atomic(state: &mut Session, command: Command, expected: CoreError) {
    let pristine = state.clone();
    assert_eq!(apply_command(state, command), Err(expected));
    assert_eq!(*state, pristine);
}

/// The no-write contract: a command that succeeds with `expected` effects
/// leaves the state as it was.
pub fn assert_no_write(state: &mut Session, command: Command, expected: Vec<Effect>) {
    let pristine = state.clone();
    assert_eq!(
        apply_command(state, command).map(|a| a.effects),
        Ok(expected)
    );
    assert_eq!(*state, pristine);
}

/// The Session error contract: `operation` fails with `expected` and leaves
/// the state as it was.
pub fn assert_session_error<F>(state: &mut Session, operation: F, expected: CoreError)
where
    F: FnOnce(&mut Session) -> Result<(), CoreError>,
{
    let pristine = state.clone();
    assert_eq!(operation(state), Err(expected));
    assert_eq!(*state, pristine);
}

pub const A: OutputId = OutputId::new(0);
pub const B: OutputId = OutputId::new(1);

#[path = "windows.rs"]
pub mod windows;
pub use windows::window_on;

/// Two outputs, three workspaces, windows 1..=3 on A and 4 on B (workspace 0).
pub fn state() -> Session {
    let mut state = unfocused_state();
    state
        .record_focus(Some(WindowId::new(1)))
        .expect("focus a known window");
    state
}

pub fn set_workspaces(state: &mut Session, count: u32) {
    state.workspaces = (0..count)
        .map(|i| tessera_core::observed::Workspace {
            id: WorkspaceId::new(i),
            name: format!("{}", i + 1),
        })
        .collect();
    state.count_known = count > 0;
}

/// The same layout of outputs and windows with no focus ever recorded.
pub fn unfocused_state() -> Session {
    let mut state = Session::default();
    state.set_work_area(A, Rect::new(0, 0, 1000, 800).unwrap());
    state.set_work_area(B, Rect::new(1000, 0, 1000, 800).unwrap());
    set_workspaces(&mut state, 3);
    state.windows = [
        window_on(1, A, WorkspaceId::new(0)),
        window_on(2, A, WorkspaceId::new(0)),
        window_on(3, A, WorkspaceId::new(0)),
        window_on(4, B, WorkspaceId::new(0)),
    ]
    .into_iter()
    .map(|w| (w.id(), w))
    .collect();
    state
}

pub fn placements(state: &Session, output: OutputId) -> Vec<WindowId> {
    state
        .placements_for_output(output)
        .unwrap()
        .into_iter()
        .map(|placement| placement.window)
        .collect()
}

/// Windows visible on the active workspace for `output`, in tiling order,
/// floating and sticky ones included.
pub fn visible_window_ids(state: &Session, output: OutputId) -> Vec<WindowId> {
    state
        .area_members(state.workspace, output)
        .into_iter()
        .filter(|id| {
            state
                .window(*id)
                .is_some_and(|window| state.is_window_visible(window))
        })
        .collect()
}

/// The command's receipt remains available after a fixture confirms its intent.
pub fn move_operation(
    effects: &[Effect],
    window: WindowId,
) -> tessera_core::observed::MoveOperation {
    effects
        .iter()
        .find_map(|effect| match effect {
            Effect::MoveWindowToOutput {
                window: owner,
                operation,
                ..
            }
            | Effect::SetWindowWorkspace {
                window: owner,
                operation,
                ..
            } if *owner == window => Some(operation.clone()),
            _ => None,
        })
        .expect("the command emitted the window's move")
}

/// Simulates a backend snapshot that confirms every pending intent on `state`.
pub fn confirm_intents(state: &mut Session) {
    let active_workspace = state.intent.workspace.map_or(state.workspace, |i| i.value);
    let mut windows: Vec<_> = state.windows.values().cloned().collect();
    for win in &mut windows {
        if let Some(intent) = win.intent.membership.clone() {
            win.observed.membership = intent.value;
        }
        if let Some(intent) = win.intent.workspace.as_ref()
            && !win.observed.membership.is_sticky()
        {
            win.observed.membership = tessera_core::observed::WindowMembership::One(intent.value);
        }
        if let Some(intent) = &win.intent.output {
            win.observed.output = intent.value;
        }
        if let Some(intent) = win.intent.minimized {
            win.observed.minimized = Observed::Known(intent.value);
        }
        win.intent = tessera_core::observed::WindowIntent::default();
    }
    let mut active_window = state
        .intent
        .active_window
        .as_ref()
        .map_or(state.active_window(), |i| i.value);
    if active_workspace != state.workspace
        && let Some(id) = active_window
        && windows
            .iter()
            .find(|w| w.id() == id)
            .is_some_and(|w| !w.is_visible_on(active_workspace))
    {
        active_window = None;
    }
    state.observe(tessera_core::observed::ObservedChange::Rebuild(
        tessera_core::observed::ObservedSnapshot {
            epoch: state.epoch,
            screen: state.screen,
            screen_space: state.screen_space,
            work_area_source: state.work_area_source,
            class_field: state.class_field,
            outputs: state.outputs.clone(),
            workspaces: state.workspaces.clone(),
            count_known: state.count_known,
            active_workspace,
            outputs_on_every_workspace: Vec::new(),
            windows,
            active_window,
        },
    ));
}

/// Runs `apply_command` and confirms any pending intents with a matching snapshot.
pub fn apply_and_confirm(
    state: &mut Session,
    command: Command,
) -> Result<Vec<tessera_core::commands::Effect>, CoreError> {
    let effects = apply_command(state, command)?.effects;
    confirm_intents(state);
    Ok(effects)
}
