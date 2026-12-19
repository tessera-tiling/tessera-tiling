// SPDX-License-Identifier: GPL-3.0-or-later
//! Layout data stored in the configuration: the per-workspace layout
//! extension and the user's custom layout files, whose script paths are
//! discovered here safely.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

pub mod presets;
pub(crate) mod workspace_layouts;

/// Lists regular `.js` files directly inside `directory`, in stable filename order.
///
/// This only discovers paths; it never reads or executes script contents. Symlinks
/// and subdirectories are excluded. I/O errors are returned unchanged to callers.
pub fn discover_custom_layouts(directory: &Path) -> io::Result<Vec<PathBuf>> {
    let mut paths = fs::read_dir(directory)?
        .map(|entry| {
            let entry = entry?;
            let file_type = entry.file_type()?;
            let path = entry.path();
            Ok((path, file_type.is_file()))
        })
        .collect::<io::Result<Vec<_>>>()?
        .into_iter()
        .filter_map(|(path, is_file)| {
            (is_file && path.extension().is_some_and(|extension| extension == "js")).then_some(path)
        })
        .collect::<Vec<_>>();
    paths.sort();
    Ok(paths)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::File;

    #[test]
    fn discovers_only_top_level_regular_js_files_in_stable_order() {
        let directory = tempfile::tempdir().unwrap();
        for name in ["zeta.js", "alpha.js", "ignored.JS", "notes.txt"] {
            File::create(directory.path().join(name)).unwrap();
        }
        fs::create_dir(directory.path().join("nested.js")).unwrap();
        let large_file = directory.path().join("large.js");
        let file = File::create(&large_file).unwrap();
        file.set_len(64 * 1024 * 1024).unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(&large_file, directory.path().join("linked.js")).unwrap();

        assert_eq!(
            discover_custom_layouts(directory.path()).unwrap(),
            vec![
                directory.path().join("alpha.js"),
                directory.path().join("large.js"),
                directory.path().join("zeta.js")
            ]
        );
    }

    #[test]
    fn preserves_directory_read_error() {
        let directory = tempfile::tempdir().unwrap();
        let error = discover_custom_layouts(&directory.path().join("missing")).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::NotFound);
    }
}
