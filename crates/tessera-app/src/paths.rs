// SPDX-License-Identifier: GPL-3.0-or-later
//! Where Tessera reads its configuration and its shipped data files.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// `path` for a log line: the home directory collapsed to `~`, so the user name and
/// the layout of the home directory stay out of the log file.
pub fn path_for_log(path: &Path) -> String {
    path_for_log_from(
        path,
        crate::platform::dirs().ok().map(|dirs| dirs.home.as_path()),
    )
}

fn path_for_log_from(path: &Path, home: Option<&Path>) -> String {
    tessera_ui::plugin::redact_home(path, home)
}

/// Environment variable that points at the data directory a package installed.
///
/// It names the directory that holds the shipped desktop entries, the systemd
/// unit and the manual page. It exists so `tessera service install` can find the
/// files the distribution installed even when the executable lives in a prefix
/// this build did not anticipate.
pub const BUNDLED_DATA_DIR_ENV: &str = "TESSERA_BUNDLED_DATA_DIR";

/// Directory holding the desktop entries and templates Tessera ships.
///
/// Resolution order: [`BUNDLED_DATA_DIR_ENV`] when it is set and not empty, then
/// `<prefix>/share/tessera` next to the running executable when a package
/// installed it, then `crates/tessera-app/data` of the build tree. The last
/// fallback is what keeps a `cargo run` or `cargo test` build reading the files
/// in the repository instead of a system directory that may not exist.
pub fn bundled_data_dir() -> PathBuf {
    bundled_data_dir_from(
        crate::platform::bundled_data_dir_override(),
        std::env::current_exe().ok().as_deref(),
    )
}

/// Resolves the data directory from explicit inputs, so the order is testable.
pub fn bundled_data_dir_from(override_dir: Option<OsString>, executable: Option<&Path>) -> PathBuf {
    if let Some(dir) = override_dir.filter(|dir| !dir.is_empty()) {
        return PathBuf::from(dir);
    }

    if let Some(dir) = executable.and_then(installed_data_dir) {
        return dir;
    }

    Path::new(env!("CARGO_MANIFEST_DIR")).join("data")
}

/// `<prefix>/share/tessera` for an executable installed under `<prefix>/bin`.
fn installed_data_dir(executable: &Path) -> Option<PathBuf> {
    let prefix = executable.parent()?.parent()?;
    let dir = prefix.join("share").join("tessera");
    dir.is_dir().then_some(dir)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn path_for_log_collapses_home_to_a_tilde() {
        // A Windows home needs a drive to be absolute.
        let root = if cfg!(windows) { "C:" } else { "" };
        let home_dir = PathBuf::from(format!("{root}/home/ana"));
        let home = Some(home_dir.as_path());
        let under_home = home_dir
            .join(".config")
            .join("tessera")
            .join("layouts")
            .join("a.js");
        let sep = std::path::MAIN_SEPARATOR;
        assert_eq!(
            path_for_log_from(&under_home, home),
            format!("~{sep}.config{sep}tessera{sep}layouts{sep}a.js")
        );
        assert_eq!(
            path_for_log_from(Path::new("/etc/tessera/a.js"), home),
            "/etc/tessera/a.js"
        );
    }
}
