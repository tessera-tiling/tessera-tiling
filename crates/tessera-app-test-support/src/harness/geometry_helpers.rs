// SPDX-License-Identifier: GPL-3.0-or-later
//! What a test reads from the fake backend log and from the last reconciliation.

use std::time::Duration;
use tessera_core::conciliation::RetryPolicy;

use tessera_backend::{BackendEvent, GeometryOutcome, GeometryStatus, Snapshot, WindowId};
use tessera_core::conciliation::{Correction, Divergence};
use tessera_core::geometry::Rect;

use super::{Fixture, SCREEN_A, rect, snapshot, window};

/// The frame the fake window manager leaves a window at after a request.
///
/// `Applied` reaches the target; `Clamped` keeps the origin and grows the
/// width by 20 px, as a minimum size would; `Rejected` and `Suppressed` leave
/// the window where it was (`current`).
pub fn answered_frame(status: GeometryStatus, target: Rect, current: Option<Rect>) -> Rect {
    match status {
        GeometryStatus::Applied => target,
        GeometryStatus::Clamped => {
            rect(target.x(), target.y(), target.width() + 20, target.height())
        }
        GeometryStatus::Rejected | GeometryStatus::Suppressed => current.unwrap_or(target),
    }
}

/// Expected frames for the one- or two-window tall-layout fixture.
pub fn expected_tall_frame(window_ids: &[u64], target: u64) -> Rect {
    match (
        window_ids.len(),
        window_ids.iter().position(|&id| id == target),
    ) {
        (1, Some(0)) => rect(0, 0, 1000, 800),
        (2, Some(0)) => rect(0, 0, 500, 800),
        (2, Some(1)) => rect(500, 0, 500, 800),
        _ => panic!("target window must belong to one- or two-window tall fixture"),
    }
}

/// How many log lines start with `prefix`.
pub fn count(log: &[String], prefix: &str) -> usize {
    log.iter().filter(|line| line.starts_with(prefix)).count()
}

/// Every frame request the fake backend logged, as `(window, x, y, width, height)`.
pub fn requested_frames(log: &[String]) -> Vec<(u64, i32, i32, u32, u32)> {
    log.iter()
        .filter_map(|line| {
            let rest = line.strip_prefix("geometry:")?;
            let (window, frame) = rest.split_once(':')?;
            let mut numbers = frame.split(&[',', 'x'][..]);
            Some((
                window.parse().expect("a window id"),
                numbers.next()?.parse().expect("an x"),
                numbers.next()?.parse().expect("a y"),
                numbers.next()?.parse().expect("a width"),
                numbers.next()?.parse().expect("a height"),
            ))
        })
        .collect()
}

/// A clamped geometry outcome: the manager kept `effective` instead of `requested`.
pub fn clamped(window: u64, requested: Rect, effective: Rect) -> BackendEvent {
    BackendEvent::GeometryReconciled(GeometryOutcome::new(
        WindowId::new(window),
        requested,
        effective,
        GeometryStatus::Clamped,
    ))
}

/// How long the conciliator waits before it judges a requested frame.
pub fn settle_timeout() -> Duration {
    RetryPolicy::default().settle_timeout
}

/// Window 4 appears on output A at `frame`, off every layout frame. It must
/// be wider than 500 px to be tiled: smaller windows float by
/// `float-small-windows`. Window 2 already sits at the stack tile it shares
/// with window 4, so only window 4 is asked for a frame.
pub fn window_four_appears(fx: &mut Fixture, frame: Rect) -> Snapshot {
    let mut inventory = snapshot();
    inventory.windows[1].frame = rect(500, 0, 500, 400);
    inventory.windows[1].client = rect(500, 0, 500, 400);
    inventory.windows.push(window(4, SCREEN_A, frame));
    *fx.shared.inventory.lock().unwrap() = Some(inventory.clone());
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WindowAppeared(WindowId::new(4)));
    inventory
}

/// The frame the last reconciliation requested for `window`.
pub fn requested_frame(fx: &Fixture, window: u64) -> Rect {
    fx.session
        .last_reconciliation()
        .corrections
        .iter()
        .find_map(|correction| match correction {
            Correction::RequestFrame {
                window: id, frame, ..
            } if id.raw() == window => Some(*frame),
            _ => None,
        })
        .expect("the reconciliation requested a frame for the window")
}

/// The divergence the last reconciliation recorded for `window`.
pub fn divergence_of(fx: &Fixture, window: u64) -> Option<Divergence> {
    fx.session
        .last_reconciliation()
        .divergences
        .iter()
        .find(|divergence| divergence.window.raw() == window)
        .copied()
}

/// The windows the backend was asked to focus, in order.
pub fn focused(entries: &[String]) -> Vec<u64> {
    entries
        .iter()
        .filter_map(|entry| entry.strip_prefix("focus:"))
        .filter_map(|raw| raw.parse().ok())
        .collect()
}

/// The windows the pointer was warped to, in order.
pub fn warped(entries: &[String]) -> Vec<u64> {
    entries
        .iter()
        .filter_map(|entry| entry.strip_prefix("warp:"))
        .filter_map(|raw| raw.parse().ok())
        .collect()
}

/// The independent layouts of the outputs on the active layout memory.
pub fn per_output_layouts(
    session: &tessera_core::Session,
) -> std::collections::BTreeMap<tessera_core::OutputId, tessera_core::OutputLayout> {
    let memory = session.layout_slot(None).workspace;
    session
        .layouts()
        .iter()
        .filter(|(slot, _)| slot.workspace == memory)
        .filter_map(|(slot, entry)| {
            let layout = tessera_core::OutputLayout {
                layout: entry.layout(),
                options: entry.options,
            };
            slot.output.map(|output| (output, layout))
        })
        .collect()
}
