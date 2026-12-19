// SPDX-License-Identifier: GPL-3.0-or-later
//! The top-level window tracker and the resync heartbeat, shared by every adapter: a destroy that
//! races an enumeration is never undone by its stale listing, and a heartbeat is driven by the
//! injected clock, never by sleeping.

use std::time::Duration;

use tessera_backend::{Heartbeat, TopLevelTracker};
use tessera_backend_test_support::FakeClock;

#[test]
fn destroying_a_window_never_seen_as_top_level_is_not_reported() {
    let mut tracker = TopLevelTracker::default();
    tracker.seen(1_u32);
    assert!(!tracker.destroyed(2), "a child is never seen as top-level");
}

#[test]
fn destroying_a_known_top_level_is_reported_once() {
    let mut tracker = TopLevelTracker::default();
    tracker.begin_enumeration();
    tracker.seed([1_u32, 2], |_| true);
    assert!(tracker.destroyed(1));
    assert!(!tracker.destroyed(1), "already gone");
    tracker.seen(1);
    assert!(tracker.destroyed(1), "shown again, then hidden");
}

#[test]
fn seeding_skips_a_window_no_longer_alive() {
    let mut tracker = TopLevelTracker::default();
    tracker.begin_enumeration();
    tracker.seed([1_u32, 2], |w| w != 2);
    assert!(tracker.destroyed(1));
    assert!(!tracker.destroyed(2), "stale handle was kept");
}

#[test]
fn destroy_before_seed_leaves_a_tombstone_that_refuses_the_stale_listing() {
    let mut tracker = TopLevelTracker::default();
    tracker.begin_enumeration();
    // The destroy event precedes the window's teardown: unknown, discarded, yet still alive.
    assert!(!tracker.destroyed(2));
    tracker.seed([1_u32, 2], |_| true);
    assert!(tracker.destroyed(1));
    assert!(!tracker.destroyed(2), "stale handle was kept");
}

#[test]
fn a_window_hidden_during_enumeration_is_not_seeded_from_the_stale_listing() {
    let mut tracker = TopLevelTracker::default();
    tracker.seen(2_u32);
    tracker.begin_enumeration();
    assert!(tracker.destroyed(2));
    tracker.seed([2], |_| true);
    assert!(!tracker.destroyed(2), "stale handle was kept");
}

#[test]
fn a_window_shown_after_its_destroy_is_seeded() {
    let mut tracker = TopLevelTracker::default();
    tracker.begin_enumeration();
    assert!(!tracker.destroyed(2));
    // A fresh sighting wins over the tombstone, in `seen` and in the seed that follows.
    tracker.seen(2_u32);
    tracker.seed([2], |_| true);
    assert!(
        tracker.destroyed(2),
        "a window shown after its destroy was dropped"
    );
}

#[test]
fn tombstones_do_not_outlive_the_enumeration() {
    let mut tracker = TopLevelTracker::default();
    tracker.begin_enumeration();
    assert!(!tracker.destroyed(2_u32));
    tracker.seed([], |_| true);
    tracker.begin_enumeration();
    tracker.seed([2], |_| true);
    assert!(tracker.destroyed(2), "stale tombstone blocked a later seed");
}

#[test]
fn destroys_outside_an_enumeration_leave_no_tombstone() {
    let mut tracker = TopLevelTracker::default();
    assert!(!tracker.destroyed(2_u32));
    tracker.begin_enumeration();
    tracker.seed([2], |_| true);
    assert!(tracker.destroyed(2));
}

#[test]
fn overlapping_enumerations_keep_tombstones_until_the_last_ends() {
    let mut tracker = TopLevelTracker::default();
    tracker.begin_enumeration();
    tracker.begin_enumeration();
    assert!(!tracker.destroyed(2_u32));
    tracker.seed([2], |_| true);
    tracker.seed([2], |_| true);
    assert!(!tracker.destroyed(2));
}

#[test]
fn an_aborted_enumeration_releases_its_tombstones() {
    let mut tracker = TopLevelTracker::default();
    tracker.begin_enumeration();
    assert!(!tracker.destroyed(2_u32));
    tracker.abort_enumeration();
    tracker.begin_enumeration();
    tracker.seed([2], |_| true);
    assert!(tracker.destroyed(2));
}

const PERIOD: Duration = Duration::from_secs(10);

#[test]
fn the_first_check_is_due_and_the_next_waits_for_the_period() {
    let clock = FakeClock::new();
    let mut heartbeat = Heartbeat::new(PERIOD);
    assert!(heartbeat.due(false, &clock), "the first check syncs");
    assert!(!heartbeat.due(false, &clock));
    clock.advance(PERIOD - Duration::from_millis(1));
    assert!(!heartbeat.due(false, &clock), "not yet a full period");
    clock.advance(Duration::from_millis(1));
    assert!(heartbeat.due(false, &clock));
    assert!(!heartbeat.due(false, &clock), "the period restarts");
}

#[test]
fn a_request_is_due_at_once_and_restarts_the_period() {
    let clock = FakeClock::new();
    let mut heartbeat = Heartbeat::new(PERIOD);
    assert!(heartbeat.due(false, &clock));
    clock.advance(PERIOD / 2);
    assert!(heartbeat.due(true, &clock));
    clock.advance(PERIOD / 2);
    assert!(!heartbeat.due(false, &clock), "the request restarted it");
    clock.advance(PERIOD / 2);
    assert!(heartbeat.due(false, &clock));
}

#[test]
fn the_observer_heartbeat_resyncs_every_resync_period() {
    let clock = FakeClock::new();
    let mut heartbeat = Heartbeat::observer();
    assert!(heartbeat.due(false, &clock));
    clock.advance(Heartbeat::RESYNC_PERIOD - Duration::from_millis(1));
    assert!(!heartbeat.due(false, &clock));
    clock.advance(Duration::from_millis(1));
    assert!(heartbeat.due(false, &clock));
    assert!(Heartbeat::OBSERVER_SLICE < Heartbeat::RESYNC_PERIOD);
}
