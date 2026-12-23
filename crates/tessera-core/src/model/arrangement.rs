// SPDX-License-Identifier: GPL-3.0-or-later
//! A monitor's index in a sorted multiset survives connector and output id changes.
use super::{OutputId, Session, WorkspaceId, renumber::renumbered};
use crate::{
    geometry::{Rect, fit_inside},
    layout::{LayoutId, WindowId, bsp::BspTree},
    observed::WindowMembership,
    rules::WindowPlacementClass,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MonitorSetKey(Vec<String>);
#[derive(Clone, Debug, PartialEq)]
pub struct Monitors {
    pub key: MonitorSetKey,
    pub outputs: Vec<OutputId>,
}
impl Monitors {
    pub fn new<'a>(rows: impl IntoIterator<Item = (OutputId, &'a str, &'a str, i32, i32)>) -> Self {
        let mut rows: Vec<_> = rows
            .into_iter()
            .map(|(out, port, id, x, y)| {
                let key = if id.trim().is_empty() {
                    format!("port:{port}")
                } else {
                    format!("display:{id}")
                };
                (key, x, y, out)
            })
            .collect();
        rows.sort();
        let (keys, outputs) = rows.into_iter().map(|(key, _, _, out)| (key, out)).unzip();
        Self {
            key: MonitorSetKey(keys),
            outputs,
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Place {
    monitor: usize,
    workspace: Option<WorkspaceId>,
    frame: Rect,
    origin: (i32, i32),
    /// Tessera had arranged the window there, so it knows an earlier frame to put it back to.
    arranged: bool,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Order {
    monitor: usize,
    /// `None`: the monitor shows the same windows on every workspace.
    workspace: Option<WorkspaceId>,
    rank: Vec<WindowId>,
    weights: BTreeMap<LayoutId, Vec<u16>>,
    bsp: Option<BspTree>,
}
impl Order {
    /// The BSP tree without the windows `keep` refuses.
    fn tree_of(&self, keep: impl Fn(WindowId) -> bool) -> Option<BspTree> {
        let mut tree = self.bsp.clone()?;
        for id in tree.windows() {
            if !keep(id) {
                tree.remove(id);
            }
        }
        Some(tree)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Arrangement {
    pub windows: BTreeMap<WindowId, Place>,
    orders: Vec<Order>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReturnMove {
    pub window: WindowId,
    pub output: OutputId,
    pub workspace: Option<WorkspaceId>,
    pub frame: Option<Rect>,
    /// Whether Tessera had arranged the window in that place before.
    pub arranged: bool,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReturnPlan {
    pub moves: Vec<ReturnMove>,
    orders: Vec<(OutputId, Order)>,
}

impl Session {
    pub fn can_return(&self, id: WindowId) -> bool {
        self.window(id).is_some_and(|w| {
            !w.observed.own_process.is_known_true()
                && matches!(
                    self.placement_class(id),
                    Some(WindowPlacementClass::Tiled | WindowPlacementClass::Floating)
                )
        })
    }
    pub fn capture_arrangement(&self, monitors: &Monitors) -> Arrangement {
        let mut record = Arrangement::default();
        for (&id, w) in &self.windows {
            if !self.can_return(id) || (!self.policy.tiling_enabled && w.model.initial.is_none()) {
                continue;
            }
            let Some(monitor) = monitors.outputs.iter().position(|&o| o == w.output()) else {
                continue;
            };
            let (Some(frame), Some(area)) = (w.observed.frame, self.output_work_area(w.output()))
            else {
                continue;
            };
            let everywhere = self.outputs_on_every_workspace.contains(&w.output());
            let workspace = match self.effective_membership(w) {
                WindowMembership::One(ws) if !everywhere => Some(ws),
                _ => None,
            };
            record.windows.insert(
                id,
                Place {
                    monitor,
                    workspace,
                    frame,
                    origin: (area.x(), area.y()),
                    arranged: w.model.initial.is_some(),
                },
            );
        }
        let shared = |out| self.outputs_on_every_workspace.contains(&out);
        let mut areas: BTreeSet<_> = self.areas.keys().copied().collect();
        areas.retain(|&(_, out)| !shared(out));
        areas.extend(monitors.outputs.iter().map(|&o| (self.workspace, o)));
        for (workspace, out) in areas {
            let Some(monitor) = monitors.outputs.iter().position(|&o| o == out) else {
                continue;
            };
            let mut rank = self.area_members(workspace, out);
            rank.retain(|id| record.windows.contains_key(id));
            if rank.is_empty() {
                continue;
            }
            let area = self.areas.get(&self.area_key(workspace, out));
            record.orders.push(Order {
                monitor,
                workspace: (!shared(out)).then_some(workspace),
                rank,
                weights: area.map(|a| a.weights.clone()).unwrap_or_default(),
                bsp: area.and_then(|a| a.bsp.clone()),
            });
        }
        record.orders.sort_by_key(|a| (a.workspace, a.monitor));
        record
    }
}

impl Arrangement {
    pub fn plan(&self, s: &Session, monitors: &Monitors, workspaces: bool) -> ReturnPlan {
        let moves = self
            .windows
            .iter()
            .filter_map(|(&window, p)| {
                let w = s.window(window)?;
                let output = *monitors.outputs.get(p.monitor)?;
                let area = s.output_work_area(output)?;
                let tiled = s.policy.tiling_enabled && s.scope_contains(output);
                if !s.can_return(window)
                    || ((!tiled || !s.scope_contains(w.output())) && w.model.initial.is_none())
                {
                    return None;
                }
                let workspace = p.workspace.filter(|&ws| {
                    workspaces
                        && !w.is_sticky()
                        && !s.outputs_on_every_workspace.contains(&output)
                        && s.workspaces.iter().any(|v| v.id == ws)
                        && !s.effective_membership(w).contains(ws)
                });
                let frame =
                    if tiled && s.placement_class(window) == Some(WindowPlacementClass::Tiled) {
                        None
                    } else {
                        let x = area
                            .x()
                            .saturating_add(p.frame.x().saturating_sub(p.origin.0));
                        let y = area
                            .y()
                            .saturating_add(p.frame.y().saturating_sub(p.origin.1));
                        Some(fit_inside(
                            Rect::new(x, y, p.frame.width(), p.frame.height())?,
                            area,
                        ))
                    };
                Some(ReturnMove {
                    window,
                    output,
                    workspace,
                    frame,
                    arranged: p.arranged,
                })
            })
            .collect();
        let orders = self
            .orders
            .iter()
            .filter_map(|a| Some((*monitors.outputs.get(a.monitor)?, a.clone())))
            .collect();
        ReturnPlan { moves, orders }
    }
    fn merge(&mut self, old: &Self) {
        for order in &old.orders {
            let Some(current) = self
                .orders
                .iter_mut()
                .find(|a| a.monitor == order.monitor && a.workspace == order.workspace)
            else {
                if order.rank.iter().all(|id| !self.windows.contains_key(id)) {
                    self.orders.push(order.clone());
                }
                continue;
            };
            let mut kept = false;
            for (index, &id) in order.rank.iter().enumerate() {
                if !self.windows.contains_key(&id) {
                    current.rank.insert(index.min(current.rank.len()), id);
                    kept = true;
                }
            }
            // The sizes and splits of the whole group stay until the user changes those of the
            // windows that are present.
            let present = |id| self.windows.contains_key(&id);
            if kept
                && current.rank == order.rank
                && current.weights == order.weights
                && current.bsp == order.tree_of(present)
            {
                *current = order.clone();
            }
        }
        for (&id, p) in &old.windows {
            self.windows.entry(id).or_insert_with(|| p.clone());
        }
        self.orders.sort_by_key(|a| (a.workspace, a.monitor));
    }
    pub fn retain(&mut self, mut keep: impl FnMut(WindowId) -> bool) {
        self.windows.retain(|id, _| keep(*id));
        for a in &mut self.orders {
            a.rank.retain(|id| self.windows.contains_key(id));
            a.bsp = a.tree_of(|id| a.rank.contains(&id));
        }
        self.orders.retain(|a| !a.rank.is_empty());
    }
}

impl ReturnPlan {
    pub fn restore(&self, s: &mut Session) {
        let returning: BTreeSet<_> = self.moves.iter().map(|m| m.window).collect();
        for m in &self.moves {
            s.return_to_output(m.window, m.output);
            if let Some(ws) = m.workspace {
                let _ = s.move_window_to_workspace(m.window, ws);
            }
        }
        for (output, a) in &self.orders {
            let shared = s.outputs_on_every_workspace.contains(output);
            let workspace = a.workspace.filter(|_| !shared).unwrap_or(s.workspace);
            let members = s.area_members(workspace, *output);
            let mut rank: Vec<_> = members
                .iter()
                .copied()
                .filter(|id| !returning.contains(id) || !a.rank.contains(id))
                .collect();
            let mut changed = false;
            for (i, &id) in a.rank.iter().enumerate() {
                if returning.contains(&id) && members.contains(&id) {
                    rank.insert(i.min(rank.len()), id);
                    changed = true;
                }
            }
            if !changed {
                continue;
            }
            // A recorded window without a place in the layout now is not part of the comparison.
            let same_group = a.rank.iter().filter(|id| rank.contains(id)).eq(&rank);
            let key = s.area_key(workspace, *output);
            let target = s.areas.entry(key).or_default();
            if same_group {
                target.weights.clone_from(&a.weights);
                target.bsp = a.tree_of(|id| rank.contains(&id));
            }
            target.rank = rank;
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArrangementStore(Vec<(MonitorSetKey, Arrangement)>);
impl ArrangementStore {
    pub fn latest_count(&self) -> Option<usize> {
        self.0.first().map(|(key, _)| key.0.len())
    }

    pub fn record_mapped(
        &mut self,
        key: MonitorSetKey,
        a: Arrangement,
        map: &BTreeMap<WindowId, WindowId>,
    ) {
        let mut one = Self(vec![(key.clone(), a)]);
        one.remap(map);
        if let Some((_, record)) = one.0.pop() {
            self.record(key, record);
        }
    }

    pub fn valid(&self) -> bool {
        self.0.len() <= 8
            && self.0.iter().all(|(key, a)| {
                a.windows.values().all(|p| p.monitor < key.0.len())
                    && a.orders.iter().all(|o| {
                        o.monitor < key.0.len()
                            && o.rank.iter().all(|id| a.windows.contains_key(id))
                            && o.rank.iter().collect::<BTreeSet<_>>().len() == o.rank.len()
                            && o.bsp.as_ref().is_none_or(|tree| {
                                tree.windows().iter().all(|id| o.rank.contains(id))
                            })
                    })
            })
    }
    pub fn arrangement(
        &self,
        key: &MonitorSetKey,
        map: &BTreeMap<WindowId, WindowId>,
    ) -> Option<Arrangement> {
        let mut copy = Self(vec![(key.clone(), self.get(key)?.clone())]);
        copy.remap(map);
        Some(copy.0.pop()?.1)
    }

    pub fn get(&self, key: &MonitorSetKey) -> Option<&Arrangement> {
        self.0.iter().find(|(k, _)| k == key).map(|(_, a)| a)
    }
    pub fn record(&mut self, key: MonitorSetKey, mut a: Arrangement) {
        if let Some(i) = self.0.iter().position(|(k, _)| *k == key) {
            a.merge(&self.0.remove(i).1);
        }
        self.0.insert(0, (key, a));
        self.0.truncate(8);
    }
    pub fn retain(&mut self, keep: impl Fn(WindowId) -> bool) {
        for (_, a) in &mut self.0 {
            a.retain(&keep);
        }
    }
    /// Follows the workspaces whose number changed, as [`Session::renumber_workspaces`] does.
    pub fn renumber_workspaces(&mut self, moved: &BTreeMap<WorkspaceId, WorkspaceId>) {
        for (_, a) in &mut self.0 {
            for p in a.windows.values_mut() {
                p.workspace = p.workspace.and_then(|ws| renumbered(moved, ws));
            }
            a.orders.retain_mut(|order| {
                let Some(old) = order.workspace else {
                    return true;
                };
                order.workspace = renumbered(moved, old);
                order.workspace.is_some()
            });
        }
    }
    /// The windows return to their monitor and stay on the workspace they are on.
    pub fn forget_workspaces(&mut self) {
        for p in self.0.iter_mut().flat_map(|(_, a)| a.windows.values_mut()) {
            p.workspace = None;
        }
    }
    pub fn remap(&mut self, map: &BTreeMap<WindowId, WindowId>) {
        for (_, a) in &mut self.0 {
            a.retain(|id| map.contains_key(&id));
            a.windows = std::mem::take(&mut a.windows)
                .into_iter()
                .map(|(id, p)| (map[&id], p))
                .collect();
            for order in &mut a.orders {
                for id in &mut order.rank {
                    *id = map[id];
                }
                if let Some(tree) = &mut order.bsp {
                    tree.remap(map);
                }
            }
        }
    }
}
