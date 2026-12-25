// SPDX-License-Identifier: GPL-3.0-or-later
//! The synced files of this computer. A file that could not be read is not a file that the
//! user removed: [`LocalFiles`] keeps the two apart, and gives its texts only together with
//! the recorded ones. A file or a folder that is gone as a whole was lost, not removed, and
//! comes back from the record.
use super::*;
use crate::platform::{directory_identity, is_listed, open_regular_file};
use tessera_config::{Bindings, CommandBinding, PRESETS_KEY, PROFILES_KEY};

/// The synced files of this computer, as one read found them.
#[derive(Debug, Default)]
pub(super) struct LocalFiles {
    texts: Files,
    /// Where each file or folder (`layouts/`) is that is there and could not be read.
    unread: BTreeMap<String, PathBuf>,
    /// The folders that were lost with files in them, by prefix.
    missing: Vec<(&'static str, PathBuf)>,
    /// Where each file would be whose name another file has.
    displaced: BTreeMap<String, PathBuf>,
    /// Where the first file is that this computer does not sync because of its name.
    refused: Option<PathBuf>,
    /// The identity of each folder that is there, by prefix.
    folders: BTreeMap<String, String>,
}

impl LocalFiles {
    /// Where the unread file `name`, or its unread folder, is.
    pub(super) fn unread(&self, name: &str) -> Option<&Path> {
        self.unread
            .iter()
            .find(|(unread, _)| {
                name == *unread || (unread.ends_with('/') && name.starts_with(*unread))
            })
            .map(|(_, path)| path.as_path())
    }

    /// Why this machine cannot show or replace the file `name`.
    pub(super) fn refusal(&self, name: &str) -> Option<SyncError> {
        let displaced = self.displaced.get(name).cloned().map(SyncError::NameTaken);
        displaced.or_else(|| Some(SyncError::Unread(self.unread(name)?.to_path_buf())))
    }

    /// Why the first file that is not synced here is not.
    pub(super) fn first_refusal(&self) -> Option<SyncError> {
        let mut names = self.unread.keys().chain(self.displaced.keys());
        names
            .find_map(|name| self.refusal(name))
            .or_else(|| self.refused.clone().map(SyncError::NameRefused))
    }

    /// The text of the file `name`, when it is here.
    pub(super) fn text(&self, name: &str) -> Option<&str> {
        self.texts.get(name).map(String::as_str)
    }

    /// Whether another folder is in the place of the one in `recorded`.
    pub(super) fn is_replaced(&self, prefix: &str, recorded: &Base) -> bool {
        let (now, before) = (self.folders.get(prefix), recorded.folders.get(prefix));
        now.zip(before).is_some_and(|(now, before)| now != before)
    }

    /// The identity of each folder that lost nothing.
    pub(super) fn whole_folders(&self) -> impl Iterator<Item = (&String, &String)> {
        let lost = |folder: &str| self.missing.iter().any(|(prefix, _)| *prefix == folder);
        self.folders.iter().filter(move |(prefix, _)| !lost(prefix))
    }

    /// Whether the file `name` is here with its text.
    pub(super) fn holds(&self, name: &str) -> bool {
        self.texts.contains_key(name)
    }

    /// The text of each file: the recorded one for a file that could not be read.
    pub(super) fn known(&self, recorded: &Files) -> Files {
        let mut files = self.texts.clone();
        for (name, text) in recorded {
            let missing = self
                .missing
                .iter()
                .any(|(prefix, _)| name.starts_with(prefix));
            if (missing && !self.holds(name))
                || self.unread(name).is_some()
                || self.displaced.contains_key(name)
            {
                files.insert(name.clone(), text.clone());
            }
        }
        files
    }
}

impl App {
    /// Each folder whose files are synced: its prefix in a snapshot, and where it is on
    /// this machine when it has one.
    fn synced_folders(&self) -> [(&'static str, Option<PathBuf>); 2] {
        [
            (LAYOUTS, self.custom_layouts_directory()),
            (SESSIONS, self.sessions_dir().ok().map(Path::to_path_buf)),
        ]
    }

    /// The folder of the synced file `name` on this machine, when it has one and can hold the name,
    /// and the name in it.
    fn synced_place<'a>(&self, name: &'a str) -> Option<(PathBuf, &'a str)> {
        self.sync
            .link
            .as_ref()
            .filter(|link| link.has_place(name))?;
        self.synced_folders()
            .into_iter()
            .find_map(|(prefix, dir)| Some((dir?, name.strip_prefix(prefix)?)))
    }

