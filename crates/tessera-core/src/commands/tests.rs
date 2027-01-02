// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use crate::actions::CustomCommand;
use crate::geometry::{CardinalDirection, Direction};
use crate::layout::{LayoutId, LayoutOptions, WindowId};
use crate::model::{ArrangementMode, LayoutMemory, OutputId, SlotLayout, TilingScope, WorkspaceId};
use crate::observed::Window;

/// One value of every `Command` variant; [`every_command_is_listed_once`]
/// fails when a variant is added without a line here.
fn every_command() -> Vec<Command> {
    let window = WindowId::new(1);
    let output = OutputId::new(0);
    let workspace = WorkspaceId::new(0);
    vec![
        Command::AddWindow(Box::new(Window::new(window, output, workspace))),
        Command::RemoveWindow(window),
        Command::SetActiveWindow(None),
        Command::SelectLayout(LayoutId::Grid),
        Command::ToggleLayout(LayoutId::Grid),
        Command::CycleLayout { forward: true },
        Command::SwapFocused {
            direction: Direction::Clockwise,
        },
        Command::Focus(Direction::Clockwise),
        Command::Swap(Direction::Clockwise),
        Command::FocusMain,
        Command::SwapMain,
        Command::FocusScreen(ScreenTarget::Index(1)),
        Command::ThrowScreen(ScreenTarget::Index(1)),
        Command::ThrowWorkspace(WorkspaceTarget::Index(1)),
        Command::ToggleFocusFollowsMouse,
        Command::ToggleNewWindowsToMain,
        Command::Relaunch,
        Command::ReevaluateWindows,
        Command::ShowShortcuts,
        Command::RestoreWindowPositions,
        Command::DisplayLayoutHud,
        Command::CustomLayoutCommand(CustomCommand::Command1),
        Command::SwapWindows {
            left: window,
            right: WindowId::new(2),
        },
        Command::SetMainPaneRatio(0.5),
        Command::ShrinkMain,
        Command::ExpandMain,
        Command::IncreaseMainPaneCount,
        Command::DecreaseMainPaneCount,
        Command::ToggleFloat,
        Command::ToggleSticky,
        Command::MoveWindowToOutput { window, output },
        Command::FocusWindow(window),
        Command::SetWindowFloating {
            window,
            floating: true,
        },
        Command::SetWindowSticky {
            window,
            sticky: true,
        },
        Command::MoveWindowToWorkspace { window, workspace },
        Command::SelectScope(TilingScope::AllOutputs),
        Command::SelectArrangement(ArrangementMode::Shared),
        Command::SelectWorkspace(workspace),
        Command::SetLayoutMemory(LayoutMemory::Global),
        Command::SetWorkspaceLayout {
            workspace,
            layout: LayoutId::Grid,
        },
        Command::SetWorkspaceOutputLayout {
            workspace,
            output,
            layout: LayoutId::Grid,
        },
        Command::RestoreSlotOptions {
            workspace: None,
            output: None,

            options: LayoutOptions::default(),
        },
        Command::RestoreSlot {
            workspace: None,
            output: None,

            entry: SlotLayout::default(),
        },
        Command::ToggleTiling,
        Command::EnableTiling,
        Command::DisableTiling,
        Command::IncreaseWindowMaxCount,
        Command::DecreaseWindowMaxCount,
        Command::ToggleZoomFocused,
        Command::AssignScratchpad,
        Command::ToggleScratchpad,
        Command::FocusCardinal(CardinalDirection::Left),
        Command::SwapCardinal(CardinalDirection::Left),
        Command::FocusPreviousWindow,
        Command::SelectPreviousWorkspace,
        Command::TogglePresentationMode,
        Command::SavePreset("p".to_owned()),
        Command::ApplyPreset("p".to_owned()),
        Command::DeletePreset("p".to_owned()),
        Command::EqualizeSplits,
        Command::FlipBspSplit,
        Command::SetMainPaneCount(2),
        Command::FocusMruBack,
        Command::FocusNextSameApp { forward: true },
        Command::SaveFocusedWindowRule,
    ]
}

#[test]
fn only_saving_and_applying_a_preset_run_in_an_extension() {
    for command in every_command() {
        let unhandled = matches!(
            crate::apply_command(&mut crate::Session::default(), command.clone()),
            Err(crate::CoreError::Unhandled)
        );
        assert_eq!(runs_in_extension(&command), unhandled, "{command:?}");
        assert_eq!(
            unhandled,
            matches!(command, Command::SavePreset(_) | Command::ApplyPreset(_)),
            "{command:?}"
        );
    }
    let on_output = Command::OnOutput {
        output: OutputId::new(0),
        command: Box::new(Command::ApplyPreset("desk".into())),
    };
    assert!(runs_in_extension(&on_output));
}

#[test]
fn every_command_is_listed_once() {
    let names: std::collections::BTreeSet<_> = every_command()
        .iter()
        .map(|command| {
            format!("{command:?}")
                .split(['(', ' ', '{'])
                .next()
                .unwrap()
                .to_owned()
        })
        .collect();
    assert_eq!(names.len(), every_command().len());
    assert_eq!(names.len(), 65, "Command has 65 variants");
}

/// Commands that keep the windows of an output and may still leave them no room: they set the
/// session up or bring another arrangement in force, and the overflow policy settles the rest.
fn leaves_the_room_to_the_policy(command: &Command) -> bool {
    matches!(
        command,
        Command::SelectScope(_)
            | Command::SelectArrangement(_)
            | Command::RestoreSlotOptions { .. }
            | Command::RestoreSlot { .. }
    )
}

