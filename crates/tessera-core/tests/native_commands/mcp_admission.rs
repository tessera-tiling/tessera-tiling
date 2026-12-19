// SPDX-License-Identifier: GPL-3.0-or-later
//! MCP policy as pure functions: permission, token buckets, connection admission.

use std::collections::BTreeSet;
use std::time::Duration;

use tessera_core::mcp::{
    Admit, ConnId, Mode, RateLimits, Tick, TokenBucket, ToolClass, admit, allows, permits,
};

fn spent(bucket: &mut TokenBucket, class: ToolClass, now: Tick) -> usize {
    std::iter::from_fn(|| bucket.take(now, class).then_some(())).count()
}

#[test]
fn read_only_mode_permits_reads_alone() {
    assert!(permits(
        Mode::ReadOnly,
        None,
        ToolClass::Read,
        "list_windows"
    ));
    assert!(!permits(
        Mode::ReadOnly,
        None,
        ToolClass::Mutate,
        "set_layout"
    ));
    assert!(permits(
        Mode::Control,
        None,
        ToolClass::Mutate,
        "set_layout"
    ));
}

#[test]
fn the_allow_list_narrows_the_mode_and_never_widens_it() {
    let allow = BTreeSet::from(["set_layout".to_owned()]);
    assert!(permits(
        Mode::Control,
        Some(&allow),
        ToolClass::Mutate,
        "set_layout"
    ));
    assert!(!permits(
        Mode::Control,
        Some(&allow),
        ToolClass::Read,
        "list_windows"
    ));
    assert!(!permits(
        Mode::ReadOnly,
        Some(&allow),
        ToolClass::Mutate,
        "set_layout"
    ));
    assert!(allows(Some(&allow), "set_layout"));
    assert!(!allows(Some(&BTreeSet::new()), "set_layout"));
    assert!(allows(None, "anything"));
}

/// A connection takes its published burst, is refused above it, and gets the
/// published per-second budget back after one second. Reads and mutations are
/// independent buckets.
#[test]
fn a_connection_burst_then_refills_by_class() {
    let limits = RateLimits::STANDARD;
    let t0 = Tick(0);
    let mut bucket = TokenBucket::new(limits, t0);
    for _ in 0..limits.mutate_burst {
        assert!(bucket.take(t0, ToolClass::Mutate), "inside the burst");
    }
    assert!(!bucket.take(t0, ToolClass::Mutate), "above the burst");
    assert_eq!(
        spent(&mut bucket, ToolClass::Mutate, Tick(1000)),
        limits.mutate_per_second,
        "one second of mutations"
    );
    assert_eq!(
        spent(&mut bucket, ToolClass::Read, t0),
        limits.read_burst,
        "read burst"
    );
    assert_eq!(
        spent(&mut bucket, ToolClass::Read, Tick(1000)),
        limits.read_burst,
        "one second of reads"
    );
}

/// A long idle refills only up to the burst, never banks the idle time.
#[test]
fn idle_time_never_banks_more_than_the_burst() {
    let limits = RateLimits::STANDARD;
    let mut bucket = TokenBucket::new(limits, Tick(0));
    spent(&mut bucket, ToolClass::Mutate, Tick(0));
    assert_eq!(
        spent(&mut bucket, ToolClass::Mutate, Tick(3_600_000)),
        limits.mutate_burst
    );
}

/// The listener ceiling is `global_factor` connections' worth of each class,
/// and a full queue holds that whole burst.
#[test]
fn the_global_ceiling_is_the_factor_times_a_connection() {
    let limits = RateLimits::STANDARD;
    let t0 = Tick(0);
    let mut ceiling = TokenBucket::global(limits, t0);
    assert_eq!(
        spent(&mut ceiling, ToolClass::Read, t0),
        limits.read_burst * limits.global_factor,
        "global read burst"
    );
    assert_eq!(
        spent(&mut ceiling, ToolClass::Mutate, t0),
        limits.mutate_burst * limits.global_factor,
        "global mutation burst"
    );
    assert_eq!(
        spent(&mut ceiling, ToolClass::Mutate, Tick(1000)),
        limits.mutate_per_second * limits.global_factor,
        "one second of global mutations"
    );
    let mut reads = TokenBucket::global(limits, t0);
    let mut mutations = TokenBucket::global(limits, t0);
    assert_eq!(
        spent(&mut reads, ToolClass::Read, t0) + spent(&mut mutations, ToolClass::Mutate, t0),
        limits.queue_capacity()
    );
}

#[test]
fn a_clock_that_goes_backwards_refills_nothing() {
    let mut bucket = TokenBucket::new(RateLimits::STANDARD, Tick(5000));
    spent(&mut bucket, ToolClass::Mutate, Tick(5000));
    assert_eq!(spent(&mut bucket, ToolClass::Mutate, Tick(1000)), 0);
}

#[test]
fn a_free_slot_is_taken_whoever_is_idle() {
    let floor = Duration::from_secs(30);
    assert_eq!(admit(1, None, floor), Admit::Take);
    assert_eq!(admit(2, Some((ConnId(1), floor * 10)), floor), Admit::Take);
}

#[test]
fn a_full_listener_evicts_only_past_the_idle_floor() {
    let floor = Duration::from_secs(30);
    let id = ConnId(7);
    assert_eq!(
        admit(0, Some((id, floor)), floor),
        Admit::Evict(id),
        "at the floor"
    );
    assert_eq!(
        admit(0, Some((id, floor - Duration::from_millis(1))), floor),
        Admit::Refuse,
        "just under the floor"
    );
}

#[test]
fn a_full_listener_with_nobody_to_evict_refuses() {
    assert_eq!(admit(0, None, Duration::ZERO), Admit::Refuse);
}
