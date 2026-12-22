// SPDX-License-Identifier: GPL-3.0-or-later
//! What a command owes the session besides changing state: whether it drops
//! the custom layout, what it persists and why the layout is recomputed.
//!
//! One exhaustive `match` with no wildcard arm: a new [`Command`] variant does
//! not compile until it is classified here, so no input path can forget a step
//! another one performs.

use crate::{Command, Session, WorkspaceId};

/// Whether the command replaces the custom layout in use.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ClearsCustom {
    Never,
    Always,
    /// Only while this workspace is the active one.
    WhenWorkspaceActive(WorkspaceId),
}

/// What the command owes the saved configuration.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Persists {
    Nothing,
    /// The saved layout presets.
    Presets,
    /// The window limit (`window-max-count`).
    WindowLimit,
    /// The per-workspace layouts.
    WorkspaceLayouts,
    /// The layouts of one workspace only.
    WorkspaceLayout(WorkspaceId),
    /// The per-output layouts and the per-workspace layouts.
    OutputAndWorkspaceLayouts,
}

/// Why the layout is recomputed, when the command names a cause.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RelayoutReason {
    WorkspaceChanged,
    WorkspaceLayout,
}

/// How the command can switch global tiling on.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TilingChange {
    /// Never turns tiling on.
    Unchanged,
    /// Turns tiling on whatever the current state.
    TurnsOn,
    /// Turns tiling on only while it is off.
    Toggles,
}

/// The side effects one command owes, decided in the core.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CommandFootprint {
    pub clears_custom_layout: ClearsCustom,
    pub persists: Persists,
    pub relayout: Option<RelayoutReason>,
    pub tiling: TilingChange,
}

impl CommandFootprint {
    const NONE: Self = Self {
        clears_custom_layout: ClearsCustom::Never,
        persists: Persists::Nothing,
        relayout: None,
        tiling: TilingChange::Unchanged,
    };

    const fn persisting(persists: Persists) -> Self {
        Self {
            persists,
            ..Self::NONE
        }
    }
}

/// Classifies `command`. The match is exhaustive on purpose.
pub fn footprint(command: &Command) -> CommandFootprint {
    use Command::*;
    match command {
        // Retargets the inner command at another output; it owes what the inner one owes.
        OnOutput { command, .. } => footprint(command),
        SelectLayout(_) | ToggleLayout(_) | CycleLayout { .. } | ApplyPreset(_) => {
            CommandFootprint {
                clears_custom_layout: ClearsCustom::Always,
                persists: Persists::OutputAndWorkspaceLayouts,
                relayout: None,
                tiling: TilingChange::Unchanged,
            }
        }
        SetWorkspaceLayout { workspace, .. } => CommandFootprint {
            clears_custom_layout: ClearsCustom::WhenWorkspaceActive(*workspace),
            persists: Persists::WorkspaceLayout(*workspace),
            relayout: Some(RelayoutReason::WorkspaceLayout),
            tiling: TilingChange::Unchanged,
        },
        SetWorkspaceOutputLayout { workspace, .. } => CommandFootprint {
            clears_custom_layout: ClearsCustom::Never,
            persists: Persists::WorkspaceLayout(*workspace),
            relayout: Some(RelayoutReason::WorkspaceLayout),
            tiling: TilingChange::Unchanged,
        },
        RestoreSlotOptions { .. } => CommandFootprint::NONE,
        RestoreSlot { .. } => CommandFootprint {
            relayout: Some(RelayoutReason::WorkspaceLayout),
            ..CommandFootprint::NONE
        },
        SelectWorkspace(_) => CommandFootprint {
            relayout: Some(RelayoutReason::WorkspaceChanged),
            ..CommandFootprint::persisting(Persists::WorkspaceLayouts)
        },
        SetMainPaneRatio(_)
        | SetMainPaneCount(_)
        | EqualizeSplits
        | ExpandMain
        | ShrinkMain
        | IncreaseMainPaneCount
        | DecreaseMainPaneCount => CommandFootprint::persisting(Persists::WorkspaceLayouts),
        ToggleTiling => CommandFootprint {
            tiling: TilingChange::Toggles,
            ..CommandFootprint::NONE
        },
        EnableTiling => CommandFootprint {
            tiling: TilingChange::TurnsOn,
            ..CommandFootprint::NONE
        },
        SavePreset(_) | DeletePreset(_) => CommandFootprint::persisting(Persists::Presets),
        IncreaseWindowMaxCount | DecreaseWindowMaxCount => {
            CommandFootprint::persisting(Persists::WindowLimit)
        }
        AddWindow(_)
        | RemoveWindow(_)
        | SetActiveWindow(_)
        | SwapFocused { .. }
        | Focus(_)
        | Swap(_)
        | FocusMain
        | SwapMain
        | FocusScreen(_)
        | ThrowScreen(_)
        | ThrowWorkspace(_)
        | ToggleFocusFollowsMouse
        | ToggleNewWindowsToMain
        | Relaunch
        | ReevaluateWindows
        | ShowShortcuts
        | DisplayLayoutHud
        | CustomLayoutCommand(_)
        | SwapWindows { .. }
        | ToggleFloat
        | ToggleSticky
        | MoveWindowToOutput { .. }
        | FocusWindow(_)
        | SetWindowFloating { .. }
        | SetWindowSticky { .. }
        | MoveWindowToWorkspace { .. }
        | SelectScope(_)
        | SelectArrangement(_)
        | SetLayoutMemory(_)
        | DisableTiling
        | ToggleZoomFocused
        | AssignScratchpad
        | ToggleScratchpad
        | FocusCardinal(_)
        | SwapCardinal(_)
        | FocusPreviousWindow
        | SelectPreviousWorkspace
        | TogglePresentationMode
        | FlipBspSplit
        | FocusMruBack
        | FocusNextSameApp { .. }
        | SaveFocusedWindowRule => CommandFootprint::NONE,
    }
}

impl Session {
    /// Whether `command` turns global tiling on from the current state.
    pub fn turns_tiling_on(&self, command: &Command) -> bool {
        match footprint(command).tiling {
            TilingChange::Unchanged => false,
            TilingChange::TurnsOn => true,
            TilingChange::Toggles => !self.policy.tiling_enabled,
        }
    }
}
