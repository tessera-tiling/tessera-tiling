// SPDX-License-Identifier: GPL-3.0-or-later
//! Sticky-window semantics.

use crate::native_commands::commands_support::{
    A, B, apply_and_confirm as apply_command, confirm_intents, placements, state,
    visible_window_ids, window_on,
};
use tessera_core::commands::{Command, CoreError, Effect, ScreenTarget, WorkspaceTarget};
use tessera_core::layout::WindowId;
use tessera_core::model::WorkspaceId;
use tessera_core::observed::Observed;
use tessera_core::observed::{Window, WindowMembership};

fn sticky_on(id: u64, output: tessera_core::model::OutputId) -> Window {
    let mut w = window_on(id, output, WorkspaceId::new(0));
    w.observed.membership = WindowMembership::All;
    w
}

#[test]
fn visibility_covers_sticky_minimized_and_workspace_membership() {
    let ws = |raw| WorkspaceId::new(raw);
    let normal = window_on(1, A, WorkspaceId::new(0));
    assert!(normal.is_visible_on(ws(0)));
    assert!(!normal.is_visible_on(ws(1)));

    let sticky = sticky_on(2, A);
    assert!(sticky.is_visible_on(ws(0)) && sticky.is_visible_on(ws(7)));

    let mut minimized = sticky_on(3, A);
    minimized.observed.minimized = Observed::Known(true);
    assert!(!minimized.is_visible_on(ws(0)));
}

// A sticky window floats, outside tiling. It
// stays visible on every workspace for focus and stacking, but no layout gives
// it a slot.
#[test]
fn sticky_window_gets_no_tiling_slot_on_any_workspace() {
    let mut state = state();
    state
        .window_mut(WindowId::new(2))
        .unwrap()
        .observed
        .membership = WindowMembership::All;
    assert_eq!(
        visible_window_ids(&state, A),
        vec![WindowId::new(1), WindowId::new(2), WindowId::new(3)]
    );
    assert_eq!(
        state.tiled_window_ids(A),
        vec![WindowId::new(1), WindowId::new(3)]
    );
    assert_eq!(
        placements(&state, A),
        vec![WindowId::new(1), WindowId::new(3)]
    );
    for target in [1, 2] {
        apply_command(
            &mut state,
            Command::SelectWorkspace(WorkspaceId::new(target)),
        )
        .unwrap();
        assert!(state.tiled_window_ids(A).is_empty());
        assert!(placements(&state, A).is_empty());
    }
}

// What the adapters report for a sticky window (a pinned Windows window, an X11 or KWin window on
// every desktop) reaches the core as `All` through a snapshot: it floats, is tiled on no
// workspace, and is visible on all of them.
#[test]
fn a_window_on_all_workspaces_from_the_backend_floats() {
    let mut state = state();
    let id = WindowId::new(2);
    state.window_mut(id).unwrap().observed.membership = WindowMembership::All;
    confirm_intents(&mut state);

    for target in 0..3 {
        apply_command(
            &mut state,
            Command::SelectWorkspace(WorkspaceId::new(target)),
        )
        .unwrap();
        let window = state.window(id).unwrap();
        assert!(window.is_visible_on(WorkspaceId::new(target)));
        assert!(!window.placement().is_tiled());
        assert!(!state.tiled_window_ids(A).contains(&id));
        assert!(!placements(&state, A).contains(&id));
        assert!(visible_window_ids(&state, A).contains(&id));
    }
}

#[test]
fn sticky_window_stays_focusable_on_every_workspace() {
    let mut state = state();
    state
        .window_mut(WindowId::new(2))
        .unwrap()
        .observed
        .membership = WindowMembership::All;
    state
        .record_focus(Some(WindowId::new(2)))
        .expect("focus a known window");
    for target in [1, 2] {
        apply_command(
            &mut state,
            Command::SelectWorkspace(WorkspaceId::new(target)),
        )
        .unwrap();
        let workspace = WorkspaceId::new(target);
        assert_eq!(visible_window_ids(&state, A), vec![WindowId::new(2)]);
        assert_eq!(state.area_members(workspace, A), vec![WindowId::new(2)]);
        assert_eq!(state.active_window(), Some(WindowId::new(2)));
        assert!(state.tiled_window_ids(A).is_empty());
    }
    // With nothing else to focus, the screen falls back to the sticky window.
    state.record_focus(None).expect("clear focus");
    assert_eq!(
        apply_command(&mut state, Command::FocusScreen(ScreenTarget::Index(0))).unwrap(),
        vec![Effect::FocusWindow {
            window: WindowId::new(2)
        }]
    );
}

