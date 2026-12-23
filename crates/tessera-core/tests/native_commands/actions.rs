// SPDX-License-Identifier: GPL-3.0-or-later
//! Contract tests for action resolution and deterministic state transitions.

use tessera_core::actions::{action_command, ids};
use tessera_core::commands::{Command, Effect, apply_command};
use tessera_core::geometry::Rect;
use tessera_core::layout::{LayoutId, Placement, WindowId};
use tessera_core::model::{OutputId, Session, WorkspaceId};
use tessera_core::observed::Window;

const OUTPUT: OutputId = OutputId::new(0);
const WORKSPACE: WorkspaceId = WorkspaceId::new(0);

use crate::native_commands::rects::rect;
use crate::native_commands::windows::window_on;

fn app_window(id: u64, floating: bool, workspace: WorkspaceId) -> Window {
    let mut w = window_on(id, OUTPUT, workspace);
    w.observed.frame = Some(rect(0, 0, 400, 300));
    w.observed.identity.instance = "test".into();
    w.observed.identity.class = "Test".into();
    w.model.set_rule_float(if floating {
        tessera_core::rules::FloatReason::ConfiguredFloating
    } else {
        tessera_core::rules::FloatReason::NotFloating
    });
    w.observed.client = Rect::new(0, 0, 400, 300);
    w
}

fn state_with_windows(windows: Vec<Window>) -> Session {
    let mut state = Session::default();
    state.set_work_area(OUTPUT, rect(0, 0, 1200, 800));
    let first = windows.first().map(Window::id);
    for w in windows {
        state.windows.insert(w.id(), w);
    }
    state.record_focus(first).expect("focus a known window");
    state
}

fn assert_placements(effects: &[Effect], expected: &[(WindowId, Rect)]) {
    match effects {
        [Effect::ApplyFrames { output, placements }, ..] => {
            assert_eq!(*output, OUTPUT);
            assert_eq!(
                placements,
                &expected
                    .iter()
                    .map(|(window, frame)| Placement {
                        window: *window,
                        frame: *frame,
                    })
                    .collect::<Vec<_>>()
            );
        }
        _ => panic!("expected frame application effect, got {effects:?}"),
    }
}

#[test]
fn tile_workspace_action_applies_frames_to_every_unmanaged_tiled_window() {
    let mut state = state_with_windows(vec![
        app_window(1, false, WORKSPACE),
        app_window(2, false, WORKSPACE),
        app_window(3, true, WORKSPACE),
        app_window(4, false, WorkspaceId::new(1)),
    ]);
    state.set_configured_layouts(vec![LayoutId::Tall]).unwrap();

    let command = action_command(ids::CYCLE_LAYOUT).expect("cycle-layout action resolves");
    let effects = apply_command(&mut state, command)
        .expect("tile action succeeds")
        .effects;

    assert_placements(
        &effects,
        &[
            (WindowId::new(1), rect(0, 0, 600, 800)),
            (WindowId::new(2), rect(600, 0, 600, 800)),
        ],
    );
    assert_eq!(state.placements_for_output(OUTPUT).unwrap().len(), 2);
}

#[test]
fn float_action_updates_target_and_reflows_remaining_tiled_windows() {
    let mut state = state_with_windows(vec![
        app_window(1, false, WORKSPACE),
        app_window(2, false, WORKSPACE),
        app_window(3, false, WORKSPACE),
    ]);
    state
        .record_focus(Some(WindowId::new(2)))
        .expect("focus a known window");
    let before = state.placements_for_output(OUTPUT).unwrap();
    assert_eq!(before.len(), 3);

    let command = action_command(ids::TOGGLE_FLOAT).expect("float action resolves");
    let effects = apply_command(&mut state, command)
        .expect("float action succeeds")
        .effects;

    assert!(state.window(WindowId::new(2)).unwrap().is_floating());
    assert_placements(
        &effects,
        &[
            (WindowId::new(1), rect(0, 0, 600, 800)),
            (WindowId::new(3), rect(600, 0, 600, 800)),
        ],
    );
}

#[test]
fn close_action_removes_target_and_reconciles_remaining_frames() {
    let mut state = state_with_windows(vec![
        app_window(1, false, WORKSPACE),
        app_window(2, false, WORKSPACE),
    ]);
    let removed = WindowId::new(1);

    let effects = apply_command(&mut state, Command::RemoveWindow(removed))
        .expect("close action succeeds")
        .effects;

    assert!(state.window(removed).is_none());
    assert_eq!(state.active_window(), None);
    assert_placements(&effects, &[(WindowId::new(2), rect(0, 0, 1200, 800))]);
}

#[test]
fn action_resolution_and_mutations_are_ordered_and_deterministic() {
    let ids_in_order = [ids::TOGGLE_FLOAT, ids::CYCLE_LAYOUT];
    let commands = ids_in_order.map(|id| action_command(id).expect("action resolves"));
    assert_eq!(
        commands,
        [Command::ToggleFloat, Command::CycleLayout { forward: true },]
    );

    let make_state = || {
        let mut state = state_with_windows(vec![
            app_window(1, false, WORKSPACE),
            app_window(2, false, WORKSPACE),
        ]);
        state
            .record_focus(Some(WindowId::new(2)))
            .expect("focus a known window");
        state
    };
    let mut first_state = make_state();
    let mut first = Vec::new();
    for command in commands {
        first.extend(
            apply_command(&mut first_state, command)
                .expect("action applies")
                .effects,
        );
    }
    let mut second_state = make_state();
    let mut second = Vec::new();
    for command in ids_in_order.map(|id| action_command(id).expect("action resolves")) {
        second.extend(
            apply_command(&mut second_state, command)
                .expect("action applies")
                .effects,
        );
    }

    assert_eq!(first, second);
    assert_eq!(first_state, second_state);
}
