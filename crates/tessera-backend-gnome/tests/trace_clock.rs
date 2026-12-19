// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]

//! Two events dated one after the other must carry different dates: the daemon orders a signal
//! before its re-read by comparing the dates, and the clock is read in microseconds.

use tessera_backend::operation::Clock;
use tessera_backend_gnome::client::GnomeTraceClock;

#[test]
fn consecutive_trace_dates_strictly_increase() {
    let dates: Vec<_> = (0..10_000).map(|_| GnomeTraceClock.trace_now()).collect();
    assert!(
        dates.windows(2).all(|pair| pair[0] < pair[1]),
        "two back-to-back dates were equal or went backwards"
    );
}
