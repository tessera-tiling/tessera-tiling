// SPDX-License-Identifier: GPL-3.0-or-later
//! The one way from a key or a file name of another computer to a file here. A name that this
//! system would look for outside the folder is refused right before the write or the removal.
use super::*;

/// Keep explicit JSON null distinct from an omitted field.
pub(super) fn present_value<'de, D: serde::Deserializer<'de>>(
    reader: D,
) -> Result<Option<serde_json::Value>, D::Error> {
    serde_json::Value::deserialize(reader).map(Some)
}

pub(super) enum RemoteValue<'a> {
    File(Option<&'a str>),
    Setting(Option<RawValue>),
}

impl ConflictRecord {
    pub(super) fn checked_remote(&self, link: &SyncLink) -> Result<RemoteValue<'_>, SyncError> {
        let unread = || {
            let name = conflict_name(&self.key, link.file_names());
            SyncError::Unread(link.state.conflicts_dir().join(name))
        };
        let value = self.remote.as_ref().ok_or_else(unread)?;
        if is_synced_file(&self.key) {
            return match value {
                serde_json::Value::Null => Ok(RemoteValue::File(None)),
                serde_json::Value::String(text) => Ok(RemoteValue::File(Some(text))),
                _ => Err(unread()),
            };
        }
        Option::<RawValue>::deserialize(value)
            .map(RemoteValue::Setting)
            .map_err(|_| unread())
    }
}

impl App {
    /// Applies the other machine's value of `key`.
    pub(super) fn take_remote(
        &mut self,
        key: &str,
        remote: RemoteValue<'_>,
        here: &LocalFiles,
    ) -> Result<(), SyncError> {
        match remote {
            RemoteValue::File(text) => {
                if let Some(path) = self.put_synced_file(key, text, here)? {
                    return Err(SyncError::NameTaken(path));
                }
            }
            RemoteValue::Setting(value) => {
                let path = self.store.path().to_path_buf();
                if self.take_outside_edit()? {
                    // The value in the file now was not listed when the user answered.
                    return Err(ConfigError::ChangedDuringSave { path }.into());
                }
                self.store
                    .import_shared(&BTreeMap::from([(key.to_owned(), value)]))?;
            }
        }
        self.reload_config()?;
        Ok(())
    }
}

/// The name of the file with the conflict of `key`: one that is too long gives its digest.
pub(super) fn conflict_name(key: &str, names: FileNames) -> String {
    let name = format!("{}.json", escape(key, names));
    let longest = match names {
        FileNames::Any => 255,
        // A path of Windows has 260 characters, with the state folder in it.
        FileNames::Windows => 150,
    };
    if name.len() > longest {
        return format!("{}.json", FileDigest::of(key.as_bytes()).sha256);
    }
    name
}

/// `key` as part of a file name, with the characters that Windows gives a meaning only there: a
/// conflict that is open on another system keeps its file.
fn escape(key: &str, names: FileNames) -> String {
    let escaped = |c: char| match c {
        '%' | '/' => true,
        c => names == FileNames::Windows && (c < ' ' || r#"<>:"\|?*"#.contains(c)),
    };
    let mut name = String::new();
    for c in key.chars() {
        if escaped(c) {
            name += &format!("%{:02X}", u32::from(c));
        } else {
            name.push(c);
        }
    }
    name
}

/// The file `name` right inside `dir`, or the refusal of a name that leads anywhere else.
pub(super) fn place(dir: &Path, name: &str, names: FileNames) -> Result<PathBuf, SyncError> {
    file_in(dir, name, names).ok_or_else(|| SyncError::NameRefused(name.into()))
}

/// Writes the file `name` of `dir`.
pub(super) fn write_in(
    dir: &Path,
    name: &str,
    names: FileNames,
    bytes: &[u8],
) -> Result<(), SyncError> {
    write_atomic(&place(dir, name, names)?, bytes)
}

/// Removes the file `name` of `dir`; an absent one is removed already.
pub(super) fn remove_in(dir: &Path, name: &str, names: FileNames) -> Result<(), SyncError> {
    let file = place(dir, name, names)?;
    match std::fs::remove_file(&file) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(file_error(&file)(error)),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use tessera_app_test_support::assert_eq;

    use super::*;
    use crate::platform::file_names;

    #[rstest::rstest]
    #[case::plain("window-margin-size", "window-margin-size", "window-margin-size")]
    #[case::file("layouts/a%b.js", "layouts%2Fa%25b.js", "layouts%2Fa%25b.js")]
    #[case::signs(
        "a\\b:c*d?e\"f<g>h|i\nj",
        "a\\b:c*d?e\"f<g>h|i\nj",
        "a%5Cb%3Ac%2Ad%3Fe%22f%3Cg%3Eh%7Ci%0Aj"
    )]
    fn a_key_is_one_file_name(#[case] key: &str, #[case] other: &str, #[case] windows: &str) {
        assert_eq!(escape(key, FileNames::Any), other);
        assert_eq!(escape(key, FileNames::Windows), windows);
    }

    /// Every system can hold the names of Windows.
    #[rstest::rstest]
    #[case::here(file_names())]
    #[case::windows(FileNames::Windows)]
    fn the_conflict_of_any_key_is_one_file_of_its_folder(#[case] system: FileNames) {
        let long = format!("select-{}-layout", "?".repeat(300));
        let dir = tempfile::tempdir().unwrap();
        let keys = [
            r"select-x\..\..\victim-layout",
            "select-x/../../victim-layout",
            "select-a?b-layout",
            "select-a:b-layout",
            "select-a\tb-layout",
            "..",
            &long,
        ];
        for (at, key) in keys.iter().enumerate() {
            let name = conflict_name(key, system);
            remove_in(dir.path(), &name, system).unwrap();
            write_in(dir.path(), &name, system, b"{}").unwrap();
            let names = std::fs::read_dir(dir.path()).unwrap();
            let names: Vec<_> = names.map(|entry| entry.unwrap().file_name()).collect();
            assert_eq!(names.len(), at + 1, "{key}");
            assert!(names.contains(&name.into()), "{key}");
        }
    }

    #[test]
    fn a_conflict_name_is_as_long_as_the_system_allows() {
        let is_digest = |key: &str, names| !conflict_name(key, names).starts_with(key);
        for (names, longest) in [(FileNames::Any, 255), (FileNames::Windows, 150)] {
            let key = "a".repeat(longest - ".json".len());
            assert!(!is_digest(&key, names), "{names:?}");
            assert!(is_digest(&format!("{key}a"), names), "{names:?}");
        }
    }

    #[test]
    fn a_name_of_another_folder_is_neither_written_nor_removed() {
        let system = file_names();
        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join("scripts");
        std::fs::create_dir(&dir).unwrap();
        let outside = root.path().join("mine.js");
        std::fs::write(&outside, "mine").unwrap();
        for name in [
            "../mine.js",
            "..",
            "",
            "sub/mine.js",
            outside.to_str().unwrap(),
        ] {
            let refused = |result| matches!(result, Err(SyncError::NameRefused(_)));
            assert!(refused(write_in(&dir, name, system, b"theirs")), "{name}");
            assert!(refused(remove_in(&dir, name, system)), "{name}");
        }
        assert_eq!(std::fs::read_to_string(&outside).unwrap(), "mine");
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0);

        write_in(&dir, "mine.js", system, b"theirs").unwrap();
        assert_eq!(std::fs::read(dir.join("mine.js")).unwrap(), b"theirs");
        remove_in(&dir, "mine.js", system).unwrap();
        remove_in(&dir, "mine.js", system).unwrap();
        assert!(!dir.join("mine.js").exists());
    }
}
