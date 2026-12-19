// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]
//! The KWin Wayland adapter names itself in the errors it raises.

use std::sync::Arc;

use tessera_backend::registry::{BackendError, BackendFactory, SessionDriver};
use tessera_backend_kwin::client::KWinIpcClient;
use tessera_backend_kwin::{KWinSessionDriver, KWinWaylandAdapter};

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn errors_name_the_adapter_that_raised_them() {
    let adapter = KWinWaylandAdapter::new();
    let id = adapter.id();

    let probe = adapter.probe();
    match adapter.open(&probe) {
        Err(BackendError::UnavailableBackend { id: raised, .. }) => assert_eq!(raised, id),
        other => panic!("expected UnavailableBackend, got {:?}", other.err()),
    }

    let driver = KWinSessionDriver::new(Arc::new(KWinIpcClient::new()));
    match driver.snapshot() {
        Err(BackendError::UnavailableBackend { id: raised, .. }) => assert_eq!(raised, id),
        other => panic!("expected UnavailableBackend, got {:?}", other.err()),
    }
}
