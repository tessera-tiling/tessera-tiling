// SPDX-License-Identifier: GPL-3.0-or-later
//! The typed failure of the command layer.
//!
//! It lives apart from [`crate::commands`] so that [`crate::model`] can return
//! it without depending on the reducer.

use crate::geometry::Direction;
use crate::layout::{LayoutError, LayoutId, SizeAxis, WindowId};
use crate::model::OutputId;
use crate::overflow::{LearnedMaximum, LearnedMinimum};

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
    pub original_output: Option<OutputId>,
    pub original_rank: Option<usize>,
    pub output: OutputId,
    pub rank: Option<usize>,
}

/// Bounds supplied by each owner, before resolving them for allocation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct WindowLimitProvenance {
    pub window: WindowId,
    pub configured: LearnedMinimum,
    pub declared_minimum: Option<LearnedMinimum>,
    pub learned_minimum: Option<LearnedMinimum>,
    pub declared_maximum: Option<LearnedMaximum>,
    pub learned_maximum: Option<LearnedMaximum>,
}
/// Facts from the failed candidate, before its order and splits are discarded.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ExchangeRefusal {
    pub output: OutputId,
    pub layout: LayoutId,
    pub reason: LayoutError,
    pub destinations: Vec<ExchangeDestination>,
    pub members: Vec<(WindowId, u32, u32)>,
    pub limits: Vec<WindowLimitProvenance>,
    pub gaps: Option<u64>,
}
impl ExchangeRefusal {
    /// Members with established minimums on a refused simple strip.
    pub fn conflicting_members(&self) -> Option<(crate::layout::SizeAxis, Vec<WindowId>)> {
        match &self.reason {
            LayoutError::GroupFloorsExceedArea(group) => {
                (!group.contributors.is_empty()).then(|| (group.axis, group.contributors.clone()))
            }
            LayoutError::StripFloorsExceedArea { axis, .. } => {
                let members: Vec<_> = self
                    .members
                    .iter()
                    .filter_map(|&(id, width, height)| {
                        let size = match axis {
                            crate::layout::SizeAxis::Width => width,
                            crate::layout::SizeAxis::Height => height,
                        };
                        (size != 0).then_some(id)
                    })
                    .collect();
                (!members.is_empty()).then_some((*axis, members))
            }
            _ => None,
        }
    }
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
            write!(f, "; window {}", target.window.raw())?;
            if let Some(output) = target.original_output {
                write!(f, " from output {}", output.raw())?;
                if let Some(rank) = target.original_rank {
                    write!(f, " rank {rank}")?;
                }
            }
            write!(f, " to output {}", target.output.raw())?;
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
        for limit in &self.limits {
            write!(f, "; window {} bounds:", limit.window.raw())?;
            for (label, value) in [
                (
                    "configured",
                    (!limit.configured.is_unknown()).then_some(limit.configured),
                ),
                ("declared", limit.declared_minimum),
                ("learned", limit.learned_minimum),
            ] {
                if let Some(min) = value {
                    write!(f, " {label} {}x{}", min.width, min.height)?;
                }
            }
            for (label, value) in [
                ("declared", limit.declared_maximum),
                ("learned", limit.learned_maximum),
            ] {
                if let Some(max) = value {
                    write!(f, " {label} maximum {}x{}", max.width, max.height)?;
                }
            }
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

    /// Adds original ranks from the committed order, not the rejected candidate.
    #[must_use]
    pub fn with_exchange_origin(mut self, before: &crate::Session) -> Self {
        if let Self::ExchangeRefused(facts) = &mut self {
            for participant in &mut facts.destinations {
                if let Some(window) = before.window(participant.window) {
                    let output = window.output();
                    participant.original_output = Some(output);
                    participant.original_rank = before
                        .tiled_window_ids(output)
                        .iter()
                        .position(|&id| id == participant.window)
                        .map(|rank| rank + 1);
                }
            }
        }
        self
    }

    /// Adds facts from a proposed arrangement that has not been committed.
    #[must_use]
    pub fn exchange(self, state: &crate::Session, output: OutputId, windows: &[WindowId]) -> Self {
        let Self::Layout(reason) = self else {
            return self;
        };
        if !reason.is_refusal() {
            return Self::Layout(reason);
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
        let limits = members
            .iter()
            .filter_map(|&(id, _, _)| {
                let model = &state.window(id)?.model;
                let configured = state.policy.window_minimum_size;
                Some(WindowLimitProvenance {
                    window: id,
                    configured: LearnedMinimum {
                        width: configured.width,
                        height: configured.height,
                    },
                    declared_minimum: model.declared_minimum,
                    learned_minimum: model.learned_minimum,
                    declared_maximum: model.declared_maximum,
                    learned_maximum: model.learned_maximum,
                })
            })
            .collect();
        let gaps = match &reason {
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
                    original_output: None,
                    original_rank: None,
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
            limits,
            gaps,
        }))
    }
}
