// SPDX-License-Identifier: GPL-3.0-or-later
//! The commands another party runs: the active custom layout, or an extension.

use super::Command;
use crate::actions::{CustomCommand, MainPaneCommand};

/// A command forwarded to the active custom layout: the closed set of
/// `command1`..`command4` and the native main-pane commands.
///
/// The adapter spells it (`AsRef<str>`) only at the worker boundary.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ForwardedCommand {
    Custom(CustomCommand),
    MainPane(MainPaneCommand),
}

impl From<CustomCommand> for ForwardedCommand {
    fn from(command: CustomCommand) -> Self {
        Self::Custom(command)
    }
}

impl From<MainPaneCommand> for ForwardedCommand {
    fn from(command: MainPaneCommand) -> Self {
        Self::MainPane(command)
    }
}

impl AsRef<str> for ForwardedCommand {
    fn as_ref(&self) -> &str {
        match self {
            Self::Custom(command) => command.as_ref(),
            Self::MainPane(command) => command.as_ref(),
        }
    }
}

/// Whether only an extension runs `command`: the reducer leaves it
/// [`CoreError::Unhandled`](super::CoreError::Unhandled). Matched without wildcards, so a new command
/// decides here.
pub fn runs_in_extension(command: &Command) -> bool {
    match command {
        Command::OnOutput { command, .. } => runs_in_extension(command),
        Command::SavePreset(_) | Command::ApplyPreset(_) => true,
        // Deleting a preset frees data the user already has.
        Command::DeletePreset(_)
        | Command::AddWindow(_)
        | Command::RemoveWindow(_)
        | Command::SetActiveWindow(_)
        | Command::SelectLayout(_)
        | Command::ToggleLayout(_)
        | Command::CycleLayout { .. }
        | Command::SwapFocused { .. }
        | Command::Focus(_)
        | Command::Swap(_)
        | Command::FocusMain
        | Command::SwapMain
        | Command::FocusScreen(_)
        | Command::ThrowScreen(_)
        | Command::ThrowWorkspace(_)
        | Command::ToggleFocusFollowsMouse
        | Command::ToggleNewWindowsToMain
        | Command::Relaunch
        | Command::ReevaluateWindows
        | Command::RestoreWindowPositions
        | Command::ShowShortcuts
        | Command::DisplayLayoutHud
        | Command::CustomLayoutCommand(_)
        | Command::SwapWindows { .. }
        | Command::SetMainPaneRatio(_)
        | Command::ShrinkMain
        | Command::ExpandMain
        | Command::IncreaseMainPaneCount
        | Command::DecreaseMainPaneCount
        | Command::ToggleFloat
        | Command::ToggleSticky
        | Command::MoveWindowToOutput { .. }
        | Command::FocusWindow(_)
        | Command::SetWindowFloating { .. }
        | Command::SetWindowSticky { .. }
        | Command::MoveWindowToWorkspace { .. }
        | Command::SelectScope(_)
        | Command::SelectArrangement(_)
        | Command::SelectWorkspace(_)
        | Command::SetLayoutMemory(_)
        | Command::SetWorkspaceLayout { .. }
        | Command::SetWorkspaceOutputLayout { .. }
        | Command::RestoreArrangement(_)
        | Command::RestoreSlotOptions { .. }
        | Command::RestoreSlot { .. }
        | Command::ToggleTiling
        | Command::EnableTiling
        | Command::DisableTiling
        | Command::IncreaseWindowMaxCount
        | Command::DecreaseWindowMaxCount
        | Command::ToggleZoomFocused
        | Command::AssignScratchpad
        | Command::ToggleScratchpad
        | Command::FocusCardinal(_)
        | Command::SwapCardinal(_)
        | Command::FocusPreviousWindow
        | Command::SelectPreviousWorkspace
        | Command::TogglePresentationMode
        | Command::EqualizeSplits
        | Command::FlipBspSplit
        | Command::SetMainPaneCount(_)
        | Command::FocusMruBack
        | Command::FocusNextSameApp { .. }
        | Command::SaveFocusedWindowRule => false,
    }
}
