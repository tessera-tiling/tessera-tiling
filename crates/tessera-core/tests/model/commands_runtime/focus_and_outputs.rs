// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

#[test]
fn focus_main_returns_to_secondary() {
    let mut state = state();
    apply_command(&mut state, Command::FocusMain).unwrap();
    apply_command(&mut state, Command::FocusMain).unwrap();
    assert_eq!(state.active_window(), Some(WindowId::new(2)));
}

#[test]
fn circular_focus_without_focus_starts_at_first_window() {
    let mut state = state();
    state.record_focus(None).expect("focus a known window");
    apply_command(&mut state, Command::Focus(Direction::Clockwise)).unwrap();
    assert_eq!(state.active_window(), Some(WindowId::new(1)));
}

#[test]
fn tiling_pause_and_window_limit_are_enforced_by_placement_policy() {
    let mut state = state();
    state.update_policy(|policy| policy.window_max_count = 1);
    assert_eq!(
        state.placements_for_output(OutputId::new(0)).unwrap().len(),
        1
    );
    apply_command(&mut state, Command::DisableTiling).unwrap();
    assert!(
        state
            .placements_for_output(OutputId::new(0))
            .unwrap()
            .is_empty()
    );
    assert!(
        apply_command(&mut state, Command::ExpandMain)
            .unwrap()
            .iter()
            .all(|effect| !matches!(effect, Effect::ApplyFrames { .. }))
    );
}

#[test]
fn new_windows_to_main_is_consumed_by_add_window() {
    let mut state = state();
    state.update_policy(|policy| policy.new_windows_to_main = true);
    let mut window = state.window(WindowId::new(1)).unwrap().clone();
    window.observed.id = WindowId::new(5);
    apply_command(&mut state, Command::AddWindow(Box::new(window))).unwrap();
    assert_eq!(
        state
            .area_members(state.workspace, OutputId::new(0))
            .first()
            .copied(),
        Some(WindowId::new(5))
    );
}

#[test]
fn screen_focus_restores_history_and_empty_outputs_remain_navigable() {
    let mut state = state();
    apply_command(&mut state, Command::FocusScreen(ScreenTarget::Next)).unwrap();
    apply_command(&mut state, Command::SetActiveWindow(Some(WindowId::new(4)))).unwrap();
    apply_command(&mut state, Command::FocusScreen(ScreenTarget::Previous)).unwrap();
    assert_eq!(state.active_window(), Some(WindowId::new(2)));
    apply_command(&mut state, Command::FocusScreen(ScreenTarget::Next)).unwrap();
    assert_eq!(state.active_window(), Some(WindowId::new(4)));
    apply_command(&mut state, Command::RemoveWindow(WindowId::new(3))).unwrap();
    apply_command(&mut state, Command::RemoveWindow(WindowId::new(4))).unwrap();
    apply_command(&mut state, Command::FocusScreen(ScreenTarget::Previous)).unwrap();
    assert_eq!(
        apply_command(&mut state, Command::FocusScreen(ScreenTarget::Next)).unwrap(),
        vec![Effect::FocusOutput {
            output: OutputId::new(1)
        }]
    );
    apply_command(&mut state, Command::FocusScreen(ScreenTarget::Next)).unwrap();
    assert_eq!(state.active_window(), Some(WindowId::new(2)));
}

#[test]
fn screen_order_and_index_are_unambiguous() {
    let mut state = state();
    state.outputs.reverse();
    apply_command(&mut state, Command::FocusScreen(ScreenTarget::Index(0))).unwrap();
    assert_eq!(state.active_window(), Some(WindowId::new(3)));
    assert_atomic(
        &mut state,
        Command::FocusScreen(ScreenTarget::Index(2)),
        CoreError::InvalidScreenIndex(2),
    );
}

#[test]
fn throw_screen_has_platform_effect_and_both_reflows_even_for_floating() {
    let mut state = state();
    state
        .window_mut(WindowId::new(2))
        .unwrap()
        .model
        .set_user_float(true);
    let effects = apply_command(&mut state, Command::ThrowScreen(ScreenTarget::Next)).unwrap();
    assert_eq!(
        effects[0],
        Effect::MoveWindowToOutput {
            window: WindowId::new(2),
            output: OutputId::new(1),
            operation: crate::model::commands_support::move_operation(&effects, WindowId::new(2)),
        }
    );
    assert_eq!(
        effects
            .iter()
            .filter(|effect| matches!(effect, Effect::MoveWindowToOutput { .. }))
            .count(),
        1,
        "the throw must not emit the transfer twice"
    );
    assert_eq!(
        effects
            .iter()
            .filter(|effect| matches!(effect, Effect::ApplyFrames { .. }))
            .count(),
        2
    );
    assert_eq!(
        state
            .area_members(state.workspace, OutputId::new(1))
            .last()
            .copied(),
        Some(WindowId::new(2))
    );
    assert_eq!(
        state.window(WindowId::new(2)).unwrap().output(),
        OutputId::new(1)
    );
}