#[test]
fn unstick_returns_window_to_tiling_on_current_workspace() {
    let mut state = state();
    state
        .window_mut(WindowId::new(2))
        .unwrap()
        .observed
        .membership = WindowMembership::All;
    state
        .record_focus(Some(WindowId::new(2)))
        .expect("focus a known window");
    apply_command(&mut state, Command::SelectWorkspace(WorkspaceId::new(1))).unwrap();
    assert!(placements(&state, A).is_empty());

    apply_command(&mut state, Command::ToggleSticky).unwrap();
    assert_eq!(placements(&state, A), vec![WindowId::new(2)]);
    assert_eq!(state.tiled_window_ids(A), vec![WindowId::new(2)]);

    // Back on the workspace it left, the window is no longer there.
    apply_command(&mut state, Command::SelectWorkspace(WorkspaceId::new(0))).unwrap();
    assert_eq!(
        placements(&state, A),
        vec![WindowId::new(1), WindowId::new(3)]
    );
}

// Focus history is written and read under one key: a sticky window reports its
// nominal workspace, yet it is focused on the active one. A sticky window
// floats, so `FocusMain` leaves it for the tiled main pane and, as for any
// floating window, does not toggle back to it.
#[test]
fn focus_main_leaves_a_sticky_window_for_the_tiled_main_pane() {
    let mut state = state();
    state
        .window_mut(WindowId::new(2))
        .unwrap()
        .observed
        .membership = WindowMembership::All;
    let w5 = window_on(5, A, WorkspaceId::new(1));
    state.windows.insert(w5.id(), w5);
    apply_command(&mut state, Command::SelectWorkspace(WorkspaceId::new(1))).unwrap();
    assert_eq!(state.tiled_window_ids(A), vec![WindowId::new(5)]);
    state.record_focus(Some(WindowId::new(2))).unwrap();

    apply_command(&mut state, Command::FocusMain).unwrap();
    assert_eq!(state.active_window(), Some(WindowId::new(5)));
    apply_command(&mut state, Command::FocusMain).unwrap();
    assert_eq!(state.active_window(), Some(WindowId::new(5)));
}

#[test]
fn minimized_sticky_windows_are_never_tiled() {
    let mut state = state();
    state
        .window_mut(WindowId::new(2))
        .unwrap()
        .observed
        .membership = WindowMembership::All;
    state
        .window_mut(WindowId::new(2))
        .unwrap()
        .observed
        .minimized = Observed::Known(true);
    assert_eq!(
        placements(&state, A),
        vec![WindowId::new(1), WindowId::new(3)]
    );
    apply_command(&mut state, Command::SelectWorkspace(WorkspaceId::new(1))).unwrap();
    assert!(placements(&state, A).is_empty());
}

#[test]
fn sticky_windows_do_not_count_toward_the_window_max_count() {
    let mut state = state();
    state
        .window_mut(WindowId::new(1))
        .unwrap()
        .observed
        .membership = WindowMembership::All;
    state.update_policy(|policy| policy.window_max_count = 1);
    let w5 = window_on(5, A, WorkspaceId::new(1));
    state.windows.insert(w5.id(), w5);
    apply_command(&mut state, Command::SelectWorkspace(WorkspaceId::new(1))).unwrap();
    // The sticky window floats, so window 5 takes the one slot.
    assert_eq!(placements(&state, A), vec![WindowId::new(5)]);
}

#[test]
fn the_float_rules_do_not_float_sticky_windows_but_tiling_excludes_them() {
    use tessera_core::rules::{FloatReason, WindowRuleSet, should_float};
    let rules = WindowRuleSet {
        float_small_windows: false,
        ..WindowRuleSet::default()
    };
    let sticky = sticky_on(2, A);
    assert_eq!(should_float(&sticky, &rules), FloatReason::NotFloating);
    // Sticky is excluded by membership, not by a float verdict.
    assert!(!sticky.placement().is_tiled());
}

#[test]
fn sticky_focus_survives_a_workspace_switch() {
    let mut state = state();
    state
        .window_mut(WindowId::new(1))
        .unwrap()
        .observed
        .membership = WindowMembership::All;
    state
        .record_focus(Some(WindowId::new(1)))
        .expect("focus a known window");
    apply_command(&mut state, Command::SelectWorkspace(WorkspaceId::new(1))).unwrap();
    assert_eq!(state.active_window(), Some(WindowId::new(1)));
}

#[test]
fn non_sticky_focus_is_cleared_by_a_workspace_switch() {
    let mut state = state();
    apply_command(&mut state, Command::SelectWorkspace(WorkspaceId::new(1))).unwrap();
    assert_eq!(state.active_window(), None);
}

