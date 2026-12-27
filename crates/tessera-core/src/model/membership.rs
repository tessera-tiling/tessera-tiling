// SPDX-License-Identifier: GPL-3.0-or-later
//! Window membership: output order, visibility, tiling participation, per-area ranks
//! and moves between outputs and workspaces.

use std::collections::{BTreeSet, HashSet};

use super::{OutputId, Session, WorkspaceId};
use crate::error::CoreError;
use crate::layout::WindowId;
use crate::layout::bsp::BspTree;
use crate::observed::{Intent, Observed, Window, WindowMembership};
use crate::rules::{PlacementVerdict, WindowPlacementClass, placement_verdict};

/// Where a window was when a pointer drag began.
#[derive(Clone, Debug, PartialEq)]
pub struct DragOrigin {
    pub window: WindowId,
    pub output: OutputId,
    workspace: WorkspaceId,
    tree: Option<BspTree>,
}

impl Session {
    /// Connected outputs in observed order (or the fallback output 0 when none).
    pub fn ordered_outputs(&self) -> Vec<OutputId> {
        if self.outputs.is_empty() {
            return self.screen.map(|_| OutputId::new(0)).into_iter().collect();
        }
        self.outputs
            .iter()
            .filter(|o| {
                o.work_area(self.policy.ignore_menu_bar, self.work_area_source)
                    .is_some()
            })
            .map(|o| o.id)
            .collect()
    }

    /// Whether `window` is minimized: a pending minimize intent is known, otherwise the
    /// observed knowledge.
    pub fn effective_minimized(&self, window: &Window) -> Observed<bool> {
        window
            .intent
            .minimized
            .map_or(window.observed.minimized, |intent| {
                Observed::Known(intent.value)
            })
    }

    /// Effective workspace membership of `window` (observed or pending intent).
    pub fn effective_membership(&self, window: &Window) -> WindowMembership {
        if let Some(intent) = &window.intent.membership {
            return intent.value.clone();
        }
        if window.observed.membership.is_sticky() {
            return window.observed.membership.clone();
        }
        if self.outputs_on_every_workspace.contains(&window.output()) {
            // On its way there, it still reports the workspace it had on the other output.
            if window.output() != window.observed.output {
                return WindowMembership::One(self.workspace);
            }
        } else if let Some(intent) = window.intent.workspace {
            return WindowMembership::One(intent.value);
        }
        window.observed.membership.clone()
    }

    /// Navigation may cross workspaces. Only a known minimize excludes a
    /// candidate here, including one requested but not yet observed.
    pub fn is_focus_candidate(&self, window: &Window) -> bool {
        !self.effective_minimized(window).is_known_true()
    }

    /// Whether `window` is visible on the active workspace (consulting pending intents).
    pub fn is_window_visible(&self, window: &Window) -> bool {
        self.is_focus_candidate(window)
            && !window.observed.off_space.is_known_true()
            && self.effective_membership(window).contains(self.workspace)
    }

    /// The placement projection of `window`, consulting pending minimize and
    /// membership intents (see [`placement_verdict`]).
    pub fn window_placement(&self, window: &Window) -> PlacementVerdict {
        placement_verdict(
            window,
            self.effective_minimized(window),
            &self.effective_membership(window),
        )
    }

    /// The tiling state of window `id`, consulting pending intents; `None` when the session
    /// holds no such window.
    pub fn placement_class(&self, id: WindowId) -> Option<WindowPlacementClass> {
        self.windows
            .get(&id)
            .map(|window| self.window_placement(window).class())
    }

    /// Whether `window` takes a tiling slot on the active workspace: its class is tiled and
    /// it belongs to that workspace.
    pub fn is_window_tiled(&self, window: &Window) -> bool {
        !window.model.waiting_for_rule_destination
            && self.window_placement(window).class() == WindowPlacementClass::Tiled
            && self.effective_membership(window).contains(self.workspace)
    }

    /// Ordered members of the `(workspace, output)` area.
    ///
    /// Membership comes from `window.output()` and `effective_membership(window)`
    /// (sticky windows participate in every workspace on their output by reference).
    /// `Area.rank` only orders: stale rank entries are ignored, and members absent
    /// from `rank` are placed last (or first when `new_windows_to_main` is set).
    pub fn area_members(&self, workspace: WorkspaceId, output: OutputId) -> Vec<WindowId> {
        let members: BTreeSet<WindowId> = self
            .windows
            .iter()
            .filter(|(_, w)| {
                w.output() == output && self.effective_membership(w).contains(workspace)
            })
            .map(|(id, _)| *id)
            .collect();
        if members.is_empty() {
            return Vec::new();
        }
        let mut seen = HashSet::with_capacity(members.len());
        let mut ranked = Vec::with_capacity(members.len());
        if let Some(area) = self.areas.get(&self.area_key(workspace, output)) {
            for &id in &area.rank {
                if members.contains(&id) && seen.insert(id) {
                    ranked.push(id);
                }
            }
        }
        let unranked: Vec<WindowId> = members
            .into_iter()
            .filter(|id| !seen.contains(id))
            .collect();
        if self.policy.new_windows_to_main {
            let mut ordered = unranked;
            ordered.extend(ranked);
            ordered
        } else {
            ranked.extend(unranked);
            ranked
        }
    }

