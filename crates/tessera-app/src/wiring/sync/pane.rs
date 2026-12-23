// SPDX-License-Identifier: GPL-3.0-or-later
//! What the session knows about folder sync, for the page that shows it.

use crate::extensions::SyncFacts;

use super::{App, ConflictRecord, SyncError, SyncLink, WAITING_AFTER, entries, to_json, unix_now};

impl App {
    /// The conflicts with the value this computer has now, which an answer replaces. A file
    /// that cannot be read shows the value it had.
    pub(super) fn sync_conflicts(&self) -> Vec<ConflictRecord> {
        let link = self.sync.link.as_ref();
        let mut records = link.map(SyncLink::conflicts).unwrap_or_default();
        if let Some(base) = link.filter(|_| !records.is_empty()).map(SyncLink::recorded)
            && let Ok(here) = self.local_sync_files(&base)
            && let Ok(values) = entries(&here.known(&base.files), self.store.path())
        {
            for record in &mut records {
                if here.unread(&record.key).is_none() {
                    record.local = values.get(&record.key).and_then(to_json);
                }
            }
        }
        *self.sync.listed.borrow_mut() = records
            .iter()
            .map(|record| (record.key.clone(), record.local.clone()))
            .collect();
        records
    }

    /// The user closed the notice about what came back.
    pub(crate) fn close_restored_notice(&self) -> Result<(), SyncError> {
        let link = self.sync.link.as_ref().ok_or(SyncError::Off)?;
        let mut base = link.recorded();
        base.restored.clear();
        link.save_base(&base)
    }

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
            conflicts: self
                .sync_conflicts()
                .into_iter()
                .map(|record| crate::SyncConflict {
                    key: record.key,
                    local: record.local,
                    remote: record.remote.filter(|value| !value.is_null()),
                    label: if record.label.is_empty() {
                        record.machine.chars().take(8).collect()
                    } else {
                        record.label
                    },
                })
                .collect(),
            restored: link
                .map(|link| link.recorded().restored)
                .unwrap_or_default()
                .into_iter()
                .collect(),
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
