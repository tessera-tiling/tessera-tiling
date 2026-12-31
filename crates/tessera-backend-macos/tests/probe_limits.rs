// SPDX-License-Identifier: GPL-3.0-or-later
//! The verdict of the reconcile probe over given times.

#[path = "smoke_macos_live/probe_limits.rs"]
mod limits;

use limits::{Quiet, TICK, TO_EVENT, TO_INVENTORY};

/// A run whose times stand exactly on their limits, with one slow outlier where a median or a
/// percentile allows it.
fn on_the_limits() -> Quiet {
    let mut nine_of_ten = vec![TO_INVENTORY; 10];
    nine_of_ten.push(10.0 * TO_INVENTORY);
    Quiet {
        windows: vec![1.0, TO_INVENTORY, 10.0 * TO_INVENTORY],
        first_windows: vec![TO_INVENTORY],
        windows_beside_silence: nine_of_ten,
        events_beside_silence: vec![1.0, TO_EVENT],
        ticks_under_pointer: vec![0.1, TICK],
    }
}

#[test]
fn a_run_on_its_limits_breaks_none() {
    assert_eq!(on_the_limits().broken(), Vec::<String>::new());
}

#[test]
fn each_time_over_its_limit_is_named() {
    let over: [fn(&mut Quiet); 5] = [
        |run| run.windows = vec![TO_INVENTORY + 1.0],
        |run| run.first_windows = vec![1.0, TO_INVENTORY + 1.0, TO_INVENTORY + 1.0],
        |run| run.windows_beside_silence = vec![TO_INVENTORY + 1.0; 2],
        |run| run.events_beside_silence.push(TO_EVENT + 1.0),
        |run| run.ticks_under_pointer.push(TICK + 1.0),
    ];
    for (index, spoil) in over.into_iter().enumerate() {
        let mut run = on_the_limits();
        spoil(&mut run);
        assert_eq!(run.broken().len(), 1, "limit {index}: {:?}", run.broken());
    }
}

#[test]
fn a_run_without_times_keeps_no_limit() {
    assert_eq!(Quiet::default().broken().len(), 5);
}
