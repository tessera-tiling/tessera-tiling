// SPDX-License-Identifier: Elastic-2.0
use crate::common;
// Every core `Command` is either reachable through a tool or excluded on
// purpose. The `match` has no wildcard: a new `Command` variant fails the
// build here until someone decides which side it belongs to.

use tessera_control::Request;
use tessera_core::Command;
use tessera_core::geometry::Direction;
use tessera_core::mcp::ToolClass;
use tessera_mcp::tools::{registry, tool};

enum Parity {
    Mapped(&'static str),
    Excluded(&'static str),
}
use Parity::{Excluded, Mapped};

const NOT_AGENT: &str = "internal event mirroring observed backend state, not an agent intent";
const TOGGLE: &str = "toggles are non-idempotent; agents get the idempotent set_* form";
const SHORTCUT: &str =
    "user-interface action with no agent value (HUD, relaunch, windows put back, shortcut-only)";
const PREFERENCE: &str =
    "preference or persisted-layout change: belongs to the preferences UI, not to live control";

fn classify(command: &Command) -> Parity {
    match command {
        Command::AddWindow(_) | Command::RemoveWindow(_) | Command::SetActiveWindow(_) => {
            Excluded(NOT_AGENT)
        }
        Command::ReevaluateWindows | Command::RestoreArrangement(_) => Excluded(NOT_AGENT),
        // The same tool, with the argument that names the output.
        Command::OnOutput { command, .. } => classify(command),
        Command::SelectLayout(_) => Mapped("select_layout"),
        Command::CycleLayout { .. } => Mapped("cycle_layout"),
        Command::Focus(Direction::Clockwise | Direction::CounterClockwise)
        | Command::FocusCardinal(_) => Mapped("focus_direction"),
        Command::Swap(Direction::Clockwise | Direction::CounterClockwise)
        | Command::SwapCardinal(_) => Mapped("swap_direction"),
        Command::Focus(_) => Excluded("cardinal directions use focus_direction -> FocusCardinal"),
        Command::Swap(_) | Command::SwapFocused { .. } => {
            Excluded("cardinal directions use swap_direction -> SwapCardinal")
        }
        Command::FocusMain => Mapped("focus_main"),
        Command::SwapMain => Mapped("swap_main"),
        Command::ThrowWorkspace(_) => Mapped("throw_focused_to_workspace"),
        Command::SwapWindows { .. } => Mapped("swap_windows"),
        Command::SetMainPaneRatio(_) => Mapped("set_main_ratio"),
        Command::ShrinkMain | Command::ExpandMain => Mapped("adjust_main_pane"),
        Command::MoveWindowToOutput { .. } => Mapped("move_window_to_output"),
        Command::FocusWindow(_) => Mapped("focus_window"),
        Command::SetWindowFloating { .. } => Mapped("set_window_floating"),
        Command::SetWindowSticky { .. } => Mapped("set_window_sticky"),
        Command::MoveWindowToWorkspace { .. } => Mapped("move_window_to_workspace"),
        Command::AssignScratchpad => Mapped("assign_scratchpad"),
        Command::ToggleScratchpad => Mapped("toggle_scratchpad"),
        Command::ToggleZoomFocused => Mapped("toggle_zoom_focused"),
        Command::FocusPreviousWindow => Mapped("focus_previous_window"),
        Command::SelectPreviousWorkspace => Mapped("select_previous_workspace"),
        Command::TogglePresentationMode => Mapped("toggle_presentation_mode"),
        Command::EnableTiling | Command::DisableTiling => Mapped("set_tiling"),
        Command::ToggleLayout(_)
        | Command::ToggleFloat
        | Command::ToggleSticky
        | Command::ToggleTiling
        | Command::ToggleFocusFollowsMouse
        | Command::ToggleNewWindowsToMain => Excluded(TOGGLE),
        Command::FocusScreen(_) | Command::ThrowScreen(_) => Excluded(
            "screen targets are covered by output ids: use focus_window and move_window_to_output",
        ),
        Command::Relaunch
        | Command::RestoreWindowPositions
        | Command::ShowShortcuts
        | Command::DisplayLayoutHud
        | Command::CustomLayoutCommand(_) => Excluded(SHORTCUT),
        Command::IncreaseMainPaneCount
        | Command::DecreaseMainPaneCount
        | Command::IncreaseWindowMaxCount
        | Command::DecreaseWindowMaxCount => {
            Excluded("counts are layout-tuning preferences; add a tool when a skill needs one")
        }
        Command::SavePreset(_) => Mapped("save_preset"),
        Command::ApplyPreset(_) => Mapped("apply_preset"),
        Command::SetMainPaneCount(_) => Mapped("set_main_pane_count"),
        Command::SaveFocusedWindowRule => Mapped("save_focused_window_rule"),
        Command::EqualizeSplits => Mapped("equalize_splits"),
        Command::FlipBspSplit => Mapped("flip_bsp_split"),
        Command::FocusNextSameApp { .. } => Mapped("focus_same_app"),
        Command::SelectScope(_)
        | Command::SelectArrangement(_)
        | Command::SelectWorkspace(_)
        | Command::SetLayoutMemory(_)
        | Command::SetWorkspaceLayout { .. }
        | Command::SetWorkspaceOutputLayout { .. }
        | Command::RestoreSlotOptions { .. }
        | Command::RestoreSlot { .. }
        | Command::DeletePreset(_) => Excluded(PREFERENCE),
        Command::FocusMruBack => Excluded(SHORTCUT),
    }
}

#[test]
fn every_core_command_is_mapped_or_explicitly_excluded() {
    // classify() is exhaustive at compile time; here we pin the other
    // direction: every mutating tool builds a command that maps back to it, with every
    // argument it takes.
    for spec in registry().iter().filter(|s| s.class == ToolClass::Mutate) {
        let mut arguments = common::sample_arguments(spec.name);
        if spec.args.iter().any(|arg| arg.name == "output") {
            arguments["output"] = 1.into();
        }
        let request = spec.build(&arguments).unwrap();
        let command = match request {
            Request::Agent(tessera_control::AgentRequest::Mutate { command, .. }) => command,
            Request::Agent(tessera_control::AgentRequest::MutateBatch(commands)) => {
                assert_eq!(spec.name, "apply_batch");
                assert!(!commands.is_empty());
                continue;
            }
            // A discovered script is no core `Command`: the daemon resolves its key.
            Request::Agent(tessera_control::AgentRequest::SelectCustomLayout(key)) => {
                assert_eq!(
                    (spec.name, key.as_str()),
                    ("select_custom_layout", "spiral")
                );
                continue;
            }
            Request::Agent(tessera_control::AgentRequest::RestoreLastArrangement) => {
                assert_eq!(spec.name, "restore_last_arrangement");
                continue;
            }
            _ => panic!("{} does not mutate", spec.name),
        };
        match classify(&command) {
            Mapped(name) => {
                assert_eq!(name, spec.name, "{command:?}");
                assert!(tool(name).is_some(), "{name} is not in the registry");
            }
            Excluded(reason) => panic!("{} builds an excluded command: {reason}", spec.name),
        }
    }
}
