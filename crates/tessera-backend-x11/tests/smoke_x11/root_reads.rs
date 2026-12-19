// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]

//! Live count of the root reads an idle tick costs. Requires the `all` profile
//! of the live-session harness, which provides an isolated Xvfb with Xfwm4:
//!
//! ```text
//! the all live session cargo test -p tessera-backend-x11 --test smoke_x11 root_reads::
//! ```

use crate::common;
use std::sync::Arc;

use tessera_backend_test_support::RoundTripCounter;
use tessera_backend_x11::SessionOptions;
use x11rb::connection::Connection as _;
use x11rb::protocol::xproto::{AtomEnum, ConnectionExt as _};

/// An idle tick and the work area of every output read the root once: one
/// `GetGeometry`, and one `GetProperty` for each of `_NET_NUMBER_OF_DESKTOPS`,
/// `_NET_CURRENT_DESKTOP`, `_NET_DESKTOP_NAMES`, `_NET_CLIENT_LIST_STACKING`
/// and `_NET_ACTIVE_WINDOW`, plus `_NET_CLIENT_LIST` when the stacking list
/// is empty. Before, the work area of each output read the geometry three
/// times and the client list again.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn an_idle_tick_reads_the_root_once() {
    let Some(_live) = common::live_or_unrun() else {
        return;
    };
    let counter = Arc::new(RoundTripCounter::new());
    let session = tessera_backend_x11::open_session_with_options(
        SessionOptions::default()
            .with_observer(Arc::new(common::CountingObserver(Arc::clone(&counter)))),
    )
    .expect("live Xfwm4 session");

    let idle_tick = || {
        let snapshot = session
            .driver()
            .tick()
            .expect("tick")
            .snapshot
            .expect("a delivered tick has its inventory");
        let facet = session
            .driver()
            .output_geometry()
            .expect("output geometry operation");
        for output in &snapshot.outputs {
            facet.work_area(output.output).expect("work area");
        }
        snapshot.outputs.len()
    };
    idle_tick();
    counter.reset_root_reads();
    let outputs = idle_tick();
    let reads = counter.root_reads();
    let (connection, screen) = common::connect();
    let root = connection.setup().roots[screen].root;
    let stacking = connection
        .intern_atom(false, b"_NET_CLIENT_LIST_STACKING")
        .expect("intern")
        .reply()
        .expect("atom")
        .atom;
    let stacking_empty = connection
        .get_property(false, root, stacking, AtomEnum::ANY, 0, 1)
        .expect("GetProperty")
        .reply()
        .expect("GetProperty reply")
        .value_len
        == 0;
    assert!(outputs >= 1, "the session observes an output");
    assert_eq!(
        reads,
        6 + u64::from(stacking_empty),
        "root reads of an idle tick with {outputs} outputs"
    );
}
