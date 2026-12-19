// SPDX-License-Identifier: GPL-3.0-or-later
//! The live pointer read on a real desktop: it needs an interactive session, so it runs only on Windows.
#![cfg(windows)]

use std::sync::Arc;

use tessera_backend::SessionDriver;
use tessera_backend::operation::{Clock, SystemClock};
use tessera_backend_windows::{SystemWin32Client, WindowsUser32Session};

#[test]
#[ignore = "needs an interactive Windows session; run with `--test smoke_windows -- --ignored`"]
fn the_live_pointer_is_inside_one_of_the_outputs() {
    let clock: Arc<dyn Clock> = Arc::new(SystemClock);
    let client = Arc::new(SystemWin32Client::new(Arc::clone(&clock)).expect("the client starts"));
    let session = WindowsUser32Session::new(client, clock);

    let pointer = session
        .pointer_position()
        .expect("the session serves the pointer facet")
        .pointer()
        .expect("the pointer reads");
    let outputs = session
        .output_enumeration()
        .expect("the session serves outputs")
        .outputs()
        .expect("the outputs read");

    assert!(
        outputs.iter().any(|output| output
            .frame
            .is_some_and(|frame| frame.contains_point(pointer))),
        "pointer {pointer:?} is outside every output: {outputs:?}"
    );
}
