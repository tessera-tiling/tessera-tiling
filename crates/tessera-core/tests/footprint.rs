// SPDX-License-Identifier: GPL-3.0-or-later
//! The footprint pins what the app applied before the classification moved
//! into the core: custom-layout reset, persistence and relayout reason.

use tessera_core::commands::{ScreenTarget, WorkspaceTarget};
use tessera_core::footprint::{
    ClearsCustom, CommandFootprint, Persists, RelayoutReason, TilingChange, footprint,
};
use tessera_core::geometry::Direction;
use tessera_core::layout::{LayoutId, LayoutOptions, WindowId};
use tessera_core::model::{LayoutSlot, SlotLayout};
use tessera_core::observed::Window;
use tessera_core::{
    ArrangementMode, CardinalDirection, Command, LayoutMemory, OutputId, Session, TilingScope,
    WorkspaceId,
};

const WORKSPACE: WorkspaceId = WorkspaceId::new(3);

fn owes(
    clears: ClearsCustom,
    persists: Persists,
    relayout: Option<RelayoutReason>,
) -> CommandFootprint {
    CommandFootprint {
        clears_custom_layout: clears,
        persists,
        relayout,
        tiling: TilingChange::Unchanged,
    }
}

fn nothing() -> CommandFootprint {
    owes(ClearsCustom::Never, Persists::Nothing, None)
}

fn workspace_layouts() -> CommandFootprint {
    owes(ClearsCustom::Never, Persists::WorkspaceLayouts, None)
}

#[test]
fn layout_choices_clear_the_custom_layout_and_persist_both_slots() {
    let both = owes(
        ClearsCustom::Always,
        Persists::OutputAndWorkspaceLayouts,
        None,
    );
    for command in [
        Command::SelectLayout(LayoutId::Tall),
        Command::ToggleLayout(LayoutId::Tall),
        Command::CycleLayout { forward: true },
        Command::ApplyPreset("p".into()),
    ] {
        assert_eq!(footprint(&command), both, "{command:?}");
    }
}

#[test]
fn a_monitor_layout_keeps_the_custom_layout_and_persists() {
    let command = Command::SetWorkspaceOutputLayout {
        workspace: WORKSPACE,
        output: OutputId::new(1),
        layout: LayoutId::Wide,
    };
    assert_eq!(
        footprint(&command),
        owes(
            ClearsCustom::Never,
            Persists::WorkspaceLayout(WORKSPACE),
            Some(RelayoutReason::WorkspaceLayout),
        )
    );
}

#[test]
fn restoring_slot_options_owes_nothing() {
    let command = Command::RestoreSlotOptions {
        slot: LayoutSlot {
            workspace: None,
            output: None,
        },
        options: LayoutOptions::default(),
    };
    assert_eq!(
        footprint(&command),
        owes(ClearsCustom::Never, Persists::Nothing, None)
    );
}

#[test]
fn restoring_a_slot_retiles_but_chooses_and_saves_nothing() {
    let command = Command::RestoreSlot {
        slot: LayoutSlot {
            workspace: None,
            output: None,
        },
        entry: SlotLayout::default(),
    };
    assert_eq!(
        footprint(&command),
        owes(
            ClearsCustom::Never,
            Persists::Nothing,
            Some(RelayoutReason::WorkspaceLayout)
        )
    );
}

#[test]
fn a_workspace_layout_clears_only_while_its_workspace_is_active() {
    let command = Command::SetWorkspaceLayout {
        workspace: WORKSPACE,
        layout: LayoutId::Wide,
    };
    assert_eq!(
        footprint(&command),
        owes(
            ClearsCustom::WhenWorkspaceActive(WORKSPACE),
            Persists::WorkspaceLayout(WORKSPACE),
            Some(RelayoutReason::WorkspaceLayout),
        )
    );
}

#[test]
fn switching_workspace_persists_the_layouts_and_names_its_cause() {
    assert_eq!(
        footprint(&Command::SelectWorkspace(WORKSPACE)),
        owes(
            ClearsCustom::Never,
            Persists::WorkspaceLayouts,
            Some(RelayoutReason::WorkspaceChanged),
        )
    );
}

#[test]
fn main_pane_and_split_edits_persist_the_workspace_layouts() {
    for command in [
        Command::SetMainPaneRatio(0.5),
        Command::SetMainPaneCount(2),
        Command::EqualizeSplits,
        Command::ExpandMain,
        Command::ShrinkMain,
        Command::IncreaseMainPaneCount,
        Command::DecreaseMainPaneCount,
    ] {
        assert_eq!(footprint(&command), workspace_layouts(), "{command:?}");
    }
}

#[test]
fn preset_edits_persist_the_presets_only() {
    for command in [
        Command::SavePreset("p".into()),
        Command::DeletePreset("p".into()),
    ] {
        assert_eq!(
            footprint(&command),
            owes(ClearsCustom::Never, Persists::Presets, None),
            "{command:?}"
        );
    }
}