    /// Where the synced file `name` is on this machine, when it has a place.
    pub(super) fn synced_path(&self, name: &str) -> Option<PathBuf> {
        let (dir, name) = self.synced_place(name)?;
        file_in(&dir, name, self.sync.file_names())
    }

    /// Writes the synced file `name`, or removes it without a `text`. A machine without
    /// its folder keeps neither. A file whose name differs only in upper and lower case is
    /// another one and stays: then nothing is written, and the path is returned.
    pub(super) fn put_synced_file(
        &self,
        name: &str,
        text: Option<&str>,
        here: &LocalFiles,
    ) -> Result<Option<PathBuf>, SyncError> {
        let expected = here.text(name);
        let Some((dir, name)) = self.synced_place(name) else {
            return Ok(None);
        };
        let names = self.sync.file_names();
        let file = place(&dir, name, names)?;
        if is_there(&file) && !is_listed(&file).map_err(file_error(&file))? {
            return Ok(text.map(|_| file));
        }
        match text {
            Some(text) => finish_write(stage_write(&file, text.as_bytes())?, &file, expected)?,
            None => {
                unchanged(&file, expected)?;
                remove_in(&dir, name, names)?;
            }
        }
        Ok(None)
    }

    /// Whether the synced file `name` still is what `here` read: nobody saved it since then.
    pub(super) fn is_as_read(&self, name: &str, here: &LocalFiles) -> bool {
        let Some(file) = self.synced_path(name) else {
            return true;
        };
        match here.text(name) {
            Some(text) => read_text(&file, FILE_CAP).is_ok_and(|now| now == text),
            None => !is_there(&file) || is_listed(&file).is_ok_and(|listed| !listed),
        }
    }

    /// Writes the synced file `name` and records it in `base`, also when it has no place here.
    pub(super) fn keep_file(
        &self,
        base: &mut Base,
        name: String,
        text: String,
        here: &LocalFiles,
    ) -> Result<(), SyncError> {
        if self.put_synced_file(&name, Some(&text), here)?.is_some() {
            base.displaced.insert(name.clone());
        } else {
            base.displaced.remove(&name);
        }
        if base.files.get(&name) != Some(&text) {
            base.remember_text(&name);
        }
        base.files.insert(name, text);
        Ok(())
    }

    /// Read the same classified document for dock overrides and for publication.
    pub(super) fn shared_settings(
        &self,
        config: &AppConfig,
    ) -> Result<BTreeMap<String, RawValue>, ConfigError> {
        shared_keys(self.store.path(), config)
    }

    /// The Shared keys of the configuration file, as this machine writes them.
    pub(super) fn shared_text(&self, base: &Base) -> Result<String, SyncError> {
        let mut keys = self.shared_settings(self.store.saved())?;
        for (name, (local, shared)) in &base.monitor_settings {
            if keys.get(name) == local.as_ref() && is_synced_here(name, self.store.saved()) {
                match shared {
                    Some(value) => keys.insert(name.clone(), value.clone()),
                    None => keys.remove(name),
                };
            }
        }
        Ok(encode_shared(&keys)?)
    }

