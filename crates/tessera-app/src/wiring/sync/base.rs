// SPDX-License-Identifier: GPL-3.0-or-later
//! What this machine recorded at its last export or import, and the edits made since.
use super::*;

/// What this machine recorded at its last export or import.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub(super) struct Base {
    /// The generation seen of each machine, this one included.
    pub(super) seen: Clock,
    /// The generation of the last snapshot of each machine that this one imported itself.
    /// `None` in a base written before this field.
    #[serde(default)]
    pub(super) read: Option<Clock>,
    pub(super) files: Files,
    /// Empty in a base written before this field.
    #[serde(default)]
    pub(super) edits: Edits,
    /// The edits of the last snapshot exported and of the last one imported.
    #[serde(default)]
    pub(super) exported: Edits,
    #[serde(default)]
    pub(super) imported: Edits,
    /// What was published before a version that writes edits, here or on a machine imported
    /// since: an entry without edits may hold an edit up to it.
    #[serde(default)]
    pub(super) before_update: Clock,
    /// The identity of the last snapshots this machine wrote, by generation.
    #[serde(default)]
    pub(super) own: BTreeMap<u64, String>,
    /// The snapshots of the other machines that the values come from, the newest ones of each.
    #[serde(default)]
    pub(super) included: BTreeMap<String, Snapshots>,
    #[serde(default)]
    pub(super) computers: BTreeMap<String, SyncComputer>,
    /// The configuration file was missing: its settings were not removed by the user, and
    /// come back from `files`.
    #[serde(default)]
    pub(super) lost: bool,
    /// The files that this machine has no place for: one that differs only in upper and lower
    /// case has the name. The user never saw them here, so their absence is no edit.
    #[serde(default)]
    pub(super) displaced: BTreeSet<String>,
    /// The files that were the only one of their folder and are gone, not removed in Tessera: the
    /// user may have lost them, so the other machines ask before they remove theirs.
    #[serde(default)]
    pub(super) unsure: BTreeSet<String>,
    /// The files and folders that were missing and came back, until the user closes the notice.
    #[serde(default)]
    pub(super) restored: BTreeSet<String>,
    /// The lost folders, by prefix, whose files did not all come back yet.
    #[serde(default)]
    pub(super) restoring: BTreeSet<String>,
    #[serde(skip)]
    pub(super) published: bool,
}

impl Base {
    /// Records `local`: each entry that differs from the recorded one is an edit of
    /// `machine`. Returns the edited entries with the edits they included before. A file that
    /// could not be read keeps its recorded text and edits. A key `config` pins is neither
    /// edited nor removed: it has no edits.
    pub(super) fn commit(
        &mut self,
        machine: &str,
        local: &LocalFiles,
        path: &Path,
        config: &AppConfig,
    ) -> Result<Edits, SyncError> {
        let generation = next_generation(self.seen.values().copied());
        let files = local.known(&self.files);
        let now = entries(&files, path)?;
        let before = if self.files.is_empty() {
            let mut defaults = shared_keys(path, &AppConfig::default())?;
            defaults.retain(|name, _| now.contains_key(name));
            defaults
        } else {
            entries(&self.files, path)?
        };
        let mut edited = Edits::new();
        for key in before
            .keys()
            .chain(now.keys().filter(|key| !before.contains_key(*key)))
        {
            if before.get(key) == now.get(key) || !is_followed(key, config) {
                continue;
            }
            if is_only_file_gone(key, &before, &now) {
                self.unsure.insert(key.clone());
            }
            let edits = self.edits.entry(key.clone()).or_default();
            edited.insert(key.clone(), edits.clone());
            edits.insert(machine.to_owned(), generation);
        }
        self.edits.retain(|key, _| is_followed(key, config));
        self.files = files;
        self.unsure.retain(|name| !self.files.contains_key(name));
        self.displaced
            .retain(|name| self.files.contains_key(name) && !local.holds(name));
        Ok(edited)
    }
}

/// Whether `key` was the only file of its folder and is gone. The same text under a new name is
/// a rename.
fn is_only_file_gone(
    key: &str,
    before: &BTreeMap<String, RawValue>,
    now: &BTreeMap<String, RawValue>,
) -> bool {
    let Some((folder, _)) = key.split_once('/').filter(|_| !now.contains_key(key)) else {
        return false;
    };
    let in_folder = |name: &&String| {
        name.split_once('/')
            .is_some_and(|(other, _)| other == folder)
    };
    before.keys().filter(in_folder).count() == 1
        && !now
            .iter()
            .any(|(name, text)| in_folder(&name) && before.get(key) == Some(text))
}
