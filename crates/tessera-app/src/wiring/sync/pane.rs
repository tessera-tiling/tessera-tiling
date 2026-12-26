// SPDX-License-Identifier: GPL-3.0-or-later
//! What the session knows about folder sync, for the page that shows it.

use crate::extensions::SyncFacts;

use super::{App, Records, SyncError, WAITING_AFTER, entries, to_json, unix_now};

impl App {
    /// The conflicts with the value this computer has now, which an answer replaces. A file
    /// that cannot be read shows the value it had.
    pub(super) fn sync_records(&self) -> Result<Option<Records>, SyncError> {
        let Some(link) = self.sync.link.as_ref() else {
            return Ok(None);
        };
        let mut records = link.read_records(super::records::Purpose::Display)?;
        let base = &records.base;
        if !records.conflicts.is_empty()
            && let Ok(here) = self.local_sync_files(base)
            && let Ok(values) = entries(&here.known(&base.files), self.store.path())
        {
            for record in &mut records.conflicts {
                if here.unread(&record.key).is_none() {
                    record.local = values.get(&record.key).and_then(to_json);
                }
            }
        }
        Ok(Some(records))
    }

    /// The user closed the notice about what came back.
    pub(crate) fn close_restored_notice(&self) -> Result<(), SyncError> {
        let link = self.sync.link.as_ref().ok_or(SyncError::Off)?;
        let mut base = link.recorded()?.base;
        base.restored.clear();
        link.save_base(&base)
    }

    /// The sync facts; the failure is in the session's language.
    pub(crate) fn sync_facts(&self) -> SyncFacts {
        let now = unix_now();
        let minutes = |at: Option<u64>| at.map(|at| now.saturating_sub(at) / 60);
        let link = self.sync.link.as_ref();
        let records = self.sync_records();
        let failure = records
            .as_ref()
            .err()
            .map(|error| (error.message_id(), error.refused_file()));
        let (conflicts, restored) = match records {
            Ok(Some(records)) => (records.conflicts, records.base.restored),
            Ok(None) | Err(_) => (Vec::new(), Default::default()),
        };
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
            conflicts: conflicts
                .into_iter()
                .map(|record| crate::SyncConflict {
                    answer_key: record.answer_key(),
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
            restored: restored.into_iter().collect(),
            last_error: failure
                .as_ref()
                .or(self.sync.last_error_shown.as_ref())
                .map(|(id, file)| {
                    let text = self.localizer.text(*id);
                    match file {
                        Some(file) => format!("{text}: {file}"),
                        None => text,
                    }
                }),
        }
    }
}
