// SPDX-License-Identifier: GPL-3.0-or-later
//! What the session remembers follows a workspace whose number changes.

use std::collections::BTreeMap;

use super::{ArrangementMode, LayoutSlot, OutputId, Session, WorkspaceId};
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
    /// An output on every workspace keeps what the first one holds: it shows the same windows.
    pub fn renumber_workspaces(&mut self, moved: &BTreeMap<WorkspaceId, WorkspaceId>) {
        let place = |workspace| renumbered(moved, workspace);
        let spanning = self.outputs_on_every_workspace.clone();
        let first = self.workspaces.iter().map(|workspace| workspace.id).min();
        let place_on = |workspace: WorkspaceId, output: Option<OutputId>| {
            if !output.is_some_and(|output| spanning.contains(&output)) {
                return place(workspace);
            }
            if Some(workspace) == first {
                return first;
            }
            place(workspace).filter(|new| Some(*new) != first)
        };
        // One without a layout of its own shows the shared one of the first workspace, which goes.
        if self.policy.arrangement == ArrangementMode::IndependentPerOutput {
            let shared = self.layouts.get(&LayoutSlot {
                workspace: first,
                output: None,
            });
            if let Some(shared) = shared.cloned() {
                for output in &spanning {
                    let own = LayoutSlot {
                        workspace: first,
                        output: Some(*output),
                    };
                    self.layouts.entry(own).or_insert_with(|| shared.clone());
                }
            }
        }
        self.layouts = std::mem::take(&mut self.layouts)
            .into_iter()
            .filter_map(|(mut slot, layout)| {
                if let Some(workspace) = slot.workspace {
                    slot.workspace = Some(place_on(workspace, slot.output)?);
                }
                Some((slot, layout))
            })
            .collect();
        self.areas = std::mem::take(&mut self.areas)
            .into_iter()
            .filter_map(|((workspace, output), mut area)| {
                let workspace = place_on(workspace, Some(output))?;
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
            intent.workspace = intent.workspace.take().and_then(|mut target| {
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
