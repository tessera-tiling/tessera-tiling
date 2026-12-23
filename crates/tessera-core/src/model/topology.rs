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
    /// Shared layout slots of the other workspaces, keyed by their current numbers.
    pub workspace_ratios: BTreeMap<WorkspaceId, f64>,
    pub gap: u32,
    /// Storage key of the only tiled output, or all outputs when absent.
    pub scoped_output: Option<OutputKey>,
}

impl TopologyProfile {
    /// Keeps the active size in the original fields so earlier versions can read it. The sizes are
    /// those of the user, not the ones a context profile sets.
    #[must_use]
    pub fn capture(session: &super::Session, gap: u32) -> Self {
        let active = session.layout_slot(None);
        let mut workspace_ratios = BTreeMap::new();
        if active.workspace.is_some() {
            for (slot, entry) in session.layouts() {
                if slot.output.is_none()
                    && slot.workspace != active.workspace
                    && let Some(workspace) = slot.workspace
                {
                    workspace_ratios.insert(workspace, entry.user().options.main_pane_ratio);
                }
            }
        }
        Self {
            layout_memory: session.policy.layout_memory,
            workspace: active.workspace,
            main_pane_ratio: Some(session.effective(None).user().options.main_pane_ratio),
            workspace_ratios,
            gap,
            scoped_output: match session.policy.scope {
                TilingScope::AllOutputs => None,
                TilingScope::Output(id) => session.output(id).map(|output| output.key.clone()),
            },
        }
    }
}

/// Store of [`TopologyProfile`]s indexed by [`TopologyKey`].
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TopologyProfileStore {
    profiles: BTreeMap<TopologyKey, TopologyProfile>,
}

impl TopologyProfileStore {
    /// Saves the latest capture, retaining sizes for workspaces yet to appear.
    pub fn save(&mut self, key: TopologyKey, mut profile: TopologyProfile) {
        if profile.layout_memory == LayoutMemory::PerWorkspace
            && let Some(old) = self.profiles.get(&key)
            && old.layout_memory == LayoutMemory::PerWorkspace
        {
            // Renumbering already discarded removed workspaces. The former active
            // workspace may now belong among the other sizes.
            let primary = old.workspace.zip(old.main_pane_ratio);
            for (workspace, ratio) in primary
                .into_iter()
                .chain(old.workspace_ratios.iter().map(|(&id, &ratio)| (id, ratio)))
            {
                if Some(workspace) != profile.workspace {
                    profile.workspace_ratios.entry(workspace).or_insert(ratio);
                }
            }
        }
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
            let mut ratios = BTreeMap::new();
            for (old, ratio) in std::mem::take(&mut profile.workspace_ratios) {
                let new = renumbered(moved, old);
                changed |= new != Some(old);
                if let Some(workspace) = new {
                    ratios.insert(workspace, ratio);
                }
            }
            profile.workspace_ratios = ratios;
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
    /// Gives `current` the profile of a set that names the same monitors in another way, when
    /// nothing is stored for `current` itself. `names` has all names of each connected monitor.
    /// The other set stays.
    pub fn adopt(&mut self, current: &TopologyKey, names: &[&[String]]) {
        if self.profiles.contains_key(current) {
            return;
        }
        let fits = |set: &&TopologyKey| set.0.len() == names.len() && one_each(&set.0, names);
        let rank = |set: &&TopologyKey| -> usize {
            let place = |key: &OutputKey| {
                let places = names.iter();
                places
                    .filter_map(|names| names.iter().position(|name| name == key.as_str()))
                    .min()
            };
            set.0.iter().filter_map(place).sum()
        };
        let found = self.profiles.keys().filter(fits).min_by_key(rank);
        if let Some(profile) = found.and_then(|set| self.profiles.get(set)).cloned() {
            self.profiles.insert(current.clone(), profile);
        }
    }

    /// Saves `active_profile` under `previous` and returns the stored profile for `current`, if any.
    pub fn on_outputs_changed(
        &mut self,
        previous: &TopologyKey,
        current: &TopologyKey,
        active_profile: TopologyProfile,
    ) -> Option<TopologyProfile> {
        if !previous.0.is_empty() {
            self.save(previous.clone(), active_profile);
        }
        self.profiles.get(current).cloned()
    }
}

/// Whether every key names a monitor of its own. Equal monitors share a name, so a key can have
/// more than one choice.
fn one_each(keys: &[OutputKey], names: &[&[String]]) -> bool {
    let Some((key, keys)) = keys.split_first() else {
        return true;
    };
    (0..names.len()).any(|at| {
        names[at].iter().any(|name| name == key.as_str())
            && one_each(keys, &[&names[..at], &names[at + 1..]].concat())
    })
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
mod tests;

#[cfg(test)]
mod connector_tests;
