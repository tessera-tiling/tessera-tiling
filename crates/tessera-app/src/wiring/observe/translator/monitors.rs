// SPDX-License-Identifier: GPL-3.0-or-later
//! Monitor identities and changes since the previous snapshot.
use super::{
    BTreeMap, EdidIdentity, MonitorChange, ObservationTranslator, OutputId, OutputKey, TopologyKey,
};

impl ObservationTranslator {
    /// What changed on the outputs of the last translation.
    pub(in crate::wiring) fn monitor_changes(&self) -> &BTreeMap<OutputId, MonitorChange> {
        &self.changes
    }

    /// The earlier and the present key of each output that kept its monitor.
    pub(in crate::wiring) fn renamed_monitors(&self) -> &[(String, String)] {
        &self.renamed
    }

    /// The earlier and the present key of the set of monitors, when the same monitors are
    /// connected under another name.
    pub(in crate::wiring) fn renamed_set(&self) -> Option<(&TopologyKey, &TopologyKey)> {
        Some((self.renamed_set.as_ref()?, &self.set.as_ref()?.1))
    }

    /// A scoped output can already be disconnected when the earlier set is saved.
    pub(in crate::wiring) fn previous_output_key(
        &self,
        set: &TopologyKey,
        output: OutputId,
    ) -> Option<OutputKey> {
        set.0
            .iter()
            .find(|key| self.seats.get(key.as_str()) == Some(&output))
            .cloned()
    }

    /// What names the monitor on `output` on every system and port, as far as that is known:
    /// equal monitors have the same name here.
    pub(in crate::wiring) fn monitor_identity(&self, output: OutputId) -> Option<String> {
        let known = self.monitors.get(&output)?;
        Some(
            known
                .identity
                .as_ref()
                .map_or_else(|| known.key.clone(), EdidIdentity::key),
        )
    }
}
