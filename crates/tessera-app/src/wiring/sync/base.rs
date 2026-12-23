// SPDX-License-Identifier: GPL-3.0-or-later
//! What this machine recorded at its last export or import, and the edits made since.
use super::*;

/// How many texts before the recorded one are remembered of each file.
const OLDER_TEXTS: usize = 16;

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
    /// Restored local value and the shared value it covers, including absent keys.
    #[serde(default)]
    pub(super) monitor_settings: BTreeMap<String, (Option<RawValue>, Option<RawValue>)>,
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
    /// The files that are gone or have an older text again in a way that does not look like the
    /// work of the user: the other machines ask before they take that over.
    #[serde(default)]
    pub(super) unsure: BTreeSet<String>,
    /// The digests of the last texts that each file had before the recorded one.
    #[serde(default)]
    pub(super) older: BTreeMap<String, Vec<String>>,
    /// What tells each synced folder, by prefix, from another one in its place.
    #[serde(default)]
    pub(super) folders: BTreeMap<String, String>,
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
        self.monitor_settings
            .retain(|key, (_, shared)| now.get(key) == shared.as_ref());
        let before = if self.files.is_empty() {
            let mut defaults = shared_keys(path, &AppConfig::default())?;
            defaults.retain(|name, _| now.contains_key(name));
            defaults
        } else {
            entries(&self.files, path)?
        };
        let unsure = self.not_by_the_user(&files, local);
        let mut edited = Edits::new();
        for key in before
            .keys()
            .chain(now.keys().filter(|key| !before.contains_key(*key)))
        {
            if before.get(key) == now.get(key) || !is_followed(key, config) {
                continue;
            }
            if files.contains_key(key) {
                self.remember_text(key);
            }
            let edits = self.edits.entry(key.clone()).or_default();
            edited.insert(key.clone(), edits.clone());
            edits.insert(machine.to_owned(), generation);
        }
        self.edits.retain(|key, _| is_followed(key, config));
        self.unsure
            .retain(|name| self.files.get(name) == files.get(name));
        self.unsure.extend(unsure);
        self.files = files;
        self.older
            .retain(|name, _| self.files.contains_key(name) || self.unsure.contains(name));
        for (prefix, identity) in local.whole_folders() {
            self.folders.insert(prefix.clone(), identity.clone());
        }
        self.displaced
            .retain(|name| self.files.contains_key(name) && !local.holds(name));
        Ok(edited)
    }

    /// Remembers the recorded text of the file `name`, which gets another one.
    pub(super) fn remember_text(&mut self, name: &str) {
        let Some(text) = self.files.get(name).filter(|_| is_synced_file(name)) else {
            return;
        };
        let digest = FileDigest::of(text.as_bytes()).sha256;
        let older = self.older.entry(name.to_owned()).or_default();
        older.retain(|text| *text != digest);
        older.push(digest);
        if older.len() > OLDER_TEXTS {
            older.remove(0);
        }
    }

    /// The files of `now` whose change does not look like the work of the user on one file: the
    /// only file of a folder is gone, two or more files are gone or have an older text again, or
    /// one has it in a folder that was put in the place of the recorded one. The same text under
    /// another name is a rename.
    fn not_by_the_user(&self, now: &Files, local: &LocalFiles) -> BTreeSet<String> {
        let mut unsure = BTreeSet::new();
        for folder in [LAYOUTS, SESSIONS] {
            let [before, now] = [&self.files, now].map(|files| -> BTreeMap<_, _> {
                let files = files.iter();
                files.filter(|(name, _)| name.starts_with(folder)).collect()
            });
            let is_gone = |(name, text): &(&&String, &&String)| {
                !now.contains_key(**name) && !now.values().any(|other| other == *text)
            };
            let is_older = |(name, text): &(&&String, &&String)| {
                let digest = || FileDigest::of(text.as_bytes()).sha256;
                before.get(**name) != Some(*text)
                    && self
                        .older
                        .get(**name)
                        .is_some_and(|older| older.contains(&digest()))
            };
            let name = |(name, _): (&&String, &&String)| (*name).clone();
            let gone: Vec<_> = before.iter().filter(is_gone).map(name).collect();
            let older: Vec<_> = now.iter().filter(is_older).map(name).collect();
            if gone.len() + older.len() > 1
                || before.len() == 1 && !gone.is_empty()
                || local.is_replaced(folder, self)
            {
                unsure.extend(gone);
                unsure.extend(older);
            } else {
                // It was gone in such a way before.
                unsure.extend(older.into_iter().filter(|name| self.unsure.contains(name)));
            }
        }
        unsure
    }
}