    /// The Shared keys and synced files of this machine, as snapshot files. `base` is what it
    /// recorded: the settings of a lost or broken file are the recorded ones until they come back, and a
    /// folder that holds none of its files, of two or more, was lost, also when only one of them
    /// has a place here. So was one that another folder without some of its files replaced. It
    /// stays lost until all of them are back.
    pub(super) fn local_sync_files(&self, base: &Base) -> Result<LocalFiles, SyncError> {
        let recorded = base
            .files
            .get(SHARED_FILE)
            .filter(|_| base.lost || self.store.fault.is_some());
        let shared = recorded.map_or_else(|| self.shared_text(base), |text| Ok(text.clone()))?;
        let mut files = LocalFiles {
            texts: BTreeMap::from([(SHARED_FILE.to_owned(), shared)]),
            ..LocalFiles::default()
        };
        let system = self.sync.file_names();
        for (prefix, dir) in self.synced_folders() {
            let recorded = || base.files.keys().filter(|name| name.starts_with(prefix));
            let Some(dir) = dir else {
                files.unread.insert(prefix.to_owned(), prefix.into());
                continue;
            };
            let listed = std::fs::read_dir(&dir).and_then(Iterator::collect::<Result<Vec<_>, _>>);
            let entries = match listed {
                Ok(entries) => entries,
                Err(error) if is_gone(&dir, &error) => {
                    if base.restoring.contains(prefix) || recorded().next().is_some() {
                        files.missing.push((prefix, dir));
                    }
                    continue;
                }
                Err(_) => {
                    files.unread.insert(prefix.to_owned(), dir);
                    continue;
                }
            };
            if let Some(identity) = directory_identity(&dir) {
                files.folders.insert(prefix.to_owned(), identity);
            }
            for entry in entries {
                let name = format!("{prefix}{}", entry.file_name().to_string_lossy());
                let Some(cap) = cap_of(&name) else { continue };
                if !self
                    .sync
                    .link
                    .as_ref()
                    .is_some_and(|link| link.has_place(&name))
                {
                    files.refused.get_or_insert_with(|| entry.path());
                    continue;
                }
                match read_text(&entry.path(), cap) {
                    Ok(text) => drop(files.texts.insert(name, text)),
                    // Removed since the folder was listed.
                    Err(error) if is_gone(&entry.path(), &error) => {}
                    Err(_) => drop(files.unread.insert(name, entry.path())),
                }
            }
            // A file whose name got other letter case is still there under the recorded name,
            // unless the new name is synced too: then it was renamed.
            let listed: Vec<String> = files.texts.keys().map(|name| name.to_lowercase()).collect();
            for name in recorded() {
                let Some(path) = file_in(&dir, &name[prefix.len()..], system) else {
                    continue;
                };
                if !base.displaced.contains(name)
                    && !listed.contains(&name.to_lowercase())
                    && files.unread(name).is_none()
                    && let Some(cap) = cap_of(name)
                    && let Ok(text) = read_text(&path, cap)
                {
                    files.texts.insert(name.clone(), text);
                }
            }
            let placed: Vec<_> = recorded()
                .filter(|name| !base.displaced.contains(*name))
                .filter_map(|name| file_in(&dir, &name[prefix.len()..], system))
                .collect();
            if base.restoring.contains(prefix)
                || files.is_replaced(prefix, base) && !placed.iter().all(|path| is_there(path))
                || recorded().count() > 1
                    && !placed.is_empty()
                    && !placed.iter().any(|path| is_there(path))
            {
                files.missing.push((prefix, dir));
            }
        }
        for name in &base.displaced {
            let Some(path) = self.synced_path(name) else {
                continue;
            };
            // Another file took the name with its own text: the user never saw this one.
            if files.holds(name) && files.texts.get(name) != base.files.get(name) {
                files.texts.remove(name);
                files.unread.insert(name.clone(), path.clone());
            }
            if !files.holds(name) {
                files.displaced.insert(name.clone(), path);
            }
        }
        Ok(files)
    }

    /// Records the files that the user removed or renamed in Tessera, so that a folder without
    /// them is not a lost one.
    pub(in crate::wiring) fn record_removed_files(&self) {
        let Some(link) = &self.sync.link else { return };
        if let Err(error) = self.save_removed_files(link) {
            tracing::warn!(%error, "a removed file was not recorded for sync");
        }
    }

