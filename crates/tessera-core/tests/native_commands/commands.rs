// SPDX-License-Identifier: GPL-3.0-or-later
//! Contract tests for native command dispatch and state transitions.

use crate::native_commands::commands_support::apply_and_confirm as apply_command;
use tessera_core::commands::{Command, Direction};
use tessera_core::geometry::Rect;
use tessera_core::layout::{LayoutId, WindowId};
use tessera_core::model::{OutputId, Session, WorkspaceId};
use tessera_core::observed::Window;

const OUTPUT: OutputId = OutputId::new(0);

use crate::native_commands::windows::window_on;

fn app_window(id: u64) -> Window {
    let mut w = window_on(id, OUTPUT, WorkspaceId::new(0));
    w.observed.identity.instance = "test".into();
    w.observed.identity.class = "Test".into();
    w.observed.client = Rect::new(0, 0, 400, 300);
    w
}

fn state_with_windows(count: u64) -> Session {
    let mut state = Session::default();
    state.set_work_area(OUTPUT, Rect::new(0, 0, 1600, 900).unwrap());
    state.windows = (1..=count)
        .map(|id| {
            let w = app_window(id);
            (w.id(), w)
        })
        .collect();
    state
        .record_focus((count > 0).then_some(WindowId::new(1)))
        .expect("focus a known window");
    state
}

fn window_order(state: &Session) -> Vec<WindowId> {
    state.area_members(state.workspace, OUTPUT)
}

#[test]
fn cycling_layout_advances_and_wraps_configured_workspace_layout() {
    let mut state = state_with_windows(1);
    state
        .set_configured_layouts(vec![LayoutId::Tall, LayoutId::Wide, LayoutId::Column])
        .unwrap();

    apply_command(&mut state, Command::CycleLayout { forward: true }).unwrap();
    assert_eq!(state.effective(None).layout(), LayoutId::Wide);
    apply_command(&mut state, Command::CycleLayout { forward: true }).unwrap();
    assert_eq!(state.effective(None).layout(), LayoutId::Column);
    apply_command(&mut state, Command::CycleLayout { forward: true }).unwrap();
    assert_eq!(state.effective(None).layout(), LayoutId::Tall);
    apply_command(&mut state, Command::CycleLayout { forward: false }).unwrap();
    assert_eq!(state.effective(None).layout(), LayoutId::Column);
}

#[test]
fn focus_commands_move_focus_deterministically_through_tiled_windows() {
    let mut state = state_with_windows(3);
    let one = WindowId::new(1);
    let two = WindowId::new(2);
    let three = WindowId::new(3);

    apply_command(&mut state, Command::Focus(Direction::Clockwise)).unwrap();
    assert_eq!(state.active_window(), Some(two));
    apply_command(&mut state, Command::Focus(Direction::CounterClockwise)).unwrap();
    assert_eq!(state.active_window(), Some(one));
    apply_command(&mut state, Command::SetActiveWindow(Some(three))).unwrap();
    apply_command(&mut state, Command::FocusMain).unwrap();
    assert_eq!(state.active_window(), Some(one));
}

#[test]
fn swap_commands_reorder_managed_windows_in_both_directions_and_with_main() {
    let mut state = state_with_windows(3);
    let one = WindowId::new(1);
    let two = WindowId::new(2);
    let three = WindowId::new(3);

    apply_command(&mut state, Command::Swap(Direction::Clockwise)).unwrap();
    assert_eq!(window_order(&state), vec![two, one, three]);
    apply_command(&mut state, Command::Swap(Direction::CounterClockwise)).unwrap();
    assert_eq!(window_order(&state), vec![one, two, three]);
    apply_command(&mut state, Command::SetActiveWindow(Some(three))).unwrap();
    apply_command(&mut state, Command::SwapMain).unwrap();
    assert_eq!(window_order(&state), vec![three, two, one]);
}

#[test]
fn resize_commands_use_configured_step_and_clamp_to_ratio_bounds() {
    let mut state = state_with_windows(2);
    state.set_resize_step(0.2).unwrap();

    apply_command(&mut state, Command::ExpandMain).unwrap();
    assert!((state.effective(None).options.main_pane_ratio - 0.7).abs() < f64::EPSILON);
    apply_command(&mut state, Command::ShrinkMain).unwrap();
    assert!((state.effective(None).options.main_pane_ratio - 0.5).abs() < f64::EPSILON);

    apply_command(&mut state, Command::SetMainPaneRatio(0.94)).unwrap();
    apply_command(&mut state, Command::ExpandMain).unwrap();
    assert_eq!(state.effective(None).options.main_pane_ratio, 0.95);
    apply_command(&mut state, Command::SetMainPaneRatio(0.06)).unwrap();
    apply_command(&mut state, Command::ShrinkMain).unwrap();
    assert_eq!(state.effective(None).options.main_pane_ratio, 0.05);
}
