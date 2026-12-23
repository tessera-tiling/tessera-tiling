// SPDX-License-Identifier: GPL-3.0-or-later
//! A window dropped with the pointer: held for the system's drag tiling, then handled.

use super::*;

impl App {
    /// A drop the backend reported at the release. With the system's own drag tiling on, the
    /// system places the dropped window right after: the drop is held for
    /// [`NATIVE_TILE_SETTLE`] instead of answering each frame the tiler writes. Without it,
    /// the drop is handled now.
    ///
    /// A second drop of the held window replaces the first (the release supersedes it); the
    /// drop of another window pushes the held one out, returned for the caller to settle.
    pub(super) fn hold_or_handle_drop(
        &mut self,
        window: WindowId,
        target: DropTarget,
    ) -> Option<HeldDrop> {
        if !self.backend.native_drag_tiling() {
            self.handle_drop(window, target);
            return None;
        }
        let until = self.clock.now() + NATIVE_TILE_SETTLE;
        self.drop_hold.hold(HeldDrop {
            window,
            target,
            until,
        })
    }

    /// Settles the drops the tick pushed out of the hold, then the held one whose time came.
    /// Returns whether the inventory was read again for a drop (the tick then counts as
    /// observed and pays the relayout the drop owes; after a failed read the debt waits for
    /// the next observed tick) and the first failure of those reads.
    pub(super) fn settle_drops(&mut self, pushed_out: Vec<HeldDrop>) -> (bool, Option<AppError>) {
        let now = self.clock.now();
        let due = self.drop_hold.take_due(now);
        let mut refreshed = false;
        let mut failure = None;
        for drop in pushed_out.into_iter().chain(due) {
            match self.settle_drop(&drop) {
                Ok(()) => refreshed = true,
                Err(error) => {
                    failure.get_or_insert(error);
                }
            }
        }
        (refreshed, failure)
    }

    /// Handles a held drop on the inventory as it is now: the tiler's writes were not applied
    /// to the state while the drop was held. The read is best effort: a drop is a gesture that
    /// happened, so a failed read is reported and the drop is handled on the state at hand.
    fn settle_drop(&mut self, drop: &HeldDrop) -> Result<(), AppError> {
        let refreshed = self.observe_backend();
        self.handle_drop(drop.window, drop.target);
        self.frames.owe(RelayoutCause::WindowTopology);
        refreshed
    }

    /// Remembers the place of `window` at the first step of its drag: an observation during
    /// the drag can already list it on another output.
    pub(super) fn note_drag_origin(&mut self, window: WindowId) {
        if self
            .drag_origin
            .as_ref()
            .is_none_or(|origin| origin.window != window)
        {
            self.drag_origin = self.state.drag_origin(window);
        }
    }

    /// A window the user dropped with the pointer: over another tiled window
    /// it swaps slots, outside the tiling grid it floats where it was placed.
    fn handle_drop(&mut self, window: WindowId, drop_target: DropTarget) {
        if self.monitors.held() {
            self.monitors.exclude(window);
            self.monitors.dropped = Some(window);
            if let Err(error) = self.end_monitor_wait() {
                tracing::warn!(%error,"Monitor return interrupted");
            }
        }
        self.monitors.dropped = None;
        let mouse_swaps = self.store.config.mouse_swaps_windows();
        let origin = self
            .drag_origin
            .take_if(|origin| origin.window == window)
            .or_else(|| self.state.drag_origin(window));
        let arranged = self.state.tiled_outputs();
        // With tiling off, or on an output out of scope, the window was on no tile.
        let was_tiled = self.state.policy.tiling_enabled
            && origin
                .as_ref()
                .is_some_and(|origin| arranged.contains(&origin.output))
            && self.state.window(window).is_some_and(|w| !w.is_floating());
        if was_tiled {
            // Dropped over another tiled window: swap slots.
            // Dropped anywhere else: the window stays where the
            // user placed it, as a floating window.
            let target = self
                .state
                .windows
                .values()
                .filter(|w| {
                    w.id() != window
                        && !w.is_floating()
                        && arranged.contains(&w.output())
                        && !self.state.effective_minimized(w).is_known_true()
                        && !w.observed.off_space.is_known_true()
                        && self
                            .state
                            .effective_membership(w)
                            .contains(self.state.workspace)
                })
                .find(|w| match drop_target {
                    DropTarget::Position { x, y } => w.observed.frame.is_some_and(|f| {
                        // The frame grown by the core's grab slack on every side.
                        let slack = tessera_core::geometry::DROP_GRAB_SLACK;
                        Rect::new(
                            f.x().saturating_sub(slack as i32),
                            f.y().saturating_sub(slack as i32),
                            f.width().saturating_add(slack * 2),
                            f.height().saturating_add(slack * 2),
                        )
                        .is_some_and(|slack| slack.contains_point(Point::new(x, y)))
                    }),
                    DropTarget::OverWindow(over) => w.id() == over,
                    DropTarget::Unknown => false,
                })
                .map(|w| (w.id(), w.output()));

            if let Some((target, _)) = target
                && mouse_swaps
            {
                if let Some(origin) = origin {
                    self.state.return_to_origin(origin);
                }
                // A drop is a gesture on windows that can vanish
                // before it is handled; the tick goes on and the
                // next observation re-tiles, so the failure is
                // reported instead of ending the tick.
                if let Err(error) = self.execute(Command::SwapWindows {
                    left: window,
                    right: target,
                }) {
                    tracing::warn!(
                        %error,
                        "{}",
                        self.localizer.text(crate::message_ids::LOG_EVENTS_MOUSE_SWAP_FAILED)
                    );
                    self.notify_room_error(&error);
                    // The window goes back at once: the user moved it, so that spends no attempt.
                    self.frames.conciliator.renew_frame(window);
                }
            } else if let Some((_, output)) = target {
                self.drop_on_output(window, output);
            } else if let DropTarget::Position { x, y } = drop_target {
                // A drop the backend cannot position names no monitor, so the
                // window keeps its slot.
                self.drop_on_free_place(window, Point::new(x, y));
            }
        }
    }

    /// A tiled window dropped at `point`, over no other tiled window: it belongs to the monitor
    /// in scope under the pointer, which the last observation of the window may not know yet.
    /// Outside every one of them it floats where the user put it.
    fn drop_on_free_place(&mut self, window: WindowId, point: Point) {
        let areas = self.state.work_areas();
        let under_pointer = self
            .state
            .tiled_outputs()
            .into_iter()
            .find(|output| areas[output].contains_point(point));
        let Some(output) = under_pointer else {
            if let Some(snapshot) = self.state.window_mut(window) {
                snapshot.model.set_user_float(true);
            }
            return;
        };
        self.drop_on_output(window, output);
    }

    /// Tiles the dropped `window` on `output`; nothing changes when it is already there.
    fn drop_on_output(&mut self, window: WindowId, output: OutputId) {
        if let Err(error) = self.execute(Command::MoveWindowToOutput { window, output }) {
            tracing::warn!(event = "DropMoveFailed", ?window, %error);
            self.notify_room_error(&error);
        }
    }
}
