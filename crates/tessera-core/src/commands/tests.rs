// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use crate::actions::CustomCommand;
use crate::geometry::{CardinalDirection, Direction};
use crate::layout::{LayoutId, LayoutOptions, WindowId};
use crate::model::{
    ArrangementMode, LayoutMemory, LayoutSlot, OutputId, SlotLayout, TilingScope, WorkspaceId,
};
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
            slot: LayoutSlot {
                workspace: None,
                output: None,
            },
            options: LayoutOptions::default(),
        },
        Command::RestoreSlot {
            slot: LayoutSlot {
                workspace: None,
                output: None,
            },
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
    assert_eq!(names.len(), 64, "Command has 64 variants");
}