#[test]
fn window_limit_commands_persist_the_limit_only() {
    for command in [
        Command::IncreaseWindowMaxCount,
        Command::DecreaseWindowMaxCount,
    ] {
        assert_eq!(
            footprint(&command),
            owes(ClearsCustom::Never, Persists::WindowLimit, None),
            "{command:?}"
        );
    }
}

/// `SetLayoutMemory` and `SelectScope` have no saved key today, so they owe
/// nothing; the `workspace_layouts` app tests pin that a restart keeps what they
/// leave behind. The app saves the arrangement when a command changed it, because
/// `SetWorkspaceOutputLayout` changes it only at times.
#[test]
fn every_other_command_owes_nothing() {
    let window = WindowId::new(1);
    let output = OutputId::new(0);
    for command in [
        Command::AddWindow(Box::new(Window::new(window, output, WORKSPACE))),
        Command::RemoveWindow(window),
        Command::SetActiveWindow(None),
        Command::SwapFocused {
            direction: Direction::Left,
        },
        Command::Focus(Direction::Right),
        Command::Swap(Direction::Up),
        Command::FocusMain,
        Command::SwapMain,
        Command::FocusScreen(ScreenTarget::Next),
        Command::ThrowScreen(ScreenTarget::Previous),
        Command::ThrowWorkspace(WorkspaceTarget::Left),
        Command::ToggleFocusFollowsMouse,
        Command::ToggleNewWindowsToMain,
        Command::Relaunch,
        Command::ReevaluateWindows,
        Command::DisplayLayoutHud,
        Command::CustomLayoutCommand(tessera_core::actions::CustomCommand::Command1),
        Command::SwapWindows {
            left: window,
            right: window,
        },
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
        Command::MoveWindowToWorkspace {
            window,
            workspace: WORKSPACE,
        },
        Command::SelectScope(TilingScope::AllOutputs),
        Command::SelectArrangement(ArrangementMode::Shared),
        Command::SetLayoutMemory(LayoutMemory::Global),
        Command::DisableTiling,
        Command::ToggleZoomFocused,
        Command::AssignScratchpad,
        Command::ToggleScratchpad,
        Command::FocusCardinal(CardinalDirection::Left),
        Command::SwapCardinal(CardinalDirection::Right),
        Command::FocusPreviousWindow,
        Command::SelectPreviousWorkspace,
        Command::TogglePresentationMode,
        Command::FlipBspSplit,
        Command::FocusMruBack,
        Command::FocusNextSameApp { forward: true },
        Command::SaveFocusedWindowRule,
    ] {
        assert_eq!(footprint(&command), nothing(), "{command:?}");
    }
}

#[test]
fn only_enable_and_toggle_can_turn_tiling_on() {
    let mut session = Session::default();
    session.update_policy(|policy| policy.tiling_enabled = false);
    assert!(session.turns_tiling_on(&Command::EnableTiling));
    assert!(session.turns_tiling_on(&Command::ToggleTiling));
    assert!(!session.turns_tiling_on(&Command::DisableTiling));
    assert!(!session.turns_tiling_on(&Command::Relaunch));
    session.update_policy(|policy| policy.tiling_enabled = true);
    assert!(session.turns_tiling_on(&Command::EnableTiling));
    assert!(!session.turns_tiling_on(&Command::ToggleTiling));
}

#[test]
fn the_tiling_switches_name_how_they_turn_it_on() {
    for (command, tiling) in [
        (Command::EnableTiling, TilingChange::TurnsOn),
        (Command::ToggleTiling, TilingChange::Toggles),
    ] {
        assert_eq!(footprint(&command).tiling, tiling, "{command:?}");
        assert_eq!(
            footprint(&command),
            CommandFootprint {
                tiling,
                ..nothing()
            }
        );
    }
}

#[test]
fn a_command_on_another_output_owes_what_the_command_owes() {
    let output = OutputId::new(2);
    for inner in [
        Command::SelectLayout(LayoutId::Tall),
        Command::ToggleLayout(LayoutId::Tall),
        Command::CycleLayout { forward: false },
        Command::EnableTiling,
        Command::ExpandMain,
        Command::Relaunch,
    ] {
        let wrapped = Command::OnOutput {
            output,
            command: Box::new(inner.clone()),
        };
        assert_eq!(footprint(&wrapped), footprint(&inner), "{inner:?}");
    }
}

#[test]
fn state_delta_covers_saved_domains() {
    use tessera_core::{Session, commands::apply_with_changes as apply_command};
    let mut state = Session::default();
    for command in [
        Command::SelectLayout(LayoutId::Wide),
        Command::ExpandMain,
        Command::IncreaseWindowMaxCount,
    ] {
        let expected = footprint(&command).persists;
        let delta = apply_command(&mut state, command).unwrap().changed;
        match expected {
            Persists::WindowLimit => assert!(delta.policy),
            Persists::WorkspaceLayouts
            | Persists::WorkspaceLayout(_)
            | Persists::OutputAndWorkspaceLayouts => assert!(delta.layouts || delta.splits),
            Persists::Presets => assert!(delta.presets),
            Persists::Nothing => panic!(),
        }
    }
}
