// SPDX-License-Identifier: Elastic-2.0
//! Decode the complete record first. A partial credential can request renewal,
//! but cannot establish access.

use super::{Seat, SeatStoreError, Seats, State};
use serde_json::Value;

pub(super) enum Record {
    Ready(State),
    Damaged(Vec<u8>),
}

impl Seats {
    pub(super) fn record(&self) -> Result<Record, SeatStoreError> {
        let Some(bytes) = self.store.load()? else {
            return Ok(Record::Ready(State::default()));
        };
        if let Ok(state) = serde_json::from_slice::<State>(&bytes)
            && !state.installation.trim().is_empty()
            && state
                .seats
                .iter()
                .all(|seat| !seat.secret.trim().is_empty() && !seat.license.trim().is_empty())
        {
            return Ok(Record::Ready(state));
        }
        Ok(Record::Damaged(bytes))
    }

    /// Keeps a dated copy of a damaged record. Called right before a new one takes its place, so
    /// reading it again and again leaves no copies behind.
    pub(super) fn set_aside(&self, bytes: &[u8]) -> Result<(), SeatStoreError> {
        let date = crate::access::utc_minute(self.clock.now());
        self.store.backup(&date[..10], bytes)
    }
}

// The writer serializes the credential before the lease. Close a truncated
// object only after a complete string, never guessing any part of a secret.
fn partial(bytes: &[u8]) -> Option<Value> {
    if let Ok(value) = serde_json::from_slice(bytes) {
        return Some(value);
    }
    let marker = br#""secret":"#;
    let start = bytes
        .windows(marker.len())
        .position(|part| part == marker)?
        + marker.len();
    let mut secret = serde_json::Deserializer::from_slice(&bytes[start..]).into_iter::<String>();
    secret.next()?.ok()?;
    let mut prefix = bytes[..start + secret.byte_offset()].to_vec();
    prefix.extend_from_slice(b"}]}");
    serde_json::from_slice(&prefix).ok()
}

pub(super) fn recover(bytes: &[u8], license: &str) -> Option<State> {
    let value = partial(bytes)?;
    let installation = value["installation"].as_str()?.to_owned();
    let seat = value["seats"]
        .as_array()?
        .iter()
        .find(|seat| seat["license"] == license)?;
    let secret = seat["secret"].as_str()?.to_owned();
    if installation.trim().is_empty() || secret.trim().is_empty() {
        return None;
    }
    Some(State {
        installation,
        seats: vec![Seat {
            license: license.to_owned(),
            secret,
            generation: seat["generation"].as_u64().unwrap_or_default(),
            lease: String::new(),
            issued: 0,
            expires: 0,
        }],
        pending: value["pending"].as_str().map(str::to_owned),
        floor: value["floor"].as_u64().unwrap_or_default(),
        notice: None,
    })
}
