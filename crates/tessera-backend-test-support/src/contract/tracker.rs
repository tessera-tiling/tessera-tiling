// SPDX-License-Identifier: GPL-3.0-or-later
//! Shared top-level tracker tombstone and resync-timing contract.

use std::time::Duration;

use crate::FakeClock;
use tessera_backend::WindowId;
use tessera_backend::registry::SessionDriver;
use tessera_backend::{Heartbeat, TopLevelTracker};

/// Verifies the shared [`TopLevelTracker`] tombstone rule and [`Heartbeat`] resync timing
/// driven by [`FakeClock`], and checks that `session` does not resurrect a seeded `window`
/// removed during resync.
pub fn tombstone_resync_violations(
    clock: &FakeClock,
    session: &dyn SessionDriver,
    window: WindowId,
    remove_during_resync: &mut dyn FnMut(),
) -> Vec<String> {
    let mut found = Vec::new();
    let mut heartbeat = Heartbeat::observer();

    if !heartbeat.due(false, clock) {
        found.push("tracker.initial-resync-not-due".to_owned());
    }
    if heartbeat.due(false, clock) {
        found.push("tracker.resync-due-twice".to_owned());
    }
    clock.advance(Heartbeat::RESYNC_PERIOD - Duration::from_millis(1));
    if heartbeat.due(false, clock) {
        found.push("tracker.resync-early".to_owned());
    }
    clock.advance(Duration::from_millis(1));
    if !heartbeat.due(false, clock) {
        found.push("tracker.resync-missed".to_owned());
    }

    let mut tracker = TopLevelTracker::default();
    tracker.begin_enumeration();
    tracker.seed([window], |_| true);
    if !tracker.is_known(window) {
        found.push("tracker.seed-missing".to_owned());
    }

    clock.advance(Heartbeat::RESYNC_PERIOD);
    if !heartbeat.due(false, clock) {
        found.push("tracker.resync-period-stalled".to_owned());
    }

    // Remove the seeded window while a resync enumeration is in flight: the stale listing
    // must not resurrect it.
    tracker.begin_enumeration();
    if !tracker.destroyed(window) {
        found.push("tracker.seeded-destroy-ignored".to_owned());
    }
    if tracker.is_known(window) {
        found.push("tracker.destroyed-still-known".to_owned());
    }
    tracker.seed([window], |_| true);
    if tracker.is_known(window) {
        found.push("tracker.tombstone-resurrected-window".to_owned());
    }
    if tracker.destroyed(window) {
        found.push("tracker.tombstone-double-destroy".to_owned());
    }

    clock.advance(Heartbeat::RESYNC_PERIOD);
    if !heartbeat.due(false, clock) {
        found.push("tracker.post-tombstone-resync-missed".to_owned());
    }
    // Tombstones do not outlive the enumeration they guarded.
    tracker.begin_enumeration();
    tracker.seed([window], |_| true);
    if !tracker.is_known(window) {
        found.push("tracker.tombstone-outlived-enumeration".to_owned());
    }

    match session.snapshot() {
        Ok(snapshot) if snapshot.windows.iter().any(|info| info.window == window) => {}
        Ok(_) => found.push("tracker.session-seeded-window-missing".to_owned()),
        Err(error) => found.push(format!("tracker.session-initial-snapshot-failed: {error}")),
    }

    remove_during_resync();
    clock.advance(Heartbeat::RESYNC_PERIOD);
    if let Err(error) = session.events() {
        found.push(format!("tracker.session-events-failed: {error}"));
    }
    match session.snapshot() {
        Ok(snapshot) if snapshot.windows.iter().all(|info| info.window != window) => {}
        Ok(_) => found.push("tracker.session-removed-window-resurrected".to_owned()),
        Err(error) => found.push(format!("tracker.session-resync-snapshot-failed: {error}")),
    }

    found
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::contract::fakes;

    #[test]
    fn shared_tombstone_resync_contract_passes_on_fake_clock() {
        let snapshot = fakes::snapshot();
        let window = snapshot.windows[0].window;
        let driver = fakes::RemovableDriver::new(snapshot);
        let clock = FakeClock::new();
        let found = tombstone_resync_violations(&clock, &driver, window, &mut || driver.remove());
        assert!(found.is_empty(), "{found:#?}");
    }
}
