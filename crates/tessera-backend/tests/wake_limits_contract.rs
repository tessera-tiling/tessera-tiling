// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_backend::limits::{MAX_DRAIN_READS, WAKE_DRAIN_BUFFER_BYTES};

#[test]
fn wake_drain_limits_are_pinned_to_backend_values() {
    assert_eq!(MAX_DRAIN_READS, 1024);
    assert_eq!(WAKE_DRAIN_BUFFER_BYTES, 64);
}
