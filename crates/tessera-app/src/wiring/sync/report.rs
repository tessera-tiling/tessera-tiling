// SPDX-License-Identifier: GPL-3.0-or-later
//! Read-only folder status.
use super::*;
impl App {
    /// What sync is doing, for `ReadSync`.
    pub fn sync_report(&self) -> serde_json::Value {
        let link = self.sync.link.as_ref();
        let waiting: Vec<&String> = self
            .sync
            .incomplete
            .iter()
            .filter(|(_, polls)| **polls >= WAITING_AFTER)
            .map(|(machine, _)| machine)
            .collect();
        serde_json::json!({
            "enabled": self.sync.active(),
            "folder": link.and_then(|link| link.settings.folder.as_ref()),
            "system":crate::platform::sync_system(),
            "machines": self.sync.computers.values().collect::<Vec<_>>(),
            "label": link.map(|link| link.settings.machine_label.as_str()),
            "machine": link.map(|link| link.machine.as_str()),
            "seen": link.map(|link| link.recorded().seen),
            "incomplete": self.sync.incomplete,
            "waiting": waiting,
            "conflicts": self.sync_conflicts().iter().filter_map(to_json).collect::<Vec<_>>(),
            "restored": link.map(|link| link.recorded().restored),
            "last_error": self.sync.last_error,
            "last_export": self.sync.last_export,
            "last_import": self.sync.last_import,
        })
    }
}
