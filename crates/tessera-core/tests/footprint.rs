// SPDX-License-Identifier: GPL-3.0-or-later
//! The footprint pins what the app applied before the classification moved
//! into the core: custom-layout reset and relayout reason.

use tessera_core::commands::{ScreenTarget, WorkspaceTarget};
use tessera_core::footprint::{
    ClearsCustom, CommandFootprint, RelayoutReason, TilingChange, footprint,
};
use tessera_core::geometry::Direction;
use tessera_core::layout::{LayoutId, LayoutOptions, WindowId};
use tessera_core::model::SlotLayout;
use tessera_core::observed::Window;
use tessera_core::{
    ArrangementMode, CardinalDirection, Command, LayoutMemory, OutputId, Session, TilingScope,
    WorkspaceId,
};

const WORKSPACE: WorkspaceId = WorkspaceId::new(3);

fn owes(clears: ClearsCustom, relayout: Option<RelayoutReason>) -> CommandFootprint {
    CommandFootprint {
        clears_custom_layout: clears,

        relayout,
        tiling: TilingChange::Unchanged,
    }
}

fn nothing() -> CommandFootprint {
    owes(ClearsCustom::Never, None)
}

#[test]
fn layout_choices_clear_the_custom_layout() {
    let both = owes(ClearsCustom::Always, None);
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
fn a_monitor_layout_leaves_the_custom_layout_of_the_focused_monitor() {
    let command = Command::SetWorkspaceOutputLayout {
        workspace: WORKSPACE,
        output: OutputId::new(1),
        layout: LayoutId::Wide,
    };
    assert_eq!(
        footprint(&command),
        owes(ClearsCustom::Never, Some(RelayoutReason::WorkspaceLayout),)
    );
}

#[test]
fn restoring_slot_options_owes_nothing() {
    let command = Command::RestoreSlotOptions {
        workspace: None,
        output: None,

        options: LayoutOptions::default(),
    };
    assert_eq!(footprint(&command), owes(ClearsCustom::Never, None));
}

#[test]
fn restoring_a_slot_retiles_but_chooses_and_saves_nothing() {
    let command = Command::RestoreSlot {
        workspace: None,
        output: None,

        entry: SlotLayout::default(),
    };
    assert_eq!(
        footprint(&command),
        owes(ClearsCustom::Never, Some(RelayoutReason::WorkspaceLayout))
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
            Some(RelayoutReason::WorkspaceLayout),
        )
    );
}

#[test]
fn switching_workspace_names_its_cause() {
    assert_eq!(
        footprint(&Command::SelectWorkspace(WORKSPACE)),
        owes(ClearsCustom::Never, Some(RelayoutReason::WorkspaceChanged),)
    );
}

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
        Command::RestoreWindowPositions,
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
fn pane_and_split_commands_change_layout_memory_and_the_arrangement() {
    use tessera_core::apply_command;
    for command in [
        Command::SetMainPaneRatio(0.6),
        Command::SetMainPaneCount(3),
        Command::EqualizeSplits,
        Command::ExpandMain,
        Command::ShrinkMain,
        Command::IncreaseMainPaneCount,
        Command::DecreaseMainPaneCount,
    ] {
        let mut state = Session::default();
        let options = &mut state.slot_mut(None).options;
        options.main_pane_ratio = 0.7;
        options.main_pane_count = 2;
        let workspace = state.workspace;
        let changed = apply_command(&mut state, command.clone()).unwrap().changed;
        assert_eq!(
            changed,
            tessera_core::commands::Changed {
                layouts: true,
                rearranged: true,
                workspaces: [workspace].into(),
                ..Default::default()
            },
            "{command:?}"
        );
        assert_eq!(footprint(&command), nothing());
    }
}

#[test]
fn preset_edits_change_only_presets() {
    use tessera_core::commands::{Applied, Changed};
    let mut state = Session::default();
    let before = state.clone();
    // Saving runs in the extension and reports its transition through Applied.
    state.presets.save("p", state.layout_preset());
    let saved = Applied::between(&before, &state, Vec::new()).changed;
    assert_eq!(
        saved,
        Changed {
            presets: true,
            ..Changed::default()
        }
    );
    let delete = Command::DeletePreset("p".into());
    assert_eq!(footprint(&Command::SavePreset("p".into())), nothing());
    assert_eq!(footprint(&delete), nothing());
    assert_eq!(
        tessera_core::apply_command(&mut state, delete)
            .unwrap()
            .changed,
        saved
    );
}

#[test]
fn both_window_limit_commands_change_only_policy() {
    let mut state = Session::default();
    let original = state.policy.window_max_count;
    for command in [
        Command::IncreaseWindowMaxCount,
        Command::DecreaseWindowMaxCount,
    ] {
        assert_eq!(footprint(&command), nothing());
        let changed = tessera_core::apply_command(&mut state, command)
            .unwrap()
            .changed;
        assert_eq!(
            changed,
            tessera_core::commands::Changed {
                policy: true,
                ..Default::default()
            }
        );
    }
    assert_eq!(state.policy.window_max_count, original);
}

#[test]
fn state_delta_covers_saved_domains() {
    use tessera_core::apply_command;
    let mut state = Session::default();
    state.workspaces = (0..=WORKSPACE.raw())
        .map(|i| tessera_core::observed::Workspace {
            id: WorkspaceId::new(i),
            name: i.to_string(),
        })
        .collect();
    state.count_known = true;
    state.presets.save("p", state.layout_preset());
    let mut change = |command| apply_command(&mut state, command).unwrap().changed;
    assert!(change(Command::SelectLayout(LayoutId::Wide)).layouts);
    assert!(change(Command::ExpandMain).layouts);
    assert!(
        change(Command::SetWorkspaceLayout {
            workspace: WORKSPACE,
            layout: LayoutId::Grid
        })
        .workspaces
        .contains(&WORKSPACE)
    );
    assert!(change(Command::IncreaseWindowMaxCount).policy);
    assert!(change(Command::DeletePreset("p".into())).presets);
    assert_eq!(change(Command::SetActiveWindow(None)), Default::default());
}
