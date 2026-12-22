// SPDX-License-Identifier: GPL-3.0-or-later
//! What the session remembers follows a workspace whose number changes.

use std::collections::BTreeMap;

use super::{Session, WorkspaceId};
use crate::observed::WindowMembership;

/// The number `workspace` has after `moved`; `None` when it was removed and another one has its
/// number.
pub(super) fn renumbered(
    moved: &BTreeMap<WorkspaceId, WorkspaceId>,
    workspace: WorkspaceId,
) -> Option<WorkspaceId> {
    match moved.get(&workspace) {
        Some(new) => Some(*new),
        None => (!moved.values().any(|taken| *taken == workspace)).then_some(workspace),
    }
}

impl Session {
    /// Moves what the session remembers for each workspace of `moved` (old id to new id). What
    /// it remembered under an id that another workspace takes belonged to a removed one and goes.
    pub fn renumber_workspaces(&mut self, moved: &BTreeMap<WorkspaceId, WorkspaceId>) {
        let place = |workspace| renumbered(moved, workspace);
        self.layouts = std::mem::take(&mut self.layouts)
            .into_iter()
            .filter_map(|(mut slot, layout)| {
                if let Some(workspace) = slot.workspace {
                    slot.workspace = Some(place(workspace)?);
                }
                Some((slot, layout))
            })
            .collect();
        self.areas = std::mem::take(&mut self.areas)
            .into_iter()
            .filter_map(|((workspace, output), mut area)| {
                let workspace = place(workspace)?;
                for remembered in &mut area.remembered_layouts {
                    remembered.workspace = workspace;
                }
                Some(((workspace, output), area))
            })
            .collect();
        self.global_remembered_layouts.retain_mut(|remembered| {
            place(remembered.workspace).is_some_and(|new| {
                remembered.workspace = new;
                true
            })
        });
        // A removed active workspace keeps its number: the next observation names the new one.
        self.workspace = place(self.workspace).unwrap_or(self.workspace);
        self.previous_workspace = self.previous_workspace.and_then(place);
        self.intent.workspace = self.intent.workspace.and_then(|mut intent| {
            intent.value = place(intent.value)?;
            Some(intent)
        });
        for window in self.windows.values_mut() {
            let intent = &mut window.intent;
            intent.workspace = intent.workspace.and_then(|mut target| {
                target.value = place(target.value)?;
                Some(target)
            });
            if let Some(target) = &mut intent.membership
                && let WindowMembership::One(workspace) = &mut target.value
            {
                match place(*workspace) {
                    Some(new) => *workspace = new,
                    None => intent.membership = None,
                }
            }
        }
    }
}
