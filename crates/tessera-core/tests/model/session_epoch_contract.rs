// SPDX-License-Identifier: GPL-3.0-or-later
//! What `SessionEpoch` guarantees on its own.
//!
//! The core has no handle-generation type: an id (`WindowId`, `WorkspaceId`,
//! `OutputId`) is opaque and meaningful only inside the `SessionEpoch` of the
//! session that produced it. The type itself only guarantees a non-zero value
//! and a lossless wire form; that a restarted backend session really yields a
//! new epoch is the backends' contract, which a backend contract test checks
//! on an accepted handshake.

use tessera_core::SessionEpoch;

#[test]
fn an_epoch_is_never_zero() {
    assert_eq!(SessionEpoch::from_raw(0), None);
    assert!(SessionEpoch::from_raw(u64::MAX).is_some());
}

#[test]
fn a_zero_epoch_cannot_come_in_through_deserialization() {
    assert!(serde_json::from_str::<SessionEpoch>("0").is_err());
    let epoch: SessionEpoch = serde_json::from_str("7").expect("a non-zero epoch parses");
    assert_eq!(epoch.get(), 7);
}

#[test]
fn an_epoch_survives_a_serialization_round_trip_unchanged() {
    let epoch = SessionEpoch::from_raw(2).expect("a non-zero epoch");
    let text = serde_json::to_string(&epoch).unwrap();
    assert_eq!(serde_json::from_str::<SessionEpoch>(&text).unwrap(), epoch);
    assert_eq!(epoch.to_string(), "epoch:2");
}

#[test]
fn next_epoch_is_strictly_increasing_and_uses_later_clock_value() {
    let epoch = SessionEpoch::from_raw(7).expect("a non-zero epoch");
    assert_eq!(epoch.next_after(9).map(SessionEpoch::get), Some(9));
    assert_eq!(epoch.next_after(1).map(SessionEpoch::get), Some(8));
    assert_eq!(
        SessionEpoch::from_raw(u64::MAX)
            .expect("a non-zero epoch")
            .next_after(0),
        None
    );
}
