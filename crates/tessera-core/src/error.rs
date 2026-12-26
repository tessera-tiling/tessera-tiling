// SPDX-License-Identifier: GPL-3.0-or-later
//! The typed failure of the command layer.
//!
//! It lives apart from [`crate::commands`] so that [`crate::model`] can return
//! it without depending on the reducer.

use crate::geometry::Direction;
use crate::layout::{LayoutError, WindowId};
use crate::model::OutputId;

/// Typed command-layer failure. Never localized; presentation crates map these
/// values to catalog keys.
#[derive(Clone, Copy, Debug, Eq, PartialEq, thiserror::Error)]
pub enum CoreError {
    #[error("unknown window {}", .0.raw())]
    UnknownWindow(WindowId),
    #[error("unknown output {}", .0.raw())]
    UnknownOutput(OutputId),
    #[error("no active window")]
    NoActiveWindow,
    /// The focused window's output has no tiled window to act on.
    #[error("no tiled window on the active output")]
    NoTiledWindows,
    /// No tiled window lies in the requested direction.
    #[error("no tiled window to the {0:?}")]
    NoWindowInDirection(Direction),
    /// The main pane count cannot be reduced further.
    #[error("main pane count must be at least 1")]
    InvalidMainPaneCount,
    /// The layout cycle needs at least one entry.
    #[error("the configured layout cycle must not be empty")]
    EmptyConfiguredLayouts,
    #[error("resize step must be between 0.01 and 1")]
    InvalidResizeStep,
    #[error("invalid screen index {0}")]
    InvalidScreenIndex(u32),
    #[error("no connected outputs")]
    NoOutputs,
    #[error("workspace topology unavailable")]
    WorkspaceTopologyUnavailable,
    #[error("invalid workspace index {0}")]
    InvalidWorkspace(u32),
    /// The output shows the same windows on every workspace: none of them can go to one.
    #[error("output {} shows the same windows on every workspace", .0.raw())]
    OutputWithoutWorkspaces(OutputId),
    #[error("unknown layout preset")]
    UnknownPreset,
    #[error("invalid layout preset name")]
    InvalidPresetName,
    /// The command is unavailable for this target or has no extension handler.
    #[error("command unavailable")]
    Unhandled,
    /// A layout request produced an invalid ratio, count, or geometry.
    #[error(transparent)]
    Layout(#[from] LayoutError),
}
