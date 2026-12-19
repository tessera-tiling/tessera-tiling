// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]

//! The GNOME Wayland adapter is identified by its own slug:
//! never by another adapter's slug, in its id or in its errors.

use std::sync::{Arc, Mutex};

use tessera_backend::registry::{BackendError, BackendFactory, SessionDriver};
use tessera_backend_gnome::client::GnomeIpcClient;
use tessera_backend_gnome::{GnomeSessionDriver, GnomeWaylandAdapter};

#[test]
fn the_adapter_has_its_own_id() {
    assert_eq!(GnomeWaylandAdapter::new().id().as_str(), "gnome_wayland");
}

#[test]
fn errors_name_the_adapter_that_raised_them() {
    let adapter = GnomeWaylandAdapter::new();
    let id = adapter.id();

    let probe = adapter.probe();
    match adapter.open(&probe) {
        Err(BackendError::UnavailableBackend { id: raised, .. }) => assert_eq!(raised, id),
        other => panic!("expected UnavailableBackend, got {:?}", other.err()),
    }

    let driver = GnomeSessionDriver::new(Arc::new(Mutex::new(GnomeIpcClient::new())));
    match driver.snapshot() {
        Err(BackendError::UnavailableBackend { id: raised, .. }) => assert_eq!(raised, id),
        other => panic!("expected UnavailableBackend, got {:?}", other.err()),
    }
}
