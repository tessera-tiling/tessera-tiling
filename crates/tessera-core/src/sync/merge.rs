// SPDX-License-Identifier: GPL-3.0-or-later
//! Three-way merge of Shared keys and snapshot files against the last common
//! base. A conflict keeps the local value and records the remote one, so no
//! edit is dropped silently.

use std::collections::BTreeMap;

/// What to do with one key or file after a three-way merge.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Outcome<T> {
    /// The local value stays: nothing changed remotely, or both sides agree.
    KeepLocal,
    /// Only the remote side changed; `None` removes the key or file.
    TakeRemote(Option<T>),
    /// Both sides changed differently; the local value stays.
    Conflict {
        /// The remote value; `None` when the remote side removed it.
        remote: Option<T>,
    },
}

/// Merges one key or file; `None` is absent on that side.
#[must_use]
pub fn merge3<T: Clone + PartialEq>(
    base: Option<&T>,
    local: Option<&T>,
    remote: Option<&T>,
) -> Outcome<T> {
    if local == remote || remote == base {
        Outcome::KeepLocal
    } else if local == base {
        Outcome::TakeRemote(remote.cloned())
    } else {
        Outcome::Conflict {
            remote: remote.cloned(),
        }
    }
}

/// A key or file both machines changed differently.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Conflict<K, V> {
    /// The key or relative file path.
    pub key: K,
    /// The value kept on this machine; `None` when removed locally.
    pub local: Option<V>,
    /// The other machine's value; `None` when removed there.
    pub remote: Option<V>,
}

/// The result of merging a whole key set or file set.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Merged<K, V> {
    /// Remote changes to apply locally; `None` removes the key or file.
    pub apply: BTreeMap<K, Option<V>>,
    /// Keys and files left local, with both values.
    pub conflicts: Vec<Conflict<K, V>>,
}

/// Merges every key present on any side with [`merge3`].
#[must_use]
pub fn merge_maps<K: Clone + Ord, V: Clone + PartialEq>(
    base: &BTreeMap<K, V>,
    local: &BTreeMap<K, V>,
    remote: &BTreeMap<K, V>,
) -> Merged<K, V> {
    let mut keys: Vec<&K> = base
        .keys()
        .chain(local.keys())
        .chain(remote.keys())
        .collect();
    keys.sort_unstable();
    keys.dedup();
    let mut merged = Merged {
        apply: BTreeMap::new(),
        conflicts: Vec::new(),
    };
    for key in keys {
        match merge3(base.get(key), local.get(key), remote.get(key)) {
            Outcome::KeepLocal => {}
            Outcome::TakeRemote(value) => {
                merged.apply.insert(key.clone(), value);
            }
            Outcome::Conflict { remote } => merged.conflicts.push(Conflict {
                key: key.clone(),
                local: local.get(key).cloned(),
                remote,
            }),
        }
    }
    merged
}