/// The output that refuses its windows is left to the session, which applies the overflow
/// policy to it; the other output gets its frames from the same command.
#[test]
fn a_throw_to_an_output_that_refuses_its_windows_still_places_the_source() {
    let mut state = state();
    state.set_work_area(OutputId::new(1), Rect::new(1000, 0, 1, 1).unwrap());
    let effects = apply_command(&mut state, Command::ThrowScreen(ScreenTarget::Next)).unwrap();
    let source = OutputId::new(0);
    assert!(
        matches!(&effects[1], Effect::ApplyFrames { output, .. } if *output == source),
        "{effects:?}"
    );
    let output = OutputId::new(1);
    assert_eq!(effects.last(), Some(&Effect::Retile { output }));
    assert!(!state.tiled_window_ids(output).is_empty());
}

#[test]
fn swap_main_remembers_previous_main_not_previous_focus() {
    let mut state = state();
    // The initial main has no previous main: do not guess a secondary window.
    state
        .record_focus(Some(WindowId::new(1)))
        .expect("focus a known window");
    assert_eq!(
        apply_command(&mut state, Command::SwapMain).unwrap(),
        Vec::<Effect>::new()
    );
    apply_command(&mut state, Command::SetActiveWindow(Some(WindowId::new(2)))).unwrap();
    apply_command(&mut state, Command::SwapMain).unwrap();
    assert_eq!(
        state
            .area_members(state.workspace, OutputId::new(0))
            .first()
            .copied(),
        Some(WindowId::new(2))
    );
    assert_eq!(state.active_window(), Some(WindowId::new(2)));
    apply_command(&mut state, Command::SwapMain).unwrap();
    assert_eq!(
        state
            .area_members(state.workspace, OutputId::new(0))
            .first()
            .copied(),
        Some(WindowId::new(1))
    );
    assert_eq!(state.active_window(), Some(WindowId::new(2)));
}

#[test]
fn focus_memory_is_scoped_and_removed_windows_are_not_resurrected() {
    let mut state = state();
    apply_command(&mut state, Command::FocusMain).unwrap();
    apply_command(&mut state, Command::RemoveWindow(WindowId::new(2))).unwrap();
    apply_command(&mut state, Command::FocusMain).unwrap();
    assert_eq!(state.active_window(), Some(WindowId::new(1)));
    apply_command(&mut state, Command::FocusScreen(ScreenTarget::Next)).unwrap();
    apply_command(&mut state, Command::SetActiveWindow(Some(WindowId::new(4)))).unwrap();
    apply_command(&mut state, Command::FocusMain).unwrap();
    apply_command(&mut state, Command::FocusMain).unwrap();
    assert_eq!(state.active_window(), Some(WindowId::new(4)));
}

#[test]
fn navigation_still_works_while_tiling_is_paused() {
    let mut state = state();
    apply_command(&mut state, Command::DisableTiling).unwrap();
    apply_command(&mut state, Command::FocusMain).unwrap();
    apply_command(&mut state, Command::Focus(Direction::Clockwise)).unwrap();
    assert_eq!(state.active_window(), Some(WindowId::new(2)));
}

#[test]
fn previous_main_tracks_other_swap_commands_and_front_insertion() {
    let mut state = state();
    apply_command(&mut state, Command::Swap(Direction::Clockwise)).unwrap();
    apply_command(&mut state, Command::SwapMain).unwrap();
    assert_eq!(
        state
            .area_members(state.workspace, OutputId::new(0))
            .first()
            .copied(),
        Some(WindowId::new(1))
    );
    state.update_policy(|policy| policy.new_windows_to_main = true);
    let mut new_window = state.window(WindowId::new(1)).unwrap().clone();
    new_window.observed.id = WindowId::new(5);
    apply_command(&mut state, Command::AddWindow(Box::new(new_window))).unwrap();
    apply_command(&mut state, Command::SetActiveWindow(Some(WindowId::new(5)))).unwrap();
    apply_command(&mut state, Command::SwapMain).unwrap();
    assert_eq!(
        state
            .area_members(state.workspace, OutputId::new(0))
            .first()
            .copied(),
        Some(WindowId::new(1))
    );
}
