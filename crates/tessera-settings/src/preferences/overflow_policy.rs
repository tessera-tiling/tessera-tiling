// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_core::overflow::OverflowPolicy;

use crate::limits::OVERFLOW_POLICY_KEYS;

/// The configuration spelling of the overflow policy.
///
/// The policy itself is protocol-neutral policy in the core, so it carries no
/// serialization: this crate owns the string form, exactly like it owns the
/// string form of [`tessera_core::layout::LayoutId::key`].
pub fn overflow_policy_key(policy: OverflowPolicy) -> &'static str {
    // The match keeps the compiler checking every policy; the unit test pins the
    // order of the table it indexes.
    let position = match policy {
        OverflowPolicy::MoveToOutput => 0,
        OverflowPolicy::Float => 1,
        OverflowPolicy::ShrinkNeighbors => 2,
        OverflowPolicy::Minimize => 3,
    };
    OVERFLOW_POLICY_KEYS[position].1
}

/// Decodes an overflow policy key, returning `None` for keys Tessera does not
/// implement.
pub(super) fn overflow_policy_from_key(key: &str) -> Option<OverflowPolicy> {
    OVERFLOW_POLICY_KEYS
        .iter()
        .find_map(|&(policy, spelling)| (spelling == key).then_some(policy))
}

/// Serde adapter that writes the policy as a plain string.
///
/// The core type stays free of serialization concerns, so the configuration
/// layer spells the policy out in YAML and reads it back the same way.
pub(super) mod as_key {
    use serde::{Deserialize, Deserializer, Serializer};

    use super::{OverflowPolicy, overflow_policy_from_key, overflow_policy_key};

    pub fn serialize<S>(policy: &OverflowPolicy, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_str(overflow_policy_key(*policy))
    }

    pub fn deserialize<'de, D>(deserializer: D) -> Result<OverflowPolicy, D::Error>
    where
        D: Deserializer<'de>,
    {
        let key = String::deserialize(deserializer)?;
        overflow_policy_from_key(&key)
            .ok_or_else(|| serde::de::Error::custom(format!("unknown overflow policy: {key}")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_overflow_policy_key_decodes_to_its_policy_and_back() {
        for (policy, spelling) in OVERFLOW_POLICY_KEYS {
            assert_eq!(overflow_policy_key(policy), spelling);
            assert_eq!(overflow_policy_from_key(spelling), Some(policy));
        }
        assert_eq!(overflow_policy_from_key("tile-it-all"), None);
    }
}
