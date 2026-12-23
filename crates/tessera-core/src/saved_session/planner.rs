// SPDX-License-Identifier: GPL-3.0-or-later
//! Plans the steps that bring one matched window to its saved placement.

use crate::geometry::Rect;
use crate::model::{OutputId, Session, WorkspaceId};
use crate::observed::Window;

use super::{RestoreOutcome, SessionEntry, SlotPlacement, WindowStateFlags, tiled_order};

/// One change a window needs, in the order the steps are listed.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PlacementStep {
    MoveToOutput(OutputId),
    MoveToWorkspace(WorkspaceId),
    SetFloating(bool),
    /// The absolute frame of a floating window.
    Frame(Rect),
    /// The tiled slot, from the first, in the window's area.
    SlotOrder(u16),
    SetState(WindowStateFlags),
}

/// The steps for one entry and the outcome once they are applied and observed.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EntryPlan {
    pub steps: Vec<PlacementStep>,
    pub outcome: RestoreOutcome,
}

/// Plans the steps that move `window` to where `entry` was saved, leaving out what
/// already holds.
///
/// A saved output that is gone falls back to the primary output, then to the
/// first one, and is reported. A saved workspace is restored only when
/// `workspace_moves` is true and the output has workspaces; otherwise it is
/// reported and the other steps still apply.
pub fn plan_entry(
    entry: &SessionEntry,
    window: &Window,
    session: &Session,
    workspace_moves: bool,
) -> EntryPlan {
    let saved_output = session
        .outputs
        .iter()
        .find(|output| output.key == entry.output);
    let target = saved_output
        .or_else(|| session.outputs.iter().find(|output| output.primary))
        .or_else(|| session.outputs.first());
    let workspace_moves =
        workspace_moves && !target.is_some_and(|output| session.spans_workspaces(output.id));
    let mut steps = Vec::new();
    let mut moved = false;
    if let Some(target) = target
        && target.id != window.output()
    {
        steps.push(PlacementStep::MoveToOutput(target.id));
        moved = true;
    }
    if let Some(saved) = &entry.workspace
        && workspace_moves
    {
        let workspace = WorkspaceId::new(saved.index);
        if workspace != window.observed.membership.workspace_or(session.workspace) {
            steps.push(PlacementStep::MoveToWorkspace(workspace));
            moved = true;
        }
    }
    match entry.slot {
        SlotPlacement::Tiled { order } => {
            if window.is_floating() {
                steps.push(PlacementStep::SetFloating(false));
            }
            if moved || tiled_order(session, window) != Some(order) {
                steps.push(PlacementStep::SlotOrder(order));
            }
        }
        SlotPlacement::Floating { frame } => {
            if !window.is_floating() {
                steps.push(PlacementStep::SetFloating(true));
            }
            let area = target.and_then(|output| session.output_work_area(output.id));
            if let Some(rect) = frame.zip(area).and_then(|(frame, area)| frame.within(area))
                && window.observed.frame != Some(rect)
            {
                steps.push(PlacementStep::Frame(rect));
            }
        }
    }
    if entry.state.platform_state_differs(window) || entry.state.sticky != window.is_sticky() {
        steps.push(PlacementStep::SetState(entry.state));
    }
    let outcome = if saved_output.is_none() {
        RestoreOutcome::OutputMissing {
            fallback: target.map(|output| output.key.clone()),
        }
    } else if entry.workspace.is_some() && !workspace_moves {
        RestoreOutcome::WorkspaceUnsupported
    } else if steps.is_empty() {
        RestoreOutcome::AlreadyPlaced
    } else {
        RestoreOutcome::Placed
    };
    EntryPlan { steps, outcome }
}
