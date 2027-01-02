// SPDX-License-Identifier: Elastic-2.0
//! Wire contract of `tessera-protocol`, one test per (type, rule), grouped by subject.

mod change;
mod identity;
mod request;
mod response;

use std::fmt::Debug;

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

/// Serializes to exactly `expected_json`, then reads back equal from both a value and a string.
fn assert_roundtrip<T>(value: &T, expected_json: Value)
where
    T: Serialize + DeserializeOwned + Debug + PartialEq,
{
    let serialized = serde_json::to_value(value).expect("serialization must succeed");
    assert_eq!(
        serialized, expected_json,
        "serialized JSON did not match expected representation"
    );

    let deserialized: T =
        serde_json::from_value(serialized).expect("deserialization from value must succeed");
    assert_eq!(
        &deserialized, value,
        "round-trip value did not match original"
    );

    let json_str = serde_json::to_string(value).expect("to_string must succeed");
    let from_str: T = serde_json::from_str(&json_str).expect("from_str must succeed");
    assert_eq!(
        &from_str, value,
        "round-trip from str did not match original"
    );
}

/// The deserialization error message for a payload that must be rejected.
fn rejection<T: DeserializeOwned + Debug>(value: Value) -> String {
    serde_json::from_value::<T>(value)
        .expect_err("payload must be rejected")
        .to_string()
}
