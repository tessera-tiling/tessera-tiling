// SPDX-License-Identifier: GPL-3.0-or-later
//! Read-only folder status.
use super::*;
use serde_json::Value;

// Use the same positional encoding for a missing value and its displayed JSON null.
pub(super) fn answer_key(key: &str, local: Option<&Value>, remote: Option<&Value>) -> String {
    let pair = serde_json::json!([key, local, remote]);
    let digest = FileDigest::of(pair.to_string().as_bytes());
    format!("{}:{key}", &digest.sha256[..STAMP])
}

/// The length of the digest in an answer key: short enough to type.
const STAMP: usize = 16;

fn is_stamp(text: &str) -> bool {
    text.len() == STAMP && text.bytes().all(|b| b.is_ascii_hexdigit())
}

/// The key in an answer key, `None` for a plain key.
pub(super) fn shown_key(answer: &str) -> Option<&str> {
    let (stamp, key) = answer.split_once(':')?;
    is_stamp(stamp).then_some(key)
}

impl ConflictRecord {
    /// The resolve argument for the two values displayed together.
    pub(super) fn answer_key(&self) -> String {
        answer_key(&self.key, self.local.as_ref(), self.remote.as_ref())
    }
}

impl App {
    /// The whole answer key for a digest alone, which the status prints; another answer as it is.
    pub(super) fn whole_answer(&self, answer: &str) -> Result<String, SyncError> {
        if !is_stamp(answer) {
            return Ok(answer.to_owned());
        }
        self.sync_records()?
            .ok_or(SyncError::Off)?
            .conflicts
            .iter()
            .map(ConflictRecord::answer_key)
            .find(|key| key.starts_with(answer))
            .ok_or_else(|| {
                let path = self.store.path().to_owned();
                ConfigError::ChangedDuringSave { path }.into()
            })
    }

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
        let records = self.sync_records();
        let failure = records.as_ref().err().map(ToString::to_string);
        let conflicts = records.as_ref().ok().map(|records| {
            records
                .iter()
                .flat_map(|records| &records.conflicts)
                .filter_map(|record| {
                    let mut shown = to_json(record)?;
                    shown["answer_key"] = record.answer_key().into();
                    Some(shown)
                })
                .collect::<Vec<_>>()
        });
        let base = records.ok().flatten().map(|records| records.base);
        serde_json::json!({
            "enabled": self.sync.active(),
            "folder": link.and_then(|link| link.settings.folder.as_ref()),
            "system":crate::platform::sync_system(),
            "machines": self.sync.computers.values().collect::<Vec<_>>(),
            "label": link.map(|link| link.settings.machine_label.as_str()),
            "machine": link.map(|link| link.machine.as_str()),
            "seen": base.as_ref().map(|base| &base.seen),
            "incomplete": self.sync.incomplete,
            "waiting": waiting,
            "conflicts": conflicts,
            "restored": base.as_ref().map(|base| &base.restored),
            "last_error": failure.as_ref().or(self.sync.last_error.as_ref()),
            "last_export": self.sync.last_export,
            "last_import": self.sync.last_import,
        })
    }
}
