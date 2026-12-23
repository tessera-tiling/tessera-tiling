// SPDX-License-Identifier: GPL-3.0-or-later
//! Session-local names for Preferences. Keep only the last known inventory.
use super::{BTreeMap, Snapshot};

#[derive(Debug, Ord, PartialOrd, Eq, PartialEq)]
enum Key {
    Backend(String),
    Number(u32),
}

#[derive(Debug, Default)]
pub(in crate::wiring) struct Identities {
    next: u64,
    known: BTreeMap<Key, (u32, u64)>,
}

impl Identities {
    pub(super) fn observe(&mut self, snapshot: &Snapshot, stable_numbers: bool) {
        if snapshot.workspaces.is_empty() {
            return;
        }
        let mut old = std::mem::take(&mut self.known);
        if !stable_numbers && snapshot.workspaces.len() < old.len() {
            // Without a key we cannot tell which number was recycled.
            old.retain(|key, _| matches!(key, Key::Backend(_)));
        }
        for (index, workspace) in snapshot.workspaces.iter().enumerate() {
            let number = workspace.raw();
            let key = snapshot
                .workspace_keys
                .get(index)
                .map_or(Key::Number(number), |k| Key::Backend(k.clone()));
            let identity = old.remove(&key).map_or_else(
                || {
                    self.next += 1;
                    self.next
                },
                |(_, identity)| identity,
            );
            self.known.insert(key, (number, identity));
        }
    }

    pub(in crate::wiring) fn by_number(&self) -> BTreeMap<u32, u64> {
        self.known.values().copied().collect()
    }
}
