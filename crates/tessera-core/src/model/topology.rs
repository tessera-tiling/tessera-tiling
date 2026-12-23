// SPDX-License-Identifier: GPL-3.0-or-later
//! Automatic layout profile persistence keyed by connected monitor topology.

use std::collections::BTreeMap;

use super::{LayoutMemory, OutputKey, TilingScope, WorkspaceId, renumber::renumbered};

/// Canonical, order-independent key for a set of connected [`OutputKey`]s.
#[derive(
    Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, serde::Serialize, serde::Deserialize,
)]
pub struct TopologyKey(pub Vec<OutputKey>);

impl TopologyKey {
    /// Normalizes `outputs` into a sorted, deduplicated [`TopologyKey`].
    #[must_use]
    pub fn from_outputs(outputs: impl IntoIterator<Item = OutputKey>) -> Self {
        let mut keys: Vec<OutputKey> = outputs.into_iter().collect();
        keys.sort();
        keys.dedup();
        Self(keys)
    }

    /// Stable storage identifier joining keys with `+`.
    #[must_use]
    pub fn as_storage_id(&self) -> String {
        self.0
            .iter()
            .map(OutputKey::as_str)
            .collect::<Vec<_>>()
            .join("+")
    }
}

/// Arrangement settings saved per monitor topology.
#[derive(Clone, Debug, PartialEq)]
pub struct TopologyProfile {
    pub layout_memory: LayoutMemory,
    /// The workspace `main_pane_ratio` belongs to. `None` with [`LayoutMemory::Global`], and in
    /// the settings of a version that did not save it.
    pub workspace: Option<WorkspaceId>,
    /// `None` once its workspace is removed.
    pub main_pane_ratio: Option<f64>,
    pub gap: u32,
    pub scope: TilingScope,
}

/// Store of [`TopologyProfile`]s indexed by [`TopologyKey`].
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TopologyProfileStore {
    profiles: BTreeMap<TopologyKey, TopologyProfile>,
}

impl TopologyProfileStore {
    /// Saves or overwrites the profile for `key`.
    pub fn save(&mut self, key: TopologyKey, profile: TopologyProfile) {
        self.profiles.insert(key, profile);
    }

    /// Looks up the profile stored for `key`.
    #[must_use]
    pub fn get(&self, key: &TopologyKey) -> Option<&TopologyProfile> {
        self.profiles.get(key)
    }

    /// Number of stored topology profiles.
    #[must_use]
    pub fn len(&self) -> usize {
        self.profiles.len()
    }

    /// Returns `true` when no topology profiles have been saved.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.profiles.is_empty()
    }

    /// Iterates over all stored `(TopologyKey, TopologyProfile)` pairs.
    pub fn iter(&self) -> impl Iterator<Item = (&TopologyKey, &TopologyProfile)> {
        self.profiles.iter()
    }

    /// Follows the workspaces whose number changed. Returns whether a profile changed.
    pub fn renumber_workspaces(&mut self, moved: &BTreeMap<WorkspaceId, WorkspaceId>) -> bool {
        let mut changed = false;
        for profile in self.profiles.values_mut() {
            let Some(old) = profile.workspace else {
                continue;
            };
            profile.workspace = renumbered(moved, old);
            changed |= profile.workspace != Some(old);
            if profile.workspace.is_none() {
                profile.main_pane_ratio = None;
            }
        }
        changed
    }

    /// Saves `active_profile` under `previous` and returns the stored profile for `current`, if any.
    pub fn on_outputs_changed(
        &mut self,
        previous: &TopologyKey,
        current: &TopologyKey,
        active_profile: TopologyProfile,
    ) -> Option<TopologyProfile> {
        if !previous.0.is_empty() {
            self.profiles.insert(previous.clone(), active_profile);
        }
        self.profiles.get(current).cloned()
    }
}

/// Prefixes that name a built-in display connector.
pub const BUILTIN_CONNECTOR_PREFIXES: &[&str] = &["eDP", "LVDS", "DSI"];

