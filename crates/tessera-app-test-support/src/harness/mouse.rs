// SPDX-License-Identifier: GPL-3.0-or-later
//! The fake backend's inventory and placement log, as the suites that move or resize windows with
//! the pointer read them: one output, windows side by side across its work area.

use tessera_backend::Snapshot;
use tessera_core::geometry::Rect;

use super::{SCREEN_A, rect, requested_frames, single_output_snapshot, window};

/// Work area of the fake output.
pub fn work_area() -> Rect {
    rect(0, 0, 2000, 800)
}

/// The windows 1, 2, ... at `frames` on the one output, window 1 active, across `workspaces`
/// workspaces.
pub fn inventory_of(frames: &[Rect], workspaces: u32) -> Snapshot {
    let windows = (1..)
        .zip(frames)
        .map(|(id, frame)| window(id, SCREEN_A, *frame))
        .collect();
    single_output_snapshot(work_area(), windows, workspaces)
}

/// The frames the backend was asked to place, in order.
pub fn placed_frames(log: &[String]) -> Vec<(u64, Rect)> {
    requested_frames(log)
        .into_iter()
        .map(|(window, x, y, width, height)| {
            (
                window,
                Rect::new(x, y, width, height).expect("a non-empty frame"),
            )
        })
        .collect()
}

/// The last frame the backend was asked to place for `window`.
pub fn last_placed(log: &[String], window: u64) -> Option<Rect> {
    placed_frames(log)
        .into_iter()
        .rev()
        .find_map(|(placed, frame)| (placed == window).then_some(frame))
}
