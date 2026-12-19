// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "macos")]
//! The system client through the public API.

use std::sync::Arc;

use tessera_backend_macos::{AxClient, SystemAxClient};

// The composition root reads the environment and hands the poll mode over as this value.
#[test]
fn a_client_told_to_poll_starts_no_observer() {
    let client = SystemAxClient::default().with_force_poll(true);
    assert!(client.observe(Arc::new(|_| {})).is_none());
}
