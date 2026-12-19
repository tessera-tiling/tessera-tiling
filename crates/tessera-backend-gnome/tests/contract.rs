// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]

//! Contract and security tests for the GNOME Wayland integration crate. One binary, so the
//! shared test doubles compile once.

#[path = "support/mod.rs"]
mod support;

#[path = "backend_conformance.rs"]
mod backend_conformance;
#[path = "backend_id.rs"]
mod backend_id;

#[path = "gnome/driver_cache.rs"]
mod driver_cache;
#[path = "gnome/events.rs"]
mod events;
#[path = "gnome/handshake.rs"]
mod handshake;
#[path = "gnome/probe_integrity.rs"]
mod probe_integrity;
#[path = "gnome/snapshot.rs"]
mod snapshot;
#[path = "gnome/state_ops.rs"]
mod state_ops;
#[path = "gnome/wake_fd.rs"]
mod wake_fd;

use tessera_backend_gnome::doubles::dto;
use tessera_backend_gnome::protocol::{GnomeOutputDto, GnomeWindowDto};

/// A window of `test.app` on workspace 1, titled after its id.
fn window_dto(id: u64) -> GnomeWindowDto {
    GnomeWindowDto {
        workspace: Some(1),
        title: Some(format!("Window {id}")),
        app_id: Some("test.app".into()),
        ..dto::window_dto(id)
    }
}

fn contract_output() -> GnomeOutputDto {
    dto::output_dto("DP-1")
}
