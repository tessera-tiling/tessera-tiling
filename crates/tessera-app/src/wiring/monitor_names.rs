// SPDX-License-Identifier: GPL-3.0-or-later
//! What the session does when a monitor has another name, or another monitor is on a known output.

use std::collections::BTreeSet;

use tessera_config::MonitorNames;
use tessera_core::model::TopologyKey;

use super::layout_suggestions::stored_dismissals;
use super::observe::MonitorChange;
use super::*;
use crate::wiring::frame_conciliation::trace::RelayoutCause;

impl App {
    /// The connected output with the storage key `name`. The store has put the entries of its
    /// other names under this key.
    pub(super) fn output_of_key(&self, name: &str) -> Option<OutputId> {
        self.translator
            .output_keys()
            .iter()
            .find_map(|(output, key)| (key.key == name).then_some(*output))
    }

    /// Gives the names of the connected monitors to everything that stores something under them.
    pub(super) fn follow_monitor_names(&mut self) {
        let keys = self.translator.output_keys().values();
        let names = keys
            .map(|key| MonitorNames {
                names: key.names.clone(),
                with_handle: key.with_handle.clone(),
            })
            .collect();
        let saved = self.store.set_monitors(names, self.clock.now());
        if saved.as_ref().is_ok_and(|changed| !changed) {
            return;
        }
        self.report_failed_save(saved.map(drop));
        self.layout_suggestions
            .learn_dismissed(stored_dismissals(&self.store.config));
        self.layout_suggestions
            .rename(self.translator.renamed_monitors());
        if let Some((before, now)) = self.translator.renamed_set() {
            self.monitors.rename_set(before, now);
            if self.current_topology_key.as_ref() == Some(before) {
                self.current_topology_key = Some(now.clone());
            }
        }
    }

    /// The key of the connected monitor that has `name`, now or in an earlier build. The first one
    /// on the screen has a name that equal monitors share.
    pub(super) fn monitor_key(&self, name: &str) -> Option<&str> {
        let keys = self.translator.output_keys();
        let outputs = self.state.outputs.iter();
        let keys: Vec<_> = outputs.filter_map(|output| keys.get(&output.id)).collect();
        let own = keys.iter().find(|key| key.key == name);
        own.or_else(|| {
            keys.iter()
                .find(|key| key.names.iter().any(|own| own == name))
        })
        .map(|key| key.key.as_str())
    }

    /// Forgets the layouts of each output whose monitor or EDID changed, and adds it to `late`,
    /// so its entries are read from the configuration before one is written under its new key.
    pub(super) fn forget_changed_monitors(&mut self, late: &mut BTreeSet<OutputId>) {
        // Without a restore the layout on screen is the only one of the same monitor.
        let restores = self.restore_layouts_on_launch() || self.per_workspace_layouts_enabled();
        for (output, change) in self.translator.monitor_changes() {
            if match change {
                MonitorChange::Renamed => false,
                MonitorChange::Facts => restores,
                MonitorChange::Other => true,
            } {
                self.state.forget_output(*output);
                late.insert(*output);
                self.frames.owe(RelayoutCause::WorkspaceLayout);
            }
        }
    }

    /// Writes the layouts under the present keys when an equal monitor came or went: an older
    /// entry under such a key must not win at the next start.
    pub(super) fn persist_renamed_monitors(&mut self) {
        let mut changes = self.translator.monitor_changes().values();
        if changes.any(|change| *change == MonitorChange::Renamed) {
            self.persist_output_layouts();
            self.persist_workspace_layouts();
        }
    }

    /// Gives the present set of monitors the settings stored under other names of the same ones.
    pub(super) fn adopt_topology_profile(&mut self, key: &TopologyKey) {
        let keys = self.translator.output_keys().values();
        let names: Vec<&[String]> = keys.map(|key| key.names.as_slice()).collect();
        self.topology_profiles.adopt(key, &names);
    }
}