/// Whether `connector` names a built-in display: a listed prefix, then a dash (`eDP-1`).
pub fn is_builtin_name(connector: &str) -> bool {
    BUILTIN_CONNECTOR_PREFIXES.iter().any(|prefix| {
        connector
            .strip_prefix(prefix)
            .is_some_and(|rest| rest.starts_with('-'))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn topology_key_normalizes_and_dedups_output_order() {
        let a = TopologyKey::from_outputs([
            OutputKey::new("DP-1"),
            OutputKey::new("eDP-1"),
            OutputKey::new("DP-1"),
        ]);
        let b = TopologyKey::from_outputs([OutputKey::new("eDP-1"), OutputKey::new("DP-1")]);
        assert_eq!(a, b);
        assert_eq!(a.as_storage_id(), "DP-1+eDP-1");
    }

    #[test]
    fn on_outputs_changed_saves_previous_and_restores_matching_profile() {
        let mut store = TopologyProfileStore::default();
        let laptop = TopologyKey::from_outputs([OutputKey::new("eDP-1")]);
        let docked = TopologyKey::from_outputs([OutputKey::new("eDP-1"), OutputKey::new("DP-1")]);

        let laptop_profile = TopologyProfile {
            layout_memory: LayoutMemory::PerWorkspace,
            workspace: Some(WorkspaceId::new(1)),
            main_pane_ratio: Some(0.55),
            gap: 8,
            scope: TilingScope::AllOutputs,
        };
        let docked_profile = TopologyProfile {
            layout_memory: LayoutMemory::Global,
            workspace: None,
            main_pane_ratio: Some(0.65),
            gap: 16,
            scope: TilingScope::AllOutputs,
        };

        store.save(docked.clone(), docked_profile.clone());
        let restored = store.on_outputs_changed(&laptop, &docked, laptop_profile.clone());
        assert_eq!(restored, Some(docked_profile));
        assert_eq!(store.get(&laptop), Some(&laptop_profile));
    }

    #[test]
    fn a_profile_follows_the_number_of_its_workspace_and_forgets_a_removed_one() {
        let key = TopologyKey::from_outputs([OutputKey::new("eDP-1")]);
        let on = |workspace| TopologyProfile {
            layout_memory: LayoutMemory::PerWorkspace,
            workspace: Some(WorkspaceId::new(workspace)),
            main_pane_ratio: Some(0.7),
            gap: 8,
            scope: TilingScope::AllOutputs,
        };
        // Workspace 0 was removed: 1 and 2 are 0 and 1 now.
        let moved =
            [(1, 0), (2, 1)].map(|(old, new)| (WorkspaceId::new(old), WorkspaceId::new(new)));
        for (old, new) in [(0, None), (1, Some(0)), (2, Some(1))] {
            let mut store = TopologyProfileStore::default();
            store.save(key.clone(), on(old));
            assert!(store.renumber_workspaces(&BTreeMap::from(moved)));
            let profile = store.get(&key).unwrap();
            assert_eq!(
                (profile.workspace, profile.main_pane_ratio),
                (new.map(WorkspaceId::new), new.map(|_| 0.7)),
                "workspace {old}"
            );
        }
        // A size saved without its workspace still waits for one.
        let mut store = TopologyProfileStore::default();
        let old = TopologyProfile {
            workspace: None,
            ..on(0)
        };
        store.save(key.clone(), old.clone());
        assert!(!store.renumber_workspaces(&BTreeMap::from(moved)));
        assert_eq!(store.get(&key), Some(&old));
    }
}

#[cfg(test)]
mod connector_tests {
    use super::*;

    #[test]
    fn only_a_listed_prefix_followed_by_a_dash_is_built_in() {
        for name in ["eDP-1", "LVDS-1", "DSI-1", "eDP-2-1"] {
            assert!(is_builtin_name(name), "{name} is built in");
        }
        for name in ["", "eDP", "eDPX-1", "XeDP-1", "DP-1-eDP", "HDMI-1"] {
            assert!(!is_builtin_name(name), "{name} is not built in");
        }
    }
}
