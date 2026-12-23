// SPDX-License-Identifier: Elastic-2.0
//! The production trust list. Never ignored.
mod common;

use common::*;
use tessera_license::{IdPolicy, LicenseError, TRUSTED, verify};

/// Owner-signed `k2` canary: payload `{"v":2,"kid":"k2","id":"canary-k2","name":"","iat":0,"ent":[],"src":"manual"}`.
/// It grants nothing, so it is public.
const CANARY_K2: &str = "tessera.eyJ2IjoyLCJraWQiOiJrMiIsImlkIjoiY2FuYXJ5LWsyIiwibmFtZSI6IiIsImlhdCI6MCwiZW50IjpbXSwic3JjIjoibWFudWFsIn0.SAvDbmvd8fZiacX4WNGXeGegsAFjgA9WyO2ceFfRVpCNgqd2V2OrAhNfNLKygMgg7GWD9pR8_PS3WZwDAC2qAw";

#[test]
fn trusted_holds_exactly_k2_with_any_ids() {
    assert_eq!(TRUSTED.len(), 1);
    assert_eq!(TRUSTED[0].kid, "k2");
    assert_eq!(TRUSTED[0].ids, IdPolicy::Any);
    assert_ne!(TRUSTED[0].public, test1().public);
}

#[test]
fn k2_canary_verifies_up_to_the_entitlement_check() {
    assert_eq!(
        verify(CANARY_K2, TRUSTED),
        Err(LicenseError::NoProEntitlement)
    );
}

#[test]
fn no_trusted_entry_is_the_test1_key() {
    let test1 = test1().public;
    assert!(TRUSTED.iter().all(|key| key.public != test1));
}

#[test]
fn shared_vectors_are_unknown_under_trusted() {
    for vector in [VECTOR_STANDARD, VECTOR_EMOJI, VECTOR_EMPTY] {
        assert_eq!(verify(vector, TRUSTED), Err(LicenseError::UnknownKeyId));
    }
}
