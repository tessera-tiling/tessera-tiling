// SPDX-License-Identifier: GPL-3.0-or-later
use std::collections::{HashMap, HashSet};

use crate::geometry::Rect;
use crate::layout::WindowId;
use crate::model::WorkspaceId;

use super::ledger::Slot;
use super::order::ObservedWindow;
use super::report::DivergenceKind;

/// A frame order that diverged and could be sent this tick.
pub(super) struct Due {
    pub(super) key: (WindowId, Slot),
    pub(super) target: Rect,
    pub(super) workspace: WorkspaceId,
    pub(super) kind: DivergenceKind,
}

/// Decides which due frame requests go out now.
///
/// A request delivered is not a frame applied: a client may apply a
/// configure request long after it was answered. A window asked into space
/// that another window still holds, as *observed*, would show both on the
/// screen at once. The request therefore waits until that window has left,
/// which is judged on the observation, never on the request having been sent.
///
/// A window holds space only while it is moving: its own request is in flight,
/// or it is due in this very tick. A window that settled (answered, satisfied,
/// given up on) holds nothing, so a window that cannot leave never blocks
/// anyone for good.
pub(super) struct Gate<'a> {
    due: &'a [Due],
    moving: &'a HashSet<WindowId>,
    /// The windows seen applying requests late: the only ones that hold space.
    slow: &'a HashSet<WindowId>,
    /// The frame each window with an unsatisfied frame order is asked into.
    targets: &'a HashMap<WindowId, Rect>,
    observed: &'a HashMap<WindowId, &'a ObservedWindow>,
}

impl<'a> Gate<'a> {
    pub(super) fn new(
        due: &'a [Due],
        moving: &'a HashSet<WindowId>,
        slow: &'a HashSet<WindowId>,
        targets: &'a HashMap<WindowId, Rect>,
        observed: &'a HashMap<WindowId, &'a ObservedWindow>,
    ) -> Self {
        Self {
            due,
            moving,
            slow,
            targets,
            observed,
        }
    }

    /// For each due request, in order: whether it is sent now.
    pub(super) fn open(&self) -> Vec<bool> {
        let due_windows: HashSet<WindowId> = self.due.iter().map(|due| due.key.0).collect();
        let blockers: Vec<Vec<WindowId>> = self
            .due
            .iter()
            .map(|due| self.blockers(due, &due_windows))
            .collect();
        // Windows that wait on each other (a swap, or frames that already
        // overlap) would wait for ever: a group of due windows that wait on
        // each other and on nothing outside the group goes out together. A
        // window of a group that also waits on someone else (or on a window
        // that is itself held) keeps waiting with it.
        let position: HashMap<WindowId, usize> = self
            .due
            .iter()
            .enumerate()
            .map(|(index, due)| (due.key.0, index))
            .collect();
        let reach: Vec<HashSet<usize>> = (0..blockers.len())
            .map(|start| {
                let mut seen = HashSet::new();
                let mut pending = vec![start];
                while let Some(index) = pending.pop() {
                    for next in blockers[index].iter().filter_map(|id| position.get(id)) {
                        if seen.insert(*next) {
                            pending.push(*next);
                        }
                    }
                }
                seen
            })
            .collect();
        (0..blockers.len())
            .map(|index| {
                if blockers[index].is_empty() {
                    return true;
                }
                if !reach[index].contains(&index) {
                    return false;
                }
                let group: Vec<usize> = reach[index]
                    .iter()
                    .copied()
                    .filter(|other| reach[*other].contains(&index))
                    .collect();
                group.iter().all(|member| {
                    blockers[*member]
                        .iter()
                        .all(|id| position.get(id).is_some_and(|next| group.contains(next)))
                })
            })
            .collect()
    }

    /// The other windows, moving, observed on the same workspace over the
    /// frame `due` asks for, and asked to leave it: a window whose own target
    /// shares that space is not leaving (the layout itself overlaps there),
    /// so waiting for it would never end.
    fn blockers(&self, due: &Due, due_windows: &HashSet<WindowId>) -> Vec<WindowId> {
        let window = due.key.0;
        self.observed
            .values()
            .filter(|other| {
                other.window != window
                    && other.mapped
                    && self.slow.contains(&other.window)
                    && other.workspace == due.workspace
                    && (self.moving.contains(&other.window) || due_windows.contains(&other.window))
                    && other.frame.intersection(due.target).is_some()
                    && self
                        .targets
                        .get(&other.window)
                        .is_some_and(|target| target.intersection(due.target).is_none())
            })
            .map(|other| other.window)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(x: i32, width: u32) -> Rect {
        Rect::new(x, 0, width, 100).expect("a valid rect")
    }

    fn seen(id: u64, x: i32, width: u32) -> ObservedWindow {
        ObservedWindow {
            window: WindowId::new(id),
            frame: rect(x, width),
            workspace: WorkspaceId::new(0),
            mapped: true,
            fullscreen: false,
        }
    }

    fn due(id: u64, from: Rect, to: Rect) -> Due {
        Due {
            key: (WindowId::new(id), Slot::Frame),
            target: to,
            workspace: WorkspaceId::new(0),
            kind: DivergenceKind::FrameMismatch {
                requested: to,
                observed: from,
            },
        }
    }

    /// Windows 1 and 2 swap places (a cycle); window 1 also asks for space
    /// window 3 holds, and window 3 asks for space a moving window 4 holds.
    fn open(with_outside_dependency: bool) -> Vec<bool> {
        let mut observed = vec![seen(1, 0, 100), seen(2, 100, 100)];
        let mut dues = vec![
            due(1, rect(0, 100), rect(100, 200)),
            due(2, rect(100, 100), rect(0, 100)),
        ];
        let mut targets: HashMap<WindowId, Rect> = HashMap::from([
            (WindowId::new(1), rect(100, 200)),
            (WindowId::new(2), rect(0, 100)),
        ]);
        let mut moving: HashSet<WindowId> = HashSet::new();
        if with_outside_dependency {
            observed.push(seen(3, 200, 100));
            observed.push(seen(4, 300, 100));
            dues.push(due(3, rect(200, 100), rect(300, 100)));
            targets.insert(WindowId::new(3), rect(300, 100));
            targets.insert(WindowId::new(4), rect(400, 100));
            moving.insert(WindowId::new(4));
        }
        let slow: HashSet<WindowId> = (1..=4).map(WindowId::new).collect();
        let observed: HashMap<WindowId, &ObservedWindow> = observed
            .iter()
            .map(|window| (window.window, window))
            .collect();
        Gate::new(&dues, &moving, &slow, &targets, &observed).open()
    }

    #[test]
    fn a_swap_goes_out_together() {
        assert_eq!(open(false), [true, true]);
    }

    #[test]
    fn a_swap_waits_for_a_window_outside_it_that_is_itself_held() {
        assert_eq!(open(true), [false, false, false]);
    }
}
