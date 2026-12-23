// SPDX-License-Identifier: GPL-3.0-or-later
//! The one way from a key or a file name of another computer to a file here. A name that this
//! system would look for outside the folder is refused right before the write or the removal.
use super::*;

/// The name of the file with the conflict of `key`.
pub(super) fn conflict_name(key: &str) -> String {
    format!("{}.json", escape(key, cfg!(windows)))
}

/// `key` as part of a file name, with the characters that Windows gives a meaning only there: a
/// conflict that is open on another system keeps its file.
fn escape(key: &str, windows: bool) -> String {
    let escaped = |c: char| match c {
        '%' | '/' => true,
        c => windows && (c < ' ' || r#"<>:"\|?*"#.contains(c)),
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
pub(super) fn place(dir: &Path, name: &str) -> Result<PathBuf, SyncError> {
    file_in(dir, name).ok_or_else(|| SyncError::NameRefused(name.into()))
}

/// Writes the file `name` of `dir`.
pub(super) fn write_in(dir: &Path, name: &str, bytes: &[u8]) -> Result<(), SyncError> {
    write_atomic(&place(dir, name)?, bytes)
}

/// Removes the file `name` of `dir`; an absent one is removed already.
pub(super) fn remove_in(dir: &Path, name: &str) -> Result<(), SyncError> {
    let file = place(dir, name)?;
    match std::fs::remove_file(&file) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(file_error(&file)(error)),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use tessera_app_test_support::assert_eq;

    use super::*;

    #[rstest::rstest]
    #[case::plain("window-margin-size", "window-margin-size", "window-margin-size")]
    #[case::file("layouts/a%b.js", "layouts%2Fa%25b.js", "layouts%2Fa%25b.js")]
    #[case::signs(
        "a\\b:c*d?e\"f<g>h|i\nj",
        "a\\b:c*d?e\"f<g>h|i\nj",
        "a%5Cb%3Ac%2Ad%3Fe%22f%3Cg%3Eh%7Ci%0Aj"
    )]
    fn a_key_is_one_file_name(#[case] key: &str, #[case] other: &str, #[case] windows: &str) {
        assert_eq!(escape(key, false), other);
        assert_eq!(escape(key, true), windows);
    }

    #[test]
    fn a_name_of_another_folder_is_neither_written_nor_removed() {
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
            assert!(refused(write_in(&dir, name, b"theirs")), "{name}");
            assert!(refused(remove_in(&dir, name)), "{name}");
        }
        assert_eq!(std::fs::read_to_string(&outside).unwrap(), "mine");
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0);

        write_in(&dir, "mine.js", b"theirs").unwrap();
        assert_eq!(std::fs::read(dir.join("mine.js")).unwrap(), b"theirs");
        remove_in(&dir, "mine.js").unwrap();
        remove_in(&dir, "mine.js").unwrap();
        assert!(!dir.join("mine.js").exists());
    }
}
