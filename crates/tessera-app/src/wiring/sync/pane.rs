// SPDX-License-Identifier: GPL-3.0-or-later
//! What the session knows about folder sync, for the page that shows it.

use crate::extensions::SyncFacts;

use super::{App, WAITING_AFTER, unix_now};

impl App {
    /// The sync facts; the failure is in the session's language.
    pub(crate) fn sync_facts(&self) -> SyncFacts {
        let now = unix_now();
        let minutes = |at: Option<u64>| at.map(|at| now.saturating_sub(at) / 60);
        let link = self.sync.link.as_ref();
        SyncFacts {
            enabled: self.sync.active(),
            folder: link
                .and_then(|link| link.settings.folder.as_ref())
                .map(|folder| folder.display().to_string()),
            machine: link.map(|link| {
                format!(
                    "{} · {}",
                    link.settings.machine_label,
                    crate::platform::sync_system()
                )
            }),
            last_export_minutes: minutes(self.sync.last_export),
            last_import_minutes: minutes(self.sync.last_import),
            machines: self.sync.computers.values().cloned().collect(),
            unreachable: self.sync.unreachable,
            waiting: self
                .sync
                .incomplete
                .iter()
                .filter(|(_, polls)| **polls >= WAITING_AFTER)
                .map(|(machine, _)| machine.clone())
                .collect(),
            conflicts: link
                .map(|link| {
                    link.conflicts()
                        .into_iter()
                        .map(|record| crate::SyncConflict {
                            key: record.key,
                            local: record.local,
                            remote: record.remote,
                            label: if record.label.is_empty() {
                                record.machine.chars().take(8).collect()
                            } else {
                                record.label
                            },
                        })
                        .collect()
                })
                .unwrap_or_default(),
            last_error: self.sync.last_error_shown.as_ref().map(|(id, file)| {
                let text = self.localizer.text(*id);
                match file {
                    Some(file) => format!("{text}: {file}"),
                    None => text,
                }
            }),
        }
    }
}
