// SPDX-License-Identifier: GPL-3.0-or-later
//! The typed failure of the command layer.
//!
//! It lives apart from [`crate::commands`] so that [`crate::model`] can return
//! it without depending on the reducer.

use crate::geometry::Direction;
use crate::layout::{LayoutError, LayoutId, SizeAxis, WindowId};
use crate::model::OutputId;

/// Typed command-layer failure. Never localized; presentation crates map these
/// values to catalog keys.
#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error)]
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
    /// The proposed exchange or split would not fit its destination.
    #[error(transparent)]
    ExchangeRefused(Box<ExchangeRefusal>),
}

/// One participant of an exchange and its proposed one-based rank.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ExchangeDestination {
    pub window: WindowId,
    pub output: OutputId,
    pub rank: Option<usize>,
}

/// Facts from the failed candidate, before its order and splits are discarded.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ExchangeRefusal {
    pub output: OutputId,
    pub layout: LayoutId,
    pub reason: LayoutError,
    pub destinations: Vec<ExchangeDestination>,
    pub members: Vec<(WindowId, u32, u32)>,
    pub gaps: Option<u64>,
}

impl std::fmt::Display for ExchangeRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{:#?} on output {}: {}",
            self.layout,
            self.output.raw(),
            self.reason
        )?;
        for target in &self.destinations {
            write!(
                f,
                "; window {} to output {}",
                target.window.raw(),
                target.output.raw()
            )?;
            if let Some(rank) = target.rank {
                write!(f, " rank {rank}")?;
            }
        }
        if let Some(gaps) = self.gaps {
            write!(f, "; gaps {gaps}")?;
        }
        for &(id, width, height) in &self.members {
            write!(f, "; window {} minimum {width}x{height}", id.raw())?;
        }
        Ok(())
    }
}

impl std::error::Error for ExchangeRefusal {}

impl CoreError {
    /// An arrangement refused for lack of room, not an invalid command.
    #[must_use]
    pub fn is_size_refusal(&self) -> bool {
        matches!(self, Self::Layout(reason) if reason.is_refusal())
            || matches!(self, Self::ExchangeRefused(_))
    }

    /// Adds facts from a proposed arrangement that has not been committed.
    #[must_use]
    pub fn exchange(self, state: &crate::Session, output: OutputId, windows: &[WindowId]) -> Self {
        let Self::Layout(reason) = self else {
            return self;
        };
        if !reason.is_refusal() {
            return self;
        }
        let ids = state.allocation_order(output);
        let members = reason
            .floor_group()
            .and_then(|(_, range)| ids.get(range))
            .unwrap_or(&ids);
        let members: Vec<_> = members
            .iter()
            .map(|&id| {
                let floor = state.minimum_floor(id);
                (
                    id,
                    floor.width.max(state.policy.window_minimum_size.width),
                    floor.height.max(state.policy.window_minimum_size.height),
                )
            })
            .collect();
        let gaps = match reason {
            LayoutError::StripFloorsExceedArea { axis, required, .. } => {
                let minimum = members
                    .iter()
                    .map(|&(_, width, height)| {
                        u64::from(match axis {
                            SizeAxis::Width => width,
                            SizeAxis::Height => height,
                        })
                    })
                    .sum();
                Some(required.saturating_sub(minimum))
            }
            LayoutError::GroupFloorsExceedArea(group) => {
                Some(u64::from(group.gap) * group.parts.saturating_sub(1) as u64)
            }
            _ => None,
        };
        let destinations = windows
            .iter()
            .filter_map(|&window| {
                let output = state.window(window)?.output();
                let rank = state
                    .tiled_window_ids(output)
                    .iter()
                    .position(|&id| id == window)
                    .map(|rank| rank + 1);
                Some(ExchangeDestination {
                    window,
                    output,
                    rank,
                })
            })
            .collect();
        Self::ExchangeRefused(Box::new(ExchangeRefusal {
            output,
            layout: state.effective(Some(output)).layout(),
            reason,
            destinations,
            members,
            gaps,
        }))
    }
}
