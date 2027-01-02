// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_core::conciliation::{Order, StateOrder};
use tessera_core::geometry::Rect;
use tessera_core::layout::{Placement, WindowId};
use tessera_core::window_limit::limit_step;
use tessera_core::{OutputId, Session};

use std::mem::take;

use super::{FrameConciliation, OutputPlan};

impl FrameConciliation {
    /// Records the layout answer for one output on the active workspace.
    ///
    /// Nothing is sent here: the frames join the plan the conciliator
    /// receives at the end of the flush, which decides what to request.
    ///
    /// A placed window fits under the window limit again: the limit's
    /// iconify, given up or done, is forgotten, so it is no longer reported,
    /// and the limit may order the window iconified anew later.
    ///
    /// `script` is the custom layout that gave the frames. Its first answer replaces
    /// provisional frames, so its windows get a fresh budget: one of them may have refused
    /// the same frame already, and that refusal did not count.
    pub(in crate::wiring) fn plan_frames(
        &mut self,
        output: OutputId,
        placements: Vec<Placement>,
        script: Option<&str>,
    ) {
        let placed: Vec<WindowId> = placements
            .iter()
            .map(|placement| placement.window)
            .collect();
        let (iconified, orders) = limit_step(take(&mut self.window_limit_iconified), &placed, &[]);
        self.window_limit_iconified = iconified;
        for window in orders.withdraw {
            self.conciliator.withdraw(window, Order::Iconify);
        }
        let planner = self
            .planned
            .get(&output)
            .and_then(|plan| plan.script.as_deref());
        if script.is_some() && script != planner {
            for &window in &placed {
                self.conciliator.renew_frame(window);
            }
        }
        self.planned.insert(
            output,
            OutputPlan {
                placements,
                script: script.map(str::to_owned),
            },
        );
    }

    /// Whether the script of the custom layout `key` gave `window` the frame `frame` in the
    /// current plan of `output`.
    pub(in crate::wiring) fn is_script_frame(
        &self,
        output: OutputId,
        key: &str,
        window: WindowId,
        frame: Rect,
    ) -> bool {
        self.script_frame(output, key, window) == Some(frame)
    }

    /// The current slot reported by the script, independent of request settlement.
    pub(in crate::wiring) fn script_frame(
        &self,
        output: OutputId,
        key: &str,
        window: WindowId,
    ) -> Option<Rect> {
        let plan = self.planned.get(&output)?;
        if plan.script.as_deref() != Some(key) {
            return None;
        }
        plan.placements
            .iter()
            .find(|placement| placement.window == window)
            .map(|placement| placement.frame)
    }

    /// Another workspace is another plan: the frames planned for the one the
    /// user left are dropped, never corrected.
    pub(in crate::wiring) fn drop_plan(&mut self) {
        self.planned.clear();
    }

    /// Disconnected outputs lose their plan: frames planned for an output that
    /// was unplugged are dropped so they are never sent or corrected.
    pub(in crate::wiring) fn drop_unconnected_outputs(&mut self, outputs: &[OutputId]) {
        self.planned.retain(|output, _| outputs.contains(output));
    }

    /// Orders the iconify the window limit asks for: the conciliator sends
    /// it, retries it and reports it, like the overflow
    /// minimize.
    ///
    /// The core asks on every re-tile while the window is over the limit, so
    /// the order is given once per stay over the limit. Asking again would
    /// fight the user: a satisfied order is dropped, and a window the user
    /// then restores from the taskbar would be minimized anew.
    pub(in crate::wiring) fn minimize_over_limit(&mut self, window: WindowId) {
        let (iconified, orders) =
            limit_step(take(&mut self.window_limit_iconified), &[], &[window]);
        self.window_limit_iconified = iconified;
        for window in orders.iconify {
            self.conciliator.order(window, StateOrder::Iconify);
        }
    }

    /// Pausing cancels even the limit orders deferred by a pointer drag. A window that was
    /// minimized keeps its mark: the limit does not minimize it again after the pause.
    pub(in crate::wiring) fn withdraw_window_limit(&mut self) {
        self.window_limit_iconified
            .retain(|&window| !self.conciliator.withdraw(window, Order::Iconify));
    }

    /// Orders the iconify for the scratchpad window directly so repeated
    /// hide/show cycles are not deduplicated by `window_limit_iconified`.
    pub(in crate::wiring) fn minimize_scratchpad(&mut self, window: WindowId) {
        self.window_limit_iconified.retain(|&id| id != window);
        self.conciliator.order(window, StateOrder::Iconify);
    }

    /// The current frame plan.
    pub(in crate::wiring) fn frame_plan(&self, state: &Session) -> Vec<Placement> {
        self.planned_placements(state).copied().collect()
    }

    /// Whether `(window, frame)` is a placement of the current frame plan,
    /// without materializing the plan.
    pub(in crate::wiring) fn is_planned(
        &self,
        state: &Session,
        window: WindowId,
        frame: Rect,
    ) -> bool {
        self.planned_placements(state)
            .any(|placement| placement.window == window && placement.frame == frame)
    }

    fn planned_placements<'a>(
        &'a self,
        state: &'a Session,
    ) -> impl Iterator<Item = &'a Placement> + 'a {
        let outputs = if state.policy.tiling_enabled {
            state.tiled_outputs()
        } else {
            Vec::new()
        };
        self.planned
            .iter()
            .filter(move |(output, _)| outputs.contains(output))
            .flat_map(move |(output, plan)| {
                plan.placements.iter().filter(move |placement| {
                    state.window(placement.window).is_some_and(|window| {
                        window.output() == *output && state.is_window_tiled(window)
                    })
                })
            })
    }
}
