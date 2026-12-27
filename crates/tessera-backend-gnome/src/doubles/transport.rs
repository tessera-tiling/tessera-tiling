// SPDX-License-Identifier: GPL-3.0-or-later
//! The bridge transport over a test's own client, so a test drives the same mutation judging the
//! session driver uses.

use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex, PoisonError};

use tessera_backend::operation::OperationResult;

use crate::client::GnomeIpcClient;
use crate::client::bridge::GnomeBridgeClient;
use crate::error::{GnomeBridgeError, GnomeIpcError};
use crate::hotkeys::HotkeyBook;

/// Runs `submit` against a [`GnomeBridgeClient`] over `client`, then hands `client` back with
/// everything the exchange changed in it (events read, frames recorded, a lost link).
pub fn submitted<T>(
    client: &mut GnomeIpcClient,
    submit: impl FnOnce(&mut GnomeBridgeClient) -> Result<OperationResult<T>, GnomeBridgeError>,
) -> Result<OperationResult<T>, GnomeIpcError> {
    let shared = Arc::new(Mutex::new(std::mem::take(client)));
    let mut transport = GnomeBridgeClient {
        client: Arc::clone(&shared),
        held: Arc::default(),
        outputs_fresh: Arc::new(AtomicBool::new(false)),
        hotkeys: Arc::new(HotkeyBook::default()),
    };
    let result = submit(&mut transport);
    drop(transport);
    *client = Arc::into_inner(shared)
        .expect("the transport is dropped")
        .into_inner()
        .unwrap_or_else(PoisonError::into_inner);
    result.map_err(|(GnomeBridgeError::Snapshot(error) | GnomeBridgeError::Mutation(error))| error)
}

/// Asserts that the new connection's captured wire events start at one, with no gaps.
pub fn assert_wire_sequence(client: &mut GnomeIpcClient, epoch: u64) {
    // The gate deliberately omits obsolete frame events from its application drain.
    assert_eq!(client.epoch(), epoch);
    let wire = client.take_wire_sequence().expect("wire capture started");
    assert!(!wire.is_empty(), "the connection pushed no event");
    for (index, &(event_epoch, seq)) in wire.iter().enumerate() {
        assert_eq!((event_epoch, seq), (epoch, index as u64 + 1), "{wire:?}");
    }
}