    /// Synchronizes `Area.rank` for active areas after a `Rebuild` observation.
    pub(crate) fn sync_area_ranks(&mut self) {
        let mut targets: BTreeSet<(WorkspaceId, OutputId)> = self.areas.keys().copied().collect();
        for window in self.windows.values() {
            let output = window.output();
            match self.effective_membership(window) {
                crate::observed::WindowMembership::One(ws) => {
                    targets.insert((ws, output));
                }
                crate::observed::WindowMembership::Set(members) => {
                    targets.extend(members.iter().map(|&ws| (ws, output)));
                }
                crate::observed::WindowMembership::All => {
                    targets.insert((self.workspace, output));
                    for ws in &self.workspaces {
                        targets.insert((ws.id, output));
                    }
                }
                crate::observed::WindowMembership::Unknown(_) => {}
            }
        }
        // A window another observation moved away keeps its place in the rank of its area, so a
        // round trip returns it where it was; only the windows that no longer exist are dropped.
        for area in self.areas.values_mut() {
            area.rank.retain(|id| self.windows.contains_key(id));
        }
        let new_to_main = self.policy.new_windows_to_main;
        for (ws, out) in targets {
            let members = self.area_members(ws, out);
            if members.is_empty() {
                continue;
            }
            let area = self.areas.entry(self.area_key(ws, out)).or_default();
            let unranked: Vec<WindowId> = members
                .into_iter()
                .filter(|id| !area.rank.contains(id))
                .collect();
            if new_to_main {
                area.rank.splice(0..0, unranked);
            } else {
                area.rank.extend(unranked);
            }
        }
    }

    /// Eligible tiling order independent of geometry and the tiling pause state.
    pub fn tiled_window_ids(&self, output: OutputId) -> Vec<WindowId> {
        self.area_members(self.workspace, output)
            .into_iter()
            .filter(|id| {
                self.window(*id)
                    .is_some_and(|window| self.is_window_tiled(window))
            })
            .collect()
    }
}

impl Session {
    /// Moves a window to another output and leaves retiling to the caller.
    ///
    /// The window is removed from its old area's rank and appended at the end
    /// of the new area's rank, which is `moveWindowToScreen` behavior (`remove`
    /// then `add`): the thrown window becomes a secondary pane on its new output
    /// instead of silently keeping a main-pane slot there.
    ///
    /// The command records a pending output intent; `observed.output` changes
    /// only when a newer snapshot reports the window on the new output.
    pub fn move_window_to_output(
        &mut self,
        window: WindowId,
        output: OutputId,
    ) -> Result<(), CoreError> {
        let seq = self.observed_seq;
        if self.output_work_area(output).is_none() {
            return Err(CoreError::UnknownOutput(output));
        }
        let old_output = self
            .windows
            .get(&window)
            .ok_or(CoreError::UnknownWindow(window))?
            .output();
        let ws = self.workspace;
        if let Some(area) = self.areas.get_mut(&self.area_key(ws, old_output)) {
            area.rank.retain(|id| *id != window);
        }
        let mut target_rank = self.area_members(ws, output);
        // Intent, not observed state: only a newer matching snapshot moves
        // `observed.output` (see `Session::observe`).
        self.windows.get_mut(&window).unwrap().intent.output = Some(Intent {
            value: output,
            issued_after: seq,
        });
        target_rank.retain(|id| *id != window);
        target_rank.push(window);
        self.areas
            .entry(self.area_key(ws, output))
            .or_default()
            .rank = target_rank;
        Ok(())
    }

    /// The place `window` has now, for [`Self::return_to_origin`] when a pointer drag ends.
    pub fn drag_origin(&self, window: WindowId) -> Option<DragOrigin> {
        let output = self.window(window)?.output();
        let area = self.areas.get(&self.area_key(self.workspace, output));
        Some(DragOrigin {
            window,
            output,
            workspace: self.live_workspace(Some(output)),
            tree: area.and_then(|area| area.bsp.clone()),
        })
    }

    /// Counts `window` as on `output` again; its place in the tiling order is left alone.
    pub(crate) fn return_to_output(&mut self, window: WindowId, output: OutputId) {
        let issued_after = self.observed_seq;
        if let Some(window) = self.windows.get_mut(&window)
            && window.output() != output
        {
            window.intent.output = Some(Intent {
                value: output,
                issued_after,
            });
        }
    }

    /// Counts the window as on the output its drag began on again, after an observation during
    /// the drag listed it elsewhere. Its place in the tiling order waited for it; its leaf of
    /// the BSP tree did not, so the tree of that moment is back too.
    pub fn return_to_origin(&mut self, origin: DragOrigin) {
        if self.window(origin.window).is_none() {
            return;
        }
        self.return_to_output(origin.window, origin.output);
        if let Some(area) = self.areas.get_mut(&(origin.workspace, origin.output))
            && let (Some(now), Some(then)) = (&mut area.bsp, origin.tree)
            && now.windows() != then.windows()
        {
            *now = then;
        }
    }

    /// Moves a window to another workspace and leaves retiling to the caller.
    ///
    /// The window is removed from its old area's rank and appended at the end
    /// of the target area's rank, matching [`Session::move_window_to_output`].
    pub fn move_window_to_workspace(
        &mut self,
        window: WindowId,
        workspace: WorkspaceId,
    ) -> Result<(), CoreError> {
        let seq = self.observed_seq;
        let output = self
            .windows
            .get(&window)
            .ok_or(CoreError::UnknownWindow(window))?
            .output();
        // An output that shows the same windows on every workspace keeps the window where it is.
        if self.outputs_on_every_workspace.contains(&output) {
            return Ok(());
        }
        let old_ws = self.workspace;
        if let Some(area) = self.areas.get_mut(&(old_ws, output)) {
            area.rank.retain(|id| *id != window);
        }
        let mut target_rank = self.area_members(workspace, output);
        let snapshot = self.windows.get_mut(&window).unwrap();
        if !snapshot.is_sticky() {
            snapshot.intent.workspace = Some(Intent {
                value: workspace,
                issued_after: seq,
            });
        }
        target_rank.retain(|id| *id != window);
        target_rank.push(window);
        self.areas.entry((workspace, output)).or_default().rank = target_rank;
        Ok(())
    }
}
