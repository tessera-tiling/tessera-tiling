// SPDX-License-Identifier: GPL-3.0-or-later
//! Test-only conveniences over the core API, shared with `#[path]` by the test binaries that need them.
#![allow(dead_code)]

use tessera_core::CoreError;
use tessera_core::conciliation::Reconciliation;
use tessera_core::geometry::Rect;
use tessera_core::layout::Placement;
use tessera_core::model::{OutputId, Session, WorkspaceId};
use tessera_core::observed::Window;
use tessera_core::rules::{WindowRuleSet, workspace_ref_for};

/// Per-output placements for every output in scope, empty outputs included.
pub trait TileOutputs {
    fn try_tile_outputs(&self) -> Result<Vec<(OutputId, Vec<Placement>)>, CoreError>;
}

impl TileOutputs for Session {
    fn try_tile_outputs(&self) -> Result<Vec<(OutputId, Vec<Placement>)>, CoreError> {
        self.tiled_outputs()
            .into_iter()
            .map(|output| Ok((output, self.placements_for_output(output)?)))
            .collect()
    }
}

/// True when nothing is sent, failing, or awaited; explained frames count as converged.
pub trait Converged {
    fn converged(&self) -> bool;
}

impl Converged for Reconciliation {
    fn converged(&self) -> bool {
        self.corrections.is_empty() && self.divergences.is_empty() && self.pending.is_empty()
    }
}

/// Whether a rectangle completely contains another.
pub trait ContainsRect {
    fn contains_rect(self, other: Rect) -> bool;
}

impl ContainsRect for Rect {
    fn contains_rect(self, other: Rect) -> bool {
        let right_self = i64::from(self.x()) + i64::from(self.width());
        let right_other = i64::from(other.x()) + i64::from(other.width());
        let bottom_self = i64::from(self.y()) + i64::from(self.height());
        let bottom_other = i64::from(other.y()) + i64::from(other.height());
        other.x() >= self.x()
            && other.y() >= self.y()
            && right_other <= right_self
            && bottom_other <= bottom_self
    }
}

/// The workspace id of the first assignment matching `window`.
pub fn workspace_for(
    window: &Window,
    rules: &WindowRuleSet,
    title: Option<&str>,
) -> Option<WorkspaceId> {
    workspace_ref_for(window, rules, title).map(|r| r.id())
}