/// Three windows on output 0 in `layout`: `tall` needs `minimum` and each other one 3/7 of it.
fn tight(layout: LayoutId, focused: u64, tall: u64, minimum: (u32, u32)) -> crate::Session {
    let mut state = crate::Session::default();
    let (output, workspace) = (OutputId::new(0), WorkspaceId::new(0));
    let area = crate::geometry::Rect::new(0, 0, 1000, 800).unwrap();
    state.set_work_area(output, area);
    for id in 1..=3 {
        let window = Window::new(WindowId::new(id), output, workspace);
        crate::apply_command(&mut state, Command::AddWindow(Box::new(window))).unwrap();
    }
    crate::apply_command(&mut state, Command::SelectLayout(layout)).unwrap();
    state.record_focus(Some(WindowId::new(focused))).unwrap();
    let (width, height) = minimum;
    for id in 1..=3 {
        let part = if id == tall { 7 } else { 3 };
        let minimum = crate::overflow::LearnedMinimum {
            width: width * part / 7,
            height: height * part / 7,
        };
        state.record_learned_minimum(WindowId::new(id), minimum);
    }
    state
}

/// A new command that rearranges an output goes through `targets::rearrange`, or this fails.
#[test]
fn no_command_takes_the_room_of_an_output_that_keeps_its_windows() {
    let output = OutputId::new(0);
    let fits = |state: &crate::Session| crate::overflow::floors_fit(state, output);
    let mut taken = std::collections::BTreeSet::new();
    let mut directions = every_command();
    for direction in [
        Direction::Left,
        Direction::Right,
        Direction::Up,
        Direction::Down,
    ] {
        directions.push(Command::SwapFocused { direction });
    }
    for direction in [
        CardinalDirection::Right,
        CardinalDirection::Up,
        CardinalDirection::Down,
    ] {
        directions.push(Command::SwapCardinal(direction));
    }
    for layout in LayoutId::ALL {
        for (focused, tall) in (1..=3).flat_map(|f| (1..=3).map(move |t| (f, t))) {
            for minimum in [(0, 700), (700, 0), (0, 500), (400, 500)] {
                let before = tight(layout, focused, tall, minimum);
                if !fits(&before) {
                    continue;
                }
                for command in &directions {
                    let mut after = before.clone();
                    if crate::apply_command(&mut after, command.clone()).is_ok()
                        && after.tiled_window_ids(output).len() == 3
                        && !fits(&after)
                        && !leaves_the_room_to_the_policy(command)
                    {
                        taken.insert(format!("{command:?}"));
                    }
                }
            }
        }
    }
    assert!(taken.is_empty(), "{taken:#?}");
}

#[test]
fn a_picked_layout_without_room_is_refused() {
    let workspace = WorkspaceId::new(0);
    let output = OutputId::new(0);
    let layout = LayoutId::Column;
    let mut state = tight(LayoutId::Tall, 1, 1, (560, 0));
    state.workspaces.push(crate::observed::Workspace {
        id: workspace,
        name: "1".into(),
    });
    state.count_known = true;
    crate::apply_command(
        &mut state,
        Command::SelectArrangement(ArrangementMode::IndependentPerOutput),
    )
    .unwrap();
    let frames = state.placements_for_output(output).unwrap();
    for command in [
        Command::SetWorkspaceLayout { workspace, layout },
        Command::SetWorkspaceOutputLayout {
            workspace,
            output,
            layout,
        },
    ] {
        assert!(matches!(
            crate::apply_command(&mut state, command),
            Err(crate::CoreError::Layout(error)) if error.is_refusal()
        ));
        assert_eq!(state.placements_for_output(output).unwrap(), frames);
    }
}

#[test]
fn a_workspace_pick_only_refuses_a_monitor_that_loses_room() {
    let mut state = tight(LayoutId::Tall, 1, 1, (0, 0));
    let (a, b) = (OutputId::new(0), OutputId::new(1));
    let workspace = state.workspace;
    state.workspaces.push(crate::observed::Workspace {
        id: workspace,
        name: "1".into(),
    });
    state.count_known = true;
    state.set_work_area(b, crate::geometry::Rect::new(1000, 0, 1000, 800).unwrap());
    for id in 4..=6 {
        let window = Window::new(WindowId::new(id), b, workspace);
        crate::apply_command(&mut state, Command::AddWindow(Box::new(window))).unwrap();
    }
    state.record_focus(Some(WindowId::new(1))).unwrap();
    let pick = Command::SetWorkspaceLayout {
        workspace,
        layout: LayoutId::Column,
    };
    for width in [400, 600] {
        for id in 4..=6 {
            state.record_learned_minimum(
                WindowId::new(id),
                crate::overflow::LearnedMinimum { width, height: 0 },
            );
        }
        let refusal = workspace_layout_refusal(&state, workspace, LayoutId::Column);
        if width == 400 {
            assert_eq!(refusal.unwrap().0, b);
            assert!(crate::apply_command(&mut state, pick.clone()).is_err());
            assert_eq!(state.effective(None).layout(), LayoutId::Tall);
        } else {
            assert!(refusal.is_none());
            let applied = crate::apply_command(&mut state, pick.clone()).unwrap();
            assert!(applied.effects.contains(&Effect::Retile { output: a }));
            assert!(applied.effects.contains(&Effect::KeepCrowded { output: b }));
            assert!(!applied.effects.contains(&Effect::Retile { output: b }));
        }
    }
}
