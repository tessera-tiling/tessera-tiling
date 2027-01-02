// SPDX-License-Identifier: GPL-3.0-or-later
//! [`Effect`]: what the reducer asks the runtime to do after a command.

use std::time::Duration;

use super::ForwardedCommand;
use crate::layout::{Placement, WindowId};
use crate::model::{OutputId, WorkspaceId};
use crate::observed::{MoveOperation, WindowMove};

/// An observable outcome the adapter must perform.
///
/// Effects are ordered: platform transfers precede frame application, HUD signals last.
#[derive(Clone, Debug, PartialEq)]
pub enum Effect {
    /// Apply these placements to one output.
    ApplyFrames {
        output: OutputId,
        placements: Vec<Placement>,
    },
    /// Re-observe the output's windows and tile them again.
    ///
    /// Emitted when the reducer cannot finalize frames from its snapshots, for
    /// example after a workspace switch where the adapter must enumerate the
    /// windows that became visible.
    Retile {
        output: OutputId,
    },
    /// Leave the output alone; its windows must keep their current frames.
    ///
    /// Emitted when a scope change drops an output, and when a command aimed at
    /// the focused window resolves to an output outside the scope. This is not
    /// an error.
    LeaveUntouched {
        output: OutputId,
    },
    /// The change is stored, and the windows of the output keep their frames because they have no
    /// room at any size: nothing moves until they fit.
    KeepCrowded {
        output: OutputId,
    },
    /// Minimize a window that exceeds `window-max-count`.
    ///
    /// Emitted before the output's `ApplyFrames`, in the order
    /// [`crate::window_limit::windows_to_minimize_for_output`] selects the
    /// windows ( minimizes before the
    /// reflow). The adapter owns the iconify operation.
    MinimizeWindow {
        window: WindowId,
    },
    ShowLayoutHud,
    FocusWindow {
        window: WindowId,
    },
    /// A follow-up owned by this move, withdrawn if that move is refused.
    AfterMove {
        movement: WindowMove,
        effect: Box<Self>,
    },
    /// Focus an empty output (the adapter decides how to focus its root surface).
    FocusOutput {
        output: OutputId,
    },
    /// Required even for floating windows, for which no tiled frame is emitted.
    MoveWindowToOutput {
        window: WindowId,
        output: OutputId,
        operation: MoveOperation,
    },
    SetWindowWorkspace {
        window: WindowId,
        workspace: WorkspaceId,
        operation: MoveOperation,
    },
    SetWindowSticky {
        window: WindowId,
        sticky: bool,
    },
    ActivateWorkspace {
        workspace: WorkspaceId,
    },
    /// Activate a workspace once `delay` has elapsed.
    ///
    /// The core never schedules anything: it states the intent and the delay,
    /// and the adapter owns the clock. The user is brought back to the
    /// source space one second after a throw.
    ///
    /// `waiting_on` is the space the user is on while the return waits. The
    /// adapter cancels the return when the user leaves it on their own.
    ActivateWorkspaceAfter {
        workspace: WorkspaceId,
        waiting_on: WorkspaceId,
        delay: Duration,
    },
    SetFocusFollowsMouse {
        enabled: bool,
    },
    SetTilingEnabled {
        enabled: bool,
    },
    SetNewWindowsToMain {
        enabled: bool,
    },
    Relaunch,
    ShowShortcuts,
    ReevaluateWindows,
    RestoreWindowPositions,
    /// Forward `command` to the active custom layout's `commands` table.
    ///
    /// Emitted for `command1`–`command4` and for the native main-pane commands
    /// (`expandMain`, `shrinkMain`, `increaseMain`, `decreaseMain`). The core
    /// does not track whether a JavaScript layout owns the arrangement, so an
    /// adapter without an active custom layout ignores this effect.
    ForwardToCustomLayout {
        command: ForwardedCommand,
        output: OutputId,
        workspace: WorkspaceId,
    },
    /// Captures and persists a rule for the currently focused window.
    SaveFocusedWindowRule {
        window: WindowId,
    },
}

impl Effect {
    /// Drops the actually refused operations and their follow-ups, and recomputes stale frames.
    pub fn after_refused_moves(
        rest: impl IntoIterator<Item = Self>,
        refused: &[WindowMove],
    ) -> Vec<Self> {
        rest.into_iter()
            .filter_map(|effect| match effect {
                Self::AfterMove { ref movement, .. }
                    if refused
                        .iter()
                        .any(|refused| refused.operation() == movement.operation()) =>
                {
                    None
                }
                Self::MoveWindowToOutput { ref operation, .. }
                | Self::SetWindowWorkspace { ref operation, .. }
                    if refused
                        .iter()
                        .any(|refused| refused.operation() == operation) =>
                {
                    None
                }
                Self::ApplyFrames { output, .. } => Some(Self::Retile { output }),
                other => Some(other),
            })
            .collect()
    }

    /// A delayed return remains a visit, including when owned by a move.
    pub fn returns_to_workspace(&self) -> bool {
        match self {
            Self::ActivateWorkspaceAfter { .. } => true,
            Self::AfterMove { effect, .. } => effect.returns_to_workspace(),
            _ => false,
        }
    }

    /// Whether carrying it out reads or moves a window, so it waits for a session that can.
    /// Every other effect runs without the desktop.
    pub fn needs_windows(&self) -> bool {
        match self {
            Self::ApplyFrames { .. }
            | Self::Retile { .. }
            | Self::MinimizeWindow { .. }
            | Self::FocusWindow { .. }
            | Self::AfterMove { .. }
            | Self::FocusOutput { .. }
            | Self::MoveWindowToOutput { .. }
            | Self::SetWindowWorkspace { .. }
            | Self::SetWindowSticky { .. }
            | Self::ActivateWorkspace { .. }
            | Self::ActivateWorkspaceAfter { .. }
            | Self::ReevaluateWindows
            | Self::RestoreWindowPositions
            | Self::ForwardToCustomLayout { .. }
            | Self::SaveFocusedWindowRule { .. } => true,
            Self::LeaveUntouched { .. }
            | Self::KeepCrowded { .. }
            | Self::ShowLayoutHud
            | Self::SetFocusFollowsMouse { .. }
            | Self::SetTilingEnabled { .. }
            | Self::SetNewWindowsToMain { .. }
            | Self::ShowShortcuts
            | Self::Relaunch => false,
        }
    }
}
