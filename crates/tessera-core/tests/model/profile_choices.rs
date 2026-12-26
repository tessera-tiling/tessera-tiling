// SPDX-License-Identifier: GPL-3.0-or-later
//! Choices while a profile covers one monitor of a shared layout.

use tessera_core::commands::{Command, apply_command};
use tessera_core::geometry::Rect;
use tessera_core::layout::LayoutId::{Column, Tall, Wide};
use tessera_core::model::{LayoutChoice, OutputId, Session};

const A: OutputId = OutputId::new(0);
const B: OutputId = OutputId::new(1);

fn session(two: bool) -> Session {
    let mut state = Session::default();
    state.set_work_area(A, Rect::new(0, 0, 1000, 800).unwrap());
    if two {
        state.set_work_area(B, Rect::new(1000, 0, 1000, 800).unwrap());
    }
    state
        .set_configured_layouts(vec![Tall, Wide, Column])
        .unwrap();
    assert_eq!(state.command_output(), None);
    assert!(state.cover_with_profile_layout(A, Wide));
    state
}

#[test]
fn select_without_focus_shows_on_every_monitor_until_the_next_profile() {
    for two in [false, true] {
        let mut state = session(two);
        apply_command(&mut state, Command::SelectLayout(Column)).unwrap();
        for output in state.tiled_outputs() {
            assert_eq!(state.effective(Some(output)).layout(), Column);
        }
        state.end_profile_layouts();
        assert_eq!(state.effective(Some(A)).layout(), Column);
        assert!(state.cover_with_profile_layout(A, Wide));
        assert_eq!(state.effective(Some(A)).layout(), Wide);
    }
}

#[test]
fn cycle_without_focus_starts_from_the_only_monitor_or_the_shared_layout() {
    for (two, next) in [(false, Column), (true, Wide)] {
        let mut state = session(two);
        apply_command(&mut state, Command::CycleLayout { forward: true }).unwrap();
        for output in state.tiled_outputs() {
            assert_eq!(state.effective(Some(output)).layout(), next);
        }
        assert!(!state.cover_with_profile_layout(A, Column));
        state.end_profile_layouts();
        assert_eq!(state.effective(None).layout(), next);
        assert!(state.cover_with_profile_layout(A, Column));
    }
}

#[test]
fn toggle_back_without_focus_returns_to_the_visible_layout() {
    let mut state = session(false);
    for _ in 0..2 {
        apply_command(&mut state, Command::ToggleLayout(Column)).unwrap();
    }
    assert_eq!(state.effective(None).layout(), Wide);
    assert_eq!(state.effective(Some(A)).layout(), Wide);
}

#[test]
fn script_without_focus_reaches_every_monitor_until_the_next_profile() {
    for two in [false, true] {
        let mut state = session(two);
        state.set_layout_choice(None, LayoutChoice::Custom("spiral".to_owned()));
        for output in state.tiled_outputs() {
            assert_eq!(state.custom_layout_key(Some(output)), Some("spiral"));
        }
        state.end_profile_layouts();
        assert_eq!(state.custom_layout_key(Some(A)), Some("spiral"));
        assert!(state.cover_with_profile_layout(A, Wide));
        assert_eq!(state.custom_layout_key(Some(A)), None);
    }
}

#[test]
fn only_a_choice_on_the_covered_monitor_supersedes_its_profile() {
    for (output, shown) in [(A, Column), (B, Wide)] {
        let mut state = session(true);
        let command = Command::OnOutput {
            output,
            command: Box::new(Command::SelectLayout(Column)),
        };
        apply_command(&mut state, command).unwrap();
        assert_eq!(state.effective(Some(A)).layout(), shown);
        assert_eq!(state.effective(Some(B)).layout(), Column);
        assert_eq!(state.effective(None).layout(), Column);
    }
}

#[test]
fn main_pane_changes_without_focus_leave_the_profile_in_place() {
    let mut state = session(false);
    apply_command(&mut state, Command::SetMainPaneCount(2)).unwrap();
    assert_eq!(state.effective(Some(A)).layout(), Wide);
    assert_eq!(state.effective(None).options.main_pane_count, 2);
}

#[test]
fn an_excluded_monitor_keeps_its_profile() {
    use tessera_core::model::TilingScope;

    let mut state = session(true);
    state.update_policy(|policy| policy.scope = TilingScope::Output(B));
    apply_command(&mut state, Command::SelectLayout(Column)).unwrap();
    assert_eq!(state.effective(Some(A)).layout(), Wide);
    assert_eq!(state.effective(Some(B)).layout(), Column);
}