    fn save_removed_files(&self, link: &SyncLink) -> Result<(), SyncError> {
        // The record is on this computer: a shared folder that cannot be read does not hold it back.
        let mut base = link.base().or_else(|_| link.recorded())?.base;
        // The next poll records them under the new id.
        if base.files.is_empty() || link.shares_its_id(&base).unwrap_or(false) {
            return Ok(());
        }
        let local = self.local_sync_files(&base)?;
        let unsure = base.unsure.clone();
        base.commit(&link.machine, &local, self.store.path(), self.store.saved())?;
        // Tessera itself removed this session.
        base.unsure
            .retain(|name| unsure.contains(name) || !name.starts_with(SESSIONS));
        link.save_base(&base)
    }

    /// Brings back from the record what was lost as a whole: the settings of a configuration
    /// file that was missing, and the files of a synced folder. A setting changed since then
    /// stays. A file whose name is free again gets its place. The record keeps what came back,
    /// for the notice.
    pub(super) fn restore_lost(&mut self) -> Result<(), SyncError> {
        let link = self.sync.link.as_ref().ok_or(SyncError::Off)?;
        let mut base = link.recorded()?.base;
        let mut restored = BTreeSet::new();
        let local = self.local_sync_files(&base)?;
        let missing = &local.missing;
        if !missing.is_empty() {
            // Recorded first: a restore that stops halfway leaves a folder with some of its files,
            // which looks as if the user removed the others.
            base.restoring
                .extend(missing.iter().map(|(prefix, _)| (*prefix).to_owned()));
            link.save_base(&base)?;
        }
        let before = base.displaced.clone();
        for (name, text) in base.files.clone() {
            let lost = missing.iter().find(|(prefix, _)| name.starts_with(prefix));
            if let Some((_, dir)) = lost {
                if local.holds(&name)
                    || local.unread(&name).is_some()
                    || !self.is_as_read(&name, &local)
                {
                    continue;
                }
                self.keep_file(&mut base, name, text, &local)?;
                restored.insert(dir.display().to_string());
            } else if before.contains(&name)
                && let Some(path) = self.synced_path(&name).filter(|path| !is_there(path))
            {
                self.keep_file(&mut base, name, text, &local)?;
                restored.insert(path.display().to_string());
            }
        }
        if base.displaced != before || !missing.is_empty() {
            base.restoring
                .retain(|folder| !missing.iter().any(|(prefix, _)| prefix == folder));
            self.sync
                .link
                .as_ref()
                .ok_or(SyncError::Off)?
                .save_base(&base)?;
        }
        if base.lost {
            self.flush_scheduled_save(true);
            let path = self.store.path().to_path_buf();
            let defaults = shared_keys(&path, &AppConfig::default())?;
            // A shortcut or modifier group that the user chose since the loss wrote all the others
            // into the file, with their built-in keys. Those are no choice.
            let mut with_shortcuts = AppConfig::default();
            with_shortcuts.set_bindings(&Bindings::default())?;
            let with_shortcuts = shared_keys(&path, &with_shortcuts)?;
            let now = shared_keys(&path, self.store.saved())?;
            let mut known = base
                .files
                .get(SHARED_FILE)
                .map_or_else(|| Ok(BTreeMap::new()), |text| decode_shared(text, &path))?;
            let mut back: BTreeMap<_, _> = known
                .iter()
                .filter_map(|(key, value)| {
                    let now = now.get(key);
                    let built_in = now == defaults.get(key) || now == with_shortcuts.get(key);
                    let value = if built_in {
                        value.clone()
                    } else {
                        with_recorded(key, now?, value)?
                    };
                    (now != Some(&value)).then(|| (key.clone(), Some(value)))
                })
                .collect();
            let left_out = leave_out_taken_keys(&mut back, &now, &known)?;
            if !back.is_empty() {
                self.store.import_shared(&back)?;
            }
            if !self.store.file_is_missing() {
                restored.insert(path.display().to_string());
            }
            // A key without a record was pinned in the lost file: its built-in value is no edit.
            for (key, value) in defaults {
                known.entry(key).or_insert(value);
            }
            base.files
                .insert(SHARED_FILE.to_owned(), encode_shared(&known)?);
            base.lost = false;
            let link = self.sync.link.as_ref().ok_or(SyncError::Off)?;
            link.save_base(&base)?;
            if !left_out.is_empty() {
                let names = left_out
                    .iter()
                    .map(|id| tessera_ui::preferences::command_label(id, &self.localizer));
                let names = names.collect::<Vec<_>>().join(", ");
                let notice = self
                    .localizer
                    .text_with_pairs("ui-shortcut-default-again", &[("names", names)]);
                self.push_feedback(notice);
            }
        }
        // A first start writes the file too, but then nothing was synced before.
        if self.store.take_brought_back() && base.files.contains_key(SHARED_FILE) {
            restored.insert(self.store.path().display().to_string());
        }
        if !restored.is_empty() {
            base.restored.extend(restored);
            let link = self.sync.link.as_ref().ok_or(SyncError::Off)?;
            link.save_base(&base)?;
            self.reload_config()?;
        }
        Ok(())
    }
}

/// Leaves out of `back` each shortcut whose keys another one has by now, so no two get the same
/// keys. It keeps its built-in ones, which can be the keys of a third one that comes back: that one
/// stays out too. Two shortcuts that shared their keys in the record come back as they were.
/// Answers the shortcuts it left out.
fn leave_out_taken_keys(
    back: &mut BTreeMap<String, Option<RawValue>>,
    now: &BTreeMap<String, RawValue>,
    recorded: &BTreeMap<String, RawValue>,
) -> Result<Vec<String>, ConfigError> {
    let bindings = |extra: BTreeMap<String, RawValue>| {
        AppConfig {
            extra,
            ..AppConfig::default()
        }
        .bindings()
    };
    let same_keys = |bindings: &Bindings, one: &str, other: &str| {
        let [one, other] = [one, other].map(|command| match bindings.commands.get(command) {
            Some(CommandBinding::Key(keys)) => bindings.resolved_chord(keys),
            _ => None,
        });
        one.is_some() && one == other
    };
    let recorded = bindings(recorded.clone())?;
    let mut left_out = Vec::new();
    loop {
        let mut after = now.clone();
        after.extend(
            back.iter()
                .filter_map(|(key, value)| Some((key.clone(), value.clone()?))),
        );
        let after = bindings(after)?;
        let taken = back.keys().find(|key| {
            after.commands.keys().any(|other| {
                !back.contains_key(other)
                    && same_keys(&after, key, other)
                    && !same_keys(&recorded, key, other)
            })
        });
        let Some(key) = taken.cloned() else {
            return Ok(left_out);
        };
        back.remove(&key);
        left_out.push(key);
    }
}

/// The entries of `now` and the recorded ones that it lacks, for a setting that is a collection:
/// nobody removed those. Any other map or list, such as the keys of a shortcut, is one value that
/// the user chose as a whole.
fn with_recorded(key: &str, now: &RawValue, recorded: &RawValue) -> Option<RawValue> {
    match (key, now, recorded) {
        (PRESETS_KEY, RawValue::Mapping(now), RawValue::Mapping(recorded)) => {
            let mut all = recorded.clone();
            all.extend(now.clone());
            Some(RawValue::Mapping(all))
        }
        ("floating" | PROFILES_KEY, RawValue::Sequence(now), RawValue::Sequence(recorded)) => {
            let is_here = |old: &RawValue| {
                now.iter().any(|new| {
                    new == old || entry_name(new).is_some() && entry_name(new) == entry_name(old)
                })
            };
            let older = recorded.iter().filter(|old| !is_here(old));
            Some(RawValue::Sequence(
                now.iter().chain(older).cloned().collect(),
            ))
        }
        _ => None,
    }
}

/// The name of a profile; a floating rule has none.
fn entry_name(entry: &RawValue) -> Option<&RawValue> {
    match entry {
        RawValue::Mapping(fields) => fields.get("name"),
        _ => None,
    }
}

/// Whether something is at `path`. A link to a disk that is not there is there.
fn is_there(path: &Path) -> bool {
    let found = path.symlink_metadata();
    !found.is_err_and(|error| error.kind() == std::io::ErrorKind::NotFound)
}

/// Whether `error` says that nothing is at `path`.
pub(super) fn is_gone(path: &Path, error: &std::io::Error) -> bool {
    error.kind() == std::io::ErrorKind::NotFound && !is_there(path)
}

/// The text of `file`; one over `cap` bytes or that is not UTF-8 is an error.
fn read_text(file: &Path, cap: u64) -> std::io::Result<String> {
    use std::io::Read;
    let mut text = String::new();
    // A link in the user's own folder is followed; a pipe has no end.
    let read = open_regular_file(&file.canonicalize()?)?
        .take(cap + 1)
        .read_to_string(&mut text)?;
    if read as u64 > cap {
        return Err(std::io::ErrorKind::FileTooLarge.into());
    }
    Ok(text)
}

fn finish_write(
    temp: tempfile::NamedTempFile,
    file: &Path,
    expected: Option<&str>,
) -> Result<(), SyncError> {
    let check = || unchanged(file, expected);
    tessera_config::replace_checked(temp, file, &check, |error| file_error(file)(error))
}

/// Refuses when `file` no longer holds the `expected` text, or is there and none was expected.
fn unchanged(file: &Path, expected: Option<&str>) -> Result<(), SyncError> {
    let same = match expected {
        Some(text) => read_text(file, FILE_CAP).is_ok_and(|now| now == text),
        None => !is_there(file),
    };
    if same {
        return Ok(());
    }
    Err(ConfigError::ChangedDuringSave {
        path: file.to_owned(),
    }
    .into())
}

#[cfg(test)]
mod tests {
    use tessera_app_test_support::assert_eq;