#[test]
fn minimized_sticky_focus_is_cleared_by_a_workspace_switch() {
    let mut state = state();
    state
        .window_mut(WindowId::new(1))
        .unwrap()
        .observed
        .membership = WindowMembership::All;
    state
        .window_mut(WindowId::new(1))
        .unwrap()
        .observed
        .minimized = Observed::Known(true);
    apply_command(&mut state, Command::SelectWorkspace(WorkspaceId::new(1))).unwrap();
    assert_eq!(state.active_window(), None);
}

#[test]
fn throwing_a_sticky_window_to_a_workspace_keeps_it_sticky_and_focused() {
    let mut state = state();
    state
        .window_mut(WindowId::new(1))
        .unwrap()
        .observed
        .membership = WindowMembership::All;
    apply_command(
        &mut state,
        Command::ThrowWorkspace(WorkspaceTarget::Index(2)),
    )
    .unwrap();
    let moved = state.window(WindowId::new(1)).unwrap();
    assert!(moved.is_sticky());
    assert!(moved.is_visible_on(WorkspaceId::new(0)));
    assert_eq!(state.active_window(), Some(WindowId::new(1)));
}

#[test]
fn focus_screen_prefers_tiled_windows_but_falls_back_to_visible_sticky_ones() {
    let mut state = state();
    state.windows.retain(|_, window| window.output() == A);
    let w8 = sticky_on(8, B);
    state.windows.insert(w8.id(), w8);
    apply_command(&mut state, Command::FocusScreen(ScreenTarget::Index(1))).unwrap();
    assert_eq!(state.active_window(), Some(WindowId::new(8)));
}

#[test]
fn focus_screen_ignores_minimized_sticky_windows() {
    let mut state = state();
    state.windows.retain(|_, window| window.output() == A);
    let mut min_sticky = sticky_on(8, B);
    min_sticky.observed.minimized = Observed::Known(true);
    state.windows.insert(min_sticky.id(), min_sticky);
    assert_eq!(
        apply_command(&mut state, Command::FocusScreen(ScreenTarget::Index(1))).unwrap(),
        vec![Effect::FocusOutput { output: B }]
    );
}

#[test]
fn sticky_windows_do_not_count_toward_smart_margin_tiling_on_other_workspaces() {
    let mut state = state();
    state.windows = [window_on(1, A, WorkspaceId::new(1)), sticky_on(2, B)]
        .into_iter()
        .map(|w| (w.id(), w))
        .collect();
    state.workspace = WorkspaceId::new(1);
    state.record_focus(None).expect("focus a known window");
    // Only one tiled window; the sticky one is visible but floats, so it is
    // in the visible set and holds no slot.
    assert_eq!(visible_window_ids(&state, A), vec![WindowId::new(1)]);
    assert_eq!(visible_window_ids(&state, B), vec![WindowId::new(2)]);
    assert_eq!(placements(&state, A), vec![WindowId::new(1)]);
    assert!(placements(&state, B).is_empty());
}

#[test]
fn toggle_sticky_flips_active_window_sticky_state_and_emits_effect() {
    let mut state = state();
    let window_id = WindowId::new(1);
    state
        .record_focus(Some(window_id))
        .expect("focus a known window");
    assert!(!state.window(window_id).unwrap().is_sticky());

    // 1st toggle: false -> true
    let effects = apply_command(&mut state, Command::ToggleSticky).unwrap();
    assert_eq!(
        effects,
        vec![Effect::SetWindowSticky {
            window: window_id,
            sticky: true,
        }]
    );
    assert!(state.window(window_id).unwrap().is_sticky());

    // 2nd toggle: true -> false, fixes workspace to state.workspace
    state.workspace = WorkspaceId::new(5);
    let effects = apply_command(&mut state, Command::ToggleSticky).unwrap();
    assert_eq!(
        effects,
        vec![Effect::SetWindowSticky {
            window: window_id,
            sticky: false,
        }]
    );
    let snapshot = state.window(window_id).unwrap();
    assert!(!snapshot.is_sticky());
    assert_eq!(
        snapshot.observed.membership,
        WindowMembership::One(WorkspaceId::new(5))
    );
}

#[test]
fn toggle_sticky_fails_when_no_active_window() {
    let mut state = state();
    state.record_focus(None).expect("focus a known window");
    assert_eq!(
        apply_command(&mut state, Command::ToggleSticky).unwrap_err(),
        CoreError::NoActiveWindow
    );
}
