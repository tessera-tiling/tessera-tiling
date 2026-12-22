// SPDX-License-Identifier: GPL-3.0-or-later
//! Merge of the Shared keys and snapshot files of two machines. Each entry carries
//! the edits its value includes, so the merge knows which value is newer without a
//! common base. A conflict keeps the local value and records the remote one, so no
//! edit is dropped silently.

use std::collections::BTreeMap;

/// The last generation included of each machine.
pub type Clock = BTreeMap<String, u64>;

/// Whether `clock` includes every generation of `other`.
#[must_use]
pub fn includes(clock: &Clock, other: &Clock) -> bool {
    other
        .iter()
        .all(|(machine, generation)| clock.get(machine) >= Some(generation))
}

/// Adds the generations of `other` to `clock`.
pub fn include(clock: &mut Clock, other: &Clock) {
    for (machine, generation) in other {
        let seen = clock.entry(machine.clone()).or_default();
        *seen = (*seen).max(*generation);
    }
}

/// The keys and files of one machine.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Entries<V> {
    /// The value of each key or relative file path.
    pub values: BTreeMap<String, V>,
    /// The edits the value of each key includes. A key with edits and no value was
    /// removed; a key without edits was not edited since sync began; a key with neither
    /// is not synced by that machine.
    pub edits: BTreeMap<String, Clock>,
}

/// A key or file both machines changed differently.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Conflict<V> {
    /// The key or relative file path.
    pub key: String,
    /// The value kept on this machine; `None` when removed locally.
    pub local: Option<V>,
    /// The other machine's value; `None` when removed there.
    pub remote: Option<V>,
}

/// The result of merging the entries of another machine.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Merged<V> {
    /// Remote changes to apply locally; `None` removes the key or file.
    pub apply: BTreeMap<String, Option<V>>,
    /// Keys and files left local, with both values.
    pub conflicts: Vec<Conflict<V>>,
    /// Keys and files on which the other machine's edits brought agreement.
    pub settled: Vec<String>,
    /// The edits each entry includes after the merge.
    pub edits: BTreeMap<String, Clock>,
}

/// Merges `remote` into `local`, entry by entry: the value that includes the edits of
/// the other one wins; two values that do not are a conflict.
#[must_use]
pub fn merge<V: Clone + PartialEq>(local: &Entries<V>, remote: &Entries<V>) -> Merged<V> {
    merge_with_defaults(local, remote, None, |_| false)
}

/// Without a common history, compare unedited entries against the built-in
/// values. Files have no built-in value. An explicit deletion still has edits.
///
/// `unread` names the entries this machine cannot read now: nobody knows whether the user
/// changed them, so a change of the other machine is a conflict and replaces nothing.
#[must_use]
pub fn merge_with_defaults<V: Clone + PartialEq>(
    local: &Entries<V>,
    remote: &Entries<V>,
    defaults: Option<&BTreeMap<String, V>>,
    unread: impl Fn(&str) -> bool,
) -> Merged<V> {
    let mut merged = Merged {
        apply: BTreeMap::new(),
        conflicts: Vec::new(),
        settled: Vec::new(),
        edits: local.edits.clone(),
    };
    let mut keys: Vec<&String> = local
        .values
        .keys()
        .chain(remote.values.keys())
        .chain(remote.edits.keys())
        .collect();
    keys.sort_unstable();
    keys.dedup();
    let none = Clock::new();
    for key in keys {
        let (mine, theirs) = (local.values.get(key), remote.values.get(key));
        let my_edits = local.edits.get(key).unwrap_or(&none);
        let their_edits = remote.edits.get(key).unwrap_or(&none);
        if let Some(defaults) = defaults
            && my_edits.is_empty()
            && their_edits.is_empty()
            && mine != theirs
        {
            let default = defaults.get(key);
            if theirs.is_none() || theirs == default {
                continue;
            }
            if (mine.is_none() || mine == default) && !unread(key) {
                merged.apply.insert(key.clone(), theirs.cloned());
                continue;
            }
        }
        let newer = !includes(my_edits, their_edits);
        if mine == theirs || (newer && includes(their_edits, my_edits) && !unread(key)) {
            if newer {
                include(merged.edits.entry(key.clone()).or_default(), their_edits);
                merged.settled.push(key.clone());
            }
            if mine != theirs {
                merged.apply.insert(key.clone(), theirs.cloned());
            }
        } else if newer || (my_edits.is_empty() && their_edits.is_empty() && theirs.is_some()) {
            merged.conflicts.push(Conflict {
                key: key.clone(),
                local: mine.cloned(),
                remote: theirs.cloned(),
            });
        }
    }
    merged
}