    use super::*;

    #[test]
    fn a_save_after_the_temporary_file_is_written_keeps_the_new_bytes() {
        use std::io::Write;
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("grid.js");
        std::fs::write(&file, "listed").unwrap();
        let listed = std::fs::read_to_string(&file).unwrap();
        let mut temp = tempfile::NamedTempFile::new_in(dir.path()).unwrap();
        temp.write_all(b"remote").unwrap();
        temp.as_file().sync_all().unwrap();
        std::fs::write(&file, "edited").unwrap();
        let result = finish_write(temp, &file, Some(&listed));
        assert!(
            matches!(result, Err(SyncError::Config(ConfigError::ChangedDuringSave { ref path })) if path == &file),
            "{result:?}"
        );
        assert_eq!(std::fs::read(&file).unwrap(), b"edited");
        assert!(unchanged(&file, Some(&listed)).is_err());
        assert!(unchanged(&file, None).is_err());
        assert!(unchanged(&file, Some("edited")).is_ok());
    }

    #[test]
    fn recorded_entries_stay_beside_the_ones_added_since_the_loss() {
        let list = |entries: &[&str]| {
            RawValue::Sequence(
                entries
                    .iter()
                    .map(|e| RawValue::String((*e).into()))
                    .collect(),
            )
        };
        let map = |entries: &[(&str, &str)]| {
            let entries = entries.iter();
            let entries = entries.map(|(k, v)| ((*k).to_owned(), RawValue::String((*v).into())));
            RawValue::Mapping(entries.collect())
        };
        assert_eq!(
            with_recorded("floating", &list(&["new", "both"]), &list(&["old", "both"])),
            Some(list(&["new", "both", "old"]))
        );
        assert_eq!(
            with_recorded(
                PRESETS_KEY,
                &map(&[("new", "1"), ("both", "now")]),
                &map(&[("old", "2"), ("both", "then")])
            ),
            Some(map(&[("new", "1"), ("old", "2"), ("both", "now")]))
        );
        let evening = |gap| map(&[("name", "evening"), ("gap", gap)]);
        let work = map(&[("name", "work")]);
        assert_eq!(
            with_recorded(
                PROFILES_KEY,
                &RawValue::Sequence(vec![evening("22")]),
                &RawValue::Sequence(vec![evening("15"), work.clone()])
            ),
            Some(RawValue::Sequence(vec![evening("22"), work]))
        );
        for one_value in ["mod1", "mod3", "layouts"] {
            assert_eq!(with_recorded(one_value, &list(&["a"]), &list(&["b"])), None);
        }
        let shortcut = map(&[("mod", "mod1"), ("key", "y")]);
        assert_eq!(
            with_recorded("focus-ccw", &map(&[("key", "u")]), &shortcut),
            None
        );
    }
}
