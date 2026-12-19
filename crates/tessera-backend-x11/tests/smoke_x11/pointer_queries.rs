// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]

use crate::common;

use std::sync::Arc;

use tessera_backend_test_support::RoundTripCounter;
use tessera_backend_x11::SessionOptions;

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn queries_pointer_once_after_draining_multiple_events() {
    let Some(_live) = common::live_or_unrun() else {
        return;
    };
    let counter = Arc::new(RoundTripCounter::new());
    let session = tessera_backend_x11::open_session_with_options(
        SessionOptions::default()
            .with_observer(Arc::new(common::CountingObserver(Arc::clone(&counter)))),
    )
    .expect("live Xfwm4 session");

    // Queue multiple events before invoking the drain once.
    let _ = session.driver().snapshot().expect("snapshot");
    counter.reset_pointer_queries();
    let _ = session.driver().events().expect("drain events");

    assert_eq!(counter.pointer_queries(), 1);
}
